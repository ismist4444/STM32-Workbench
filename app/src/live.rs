use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const DEBOUNCE: Duration = Duration::from_millis(500);

struct Done {
    path: PathBuf,
    rev: u64,
    result: Result<Vec<String>, String>,
}

struct RepaintGuard(egui::Context);

impl Drop for RepaintGuard {
    fn drop(&mut self) {
        self.0.request_repaint();
    }
}

#[derive(Default)]
pub struct Live {
    pub rows: Vec<String>,
    pub status: String,

    key: Option<(PathBuf, u64)>,
    deadline: Option<Instant>,
    dirty: bool,
    rx: Option<Receiver<Done>>,
    job_key: Option<(PathBuf, u64)>,
}

impl Live {
    pub fn tick(
        &mut self,
        ctx: &egui::Context,
        root: &std::path::Path,
        path: &std::path::Path,
        rev: u64,
        text: &str,
    ) {
        let now = Instant::now();

        let key_changed = match &self.key {
            Some((p, r)) => p.as_path() != path || *r != rev,
            None => true,
        };
        if key_changed {
            self.key = Some((path.to_path_buf(), rev));
            self.rows.clear();
            self.status = "实时检查中…".to_owned();
            self.dirty = true;
            self.deadline = Some(now + DEBOUNCE);
        }

        if let Some(rx) = self.rx.take() {
            match rx.try_recv() {
                Ok(done) => {
                    self.job_key = None;
                    if done.path.as_path() == path && done.rev == rev {
                        self.deadline = None;
                        self.dirty = false;
                        match done.result {
                            Ok(rows) => {
                                self.rows = rows;
                                self.status = if self.rows.is_empty() {
                                    "实时检查通过".to_owned()
                                } else {
                                    format!("实时诊断 {} 条", self.rows.len())
                                };
                            }
                            Err(err) => {
                                self.rows.clear();
                                self.status = if err.is_empty() {
                                    "实时检查失败".to_owned()
                                } else {
                                    format!("检查失败 · {err}")
                                };
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => {
                    self.rx = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {
                    let was_current = matches!(
                        self.job_key.as_ref(),
                        Some((p, r)) if p.as_path() == path && *r == rev
                    );
                    self.job_key = None;
                    if was_current && !self.dirty {
                        self.rows.clear();
                        self.status = "实时检查失败".to_owned();
                    }
                }
            }
        }

        if self.dirty && self.rx.is_none() {
            let deadline = self.deadline;
            if deadline.map_or(true, |d| now >= d) {
                self.dirty = false;
                self.deadline = None;

                let job_root = root.to_path_buf();
                let job_path = path.to_path_buf();
                let job_text = text.to_owned();
                let (tx, rx) = mpsc::channel::<Done>();
                let repaint = RepaintGuard(ctx.clone());

                let spawned = std::thread::Builder::new()
                    .name("syntax-live".to_owned())
                    .spawn(move || {
                        let _repaint = repaint;
                        let result =
                            crate::builder::syntax(&job_root, &job_path, &job_text);
                        let _ = tx.send(Done {
                            path: job_path,
                            rev,
                            result,
                        });
                    });

                match spawned {
                    Ok(_) => {
                        self.rx = Some(rx);
                        self.job_key = Some((path.to_path_buf(), rev));
                        self.status = "实时检查中…".to_owned();
                    }
                    Err(err) => {
                        self.rx = None;
                        self.job_key = None;
                        self.rows.clear();
                        self.status = format!("检查失败 · {err}");
                    }
                }
            } else if let Some(d) = deadline {
                ctx.request_repaint_after(d.saturating_duration_since(now));
            }
        }
    }

    pub fn paint(
        &self,
        ui: &egui::Ui,
        r: &egui::text_edit::TextEditOutput,
        path: &std::path::Path,
    ) {
        if self.rows.is_empty() || !self.key.as_ref().is_some_and(|(p,_)|p==path) {
            return;
        }

        let mut hits: Vec<(usize, usize, usize)> = Vec::new();
        for (idx, row) in self.rows.iter().enumerate() {
            if let Some(loc) = crate::diagnostics::parse(row) {
                if path_matches(&loc.path, path) {
                    hits.push((idx, loc.line, loc.column));
                }
            }
        }
        if hits.is_empty() {
            return;
        }

        let galley = &r.galley;
        let text: &str = galley.job.text.as_str();

        let mut line_starts: Vec<usize> = Vec::new();
        line_starts.push(0);
        let mut char_bytes: Vec<usize> = Vec::new();
        for (byte_idx, ch) in text.char_indices() {
            char_bytes.push(byte_idx);
            if ch == '\n' {
                line_starts.push(char_bytes.len());
            }
        }
        char_bytes.push(text.len());
        let char_count = char_bytes.len() - 1;

        let clip = r.text_clip_rect.intersect(ui.clip_rect());
        if clip.width() <= 0.0 || clip.height() <= 0.0 {
            return;
        }

        let painter = ui.painter().with_clip_rect(clip);
        let off = r.galley_pos.to_vec2();
        let stroke = egui::Stroke::new(1.25_f32, crate::theme::palette().error);

        let pointer = if r.response.hovered() {
            ui.ctx().input(|i| i.pointer.hover_pos())
        } else {
            None
        };
        let mut hovered_rows: Vec<usize> = Vec::new();

        for (row_idx, line, column) in hits {
            if line == 0 {
                continue;
            }

            let stroke=if self.rows[row_idx].contains("warning:"){egui::Stroke::new(1.25_f32,crate::theme::palette().amber)}else{stroke};
            let line_idx = line - 1;
            if line_idx >= line_starts.len() {
                continue;
            }
            let line_start = line_starts[line_idx];
            let line_end = if line_idx + 1 < line_starts.len() {
                line_starts[line_idx + 1].saturating_sub(1)
            } else {
                char_count
            };
            if line_start >= line_end {
                continue;
            }

            let start_char =
                line_start.saturating_add(column.saturating_sub(1)).min(line_end-1);
            if start_char >= line_end {
                continue;
            }

            let start_byte = char_bytes[start_char];
            let limit_byte = char_bytes[line_end];
            let rest = &text[start_byte..limit_byte];
            let mut chars = rest.chars();
            let first = match chars.next() {
                Some(c) => c,
                None => continue,
            };
            let mut token_chars = 1usize;
            if first.is_alphanumeric() || first == '_' {
                for ch in chars {
                    if ch.is_alphanumeric() || ch == '_' {
                        token_chars += 1;
                    } else {
                        break;
                    }
                }
            }
            let end_char = (start_char + token_chars).min(line_end);

            let c0 = galley.from_ccursor(egui::text::CCursor::new(start_char));
            let c1 = galley.from_ccursor(egui::text::CCursor::new(end_char));
            let rect0 = galley.pos_from_cursor(&c0);
            let rect1 = galley.pos_from_cursor(&c1);

            let mut x0 = rect0.min.x + off.x;
            let mut x1 = rect1.min.x + off.x;
            if x0 > x1 {
                std::mem::swap(&mut x0, &mut x1);
            }
            if x1 <= x0 {
                continue;
            }
            let y_top = rect0.min.y + off.y;
            let y_bottom = rect0.max.y + off.y;

            let draw_x0 = x0.max(clip.left());
            let draw_x1 = x1.min(clip.right());
            if draw_x1 > draw_x0 && y_bottom >= clip.top() && y_top <= clip.bottom() {
                let base_y = y_bottom - 1.5;
                let amp = 1.1f32;
                let step = 2.0f32;
                let count = (((draw_x1 - draw_x0) / step).ceil() as usize) + 2;
                let mut points = Vec::with_capacity(count);
                let mut x = draw_x0;
                let mut up = true;
                while x < draw_x1 {
                    points.push(egui::pos2(
                        x,
                        base_y + if up { -amp } else { amp },
                    ));
                    up = !up;
                    x += step;
                }
                points.push(egui::pos2(
                    draw_x1,
                    base_y + if up { -amp } else { amp },
                ));
                painter.add(egui::Shape::line(points, stroke));
            }

            if let Some(p) = pointer {
                let hover = egui::Rect::from_min_max(
                    egui::pos2(x0, y_top),
                    egui::pos2(x1, y_bottom),
                );
                if hover.contains(p) {
                    hovered_rows.push(row_idx);
                }
            }
        }

        if !hovered_rows.is_empty() {
            let _ = r.response.clone().on_hover_ui_at_pointer(|ui| {
                for &idx in &hovered_rows {
                    if let Some(row) = self.rows.get(idx) {
                        ui.monospace(row.as_str());
                    }
                }
            });
        }
    }
}

fn path_matches(diag: &Path, editor: &Path) -> bool {
    if diag.as_os_str().is_empty() {
        return false;
    }
    diag == editor || editor.ends_with(diag) || diag.ends_with(editor)
}
