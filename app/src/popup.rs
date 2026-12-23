use eframe::egui;

#[derive(Default)]
pub struct Popup {
    pub items: Vec<String>,
    pub pos: egui::Pos2,
    pub sel: usize,
    pub start: usize,
    pub end: usize,
}

impl Popup {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        text: &str,
    ) -> Option<(String, usize, usize)> {
        if self.items.is_empty() {
            return None;
        }

        if ctx.input(|i|i.events.iter().any(|e|matches!(e,egui::Event::Text(_)|egui::Event::Paste(_)|egui::Event::Ime(egui::ImeEvent::Commit(_))))){
            self.items.clear();
            return None;
        }
        if self.sel >= self.items.len() {
            self.sel = self.items.len() - 1;
        }

        let (escape, enter, tab, up, down) = ctx.input_mut(|i| {
            let escape = i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            let enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
            let tab = i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
            let up = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            let down = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            (escape, enter, tab, up, down)
        });

        if escape {
            self.items.clear();
            return None;
        }

        if enter || tab {
            let label = self.items[self.sel].clone();
            self.items.clear();
            return Some(crate::snips::insert(
                text,
                self.start,
                self.end,
                &label,
            ));
        }

        if down {
            self.sel = (self.sel + 1) % self.items.len();
        }
        if up {
            self.sel = (self.sel + self.items.len() - 1) % self.items.len();
        }

        let edited_or_navigated = ctx.input(|i| {
            i.events.iter().any(|event| match event {
                egui::Event::Cut|egui::Event::MouseWheel{..}=>true,
                egui::Event::Key { pressed: true, .. } => true,
                _ => false,
            })
        });

        if edited_or_navigated {
            self.items.clear();
            return None;
        }

        let char_count = text.chars().count();
        if self.start > self.end || self.end > char_count {
            self.items.clear();
            return None;
        }

        let screen = ctx.screen_rect();
        let width = 260.0;
        let max_height = 165.0;
        let row_h = 16.0;
        let est_h = (self.items.len() as f32 * row_h + 8.0).min(max_height);

        let below_y = self.pos.y + 2.0;
        let above_y = self.pos.y - est_h - 2.0;
        let y = if below_y + est_h <= screen.bottom() {
            below_y
        } else if above_y >= screen.top() {
            above_y
        } else {
            below_y
        };

        let max_x = (screen.right() - width).max(screen.left());
        let x = self.pos.x.clamp(screen.left(), max_x);
        let max_y = (screen.bottom() - est_h).max(screen.top());
        let y = y.clamp(screen.top(), max_y);
        let popup_pos = egui::pos2(x, y);

        let mut clicked: Option<String> = None;

        let area = egui::Area::new(egui::Id::new("snips_popup_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(popup_pos)
            .movable(false)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui,|ui|{
                ui.set_min_width(width);
                ui.set_max_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().button_padding = egui::vec2(4.0, 1.0);

                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (idx, label) in self.items.iter().enumerate() {
                            let selected = idx == self.sel;
                            let response = ui.selectable_label(
                                selected,
                                egui::RichText::new(label.as_str()).monospace(),
                            );
                            if selected && (up || down) {response.scroll_to_me(None);}
                            if response.clicked() {
                                clicked = Some(label.clone());
                            }
                        }
                    });

                });
                ui.min_rect()
            });

        let rect = area.inner;

        if let Some(label) = clicked {
            self.items.clear();
            return Some(crate::snips::insert(
                text,
                self.start,
                self.end,
                &label,
            ));
        }

        let outside_click = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .map_or(false, |p| !rect.contains(p))
        });

        if outside_click {
            self.items.clear();
            return None;
        }

        None
    }
}
