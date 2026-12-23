use eframe::egui;
use egui::text::{CCursor, CCursorRange};
use egui::{Key, Modifiers};

use crate::find::Action;

pub fn prepare(
    ui: &mut egui::Ui,
    id: egui::Id,
    text: &mut String,
    find: &mut crate::find::Find,
    c_mode: bool,
    enabled: bool,
    supplied: Option<(String,usize,usize)>,
) -> (bool, Option<usize>) {
    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();

    let total = text.chars().count();
    let (start, end) = match state.cursor.char_range() {
        Some(r) => {
            let a = r.primary.index.min(total);
            let b = r.secondary.index.min(total);
            (a.min(b), a.max(b))
        }
        None => (0, 0),
    };

    let mut f3_action = None;
    if enabled {
        let open_find = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F));
        let open_replace = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::H));
        if open_find || open_replace {
            let selected: String = text
                .chars()
                .skip(start)
                .take(end.saturating_sub(start))
                .collect();
            find.open(open_replace, &selected);
        }
        if find.visible && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            find.visible = false;
            ui.memory_mut(|m| m.request_focus(id));
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F3)) {
            f3_action = Some(Action::Prev);
        } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F3)) {
            f3_action = Some(Action::Next);
        }
    }

    let action = if find.visible && enabled {
        find.show(ui, text).or(f3_action)
    } else {
        None
    };

    let edit = if supplied.is_some(){supplied} else if let Some(act) = action {
        find.apply(act, text, start, end)
    } else if enabled && c_mode && ui.memory(|m| m.has_focus(id)) {
        typed_edit(ui, text, start, end)
    } else { None };
    let Some((new_text, ns, ne)) = edit else { return (false, None) };
    let changed = new_text != *text;
    let new_range = CCursorRange::two(CCursor::new(ns), CCursor::new(ne));
    if changed {
        let old_range = CCursorRange::two(CCursor::new(start), CCursor::new(end));
        let mut undo = state.undoer();
        undo.add_undo(&(old_range, std::mem::replace(text, new_text)));
        undo.add_undo(&(new_range, text.clone()));
        state.set_undoer(undo);
    }
    state.cursor.set_char_range(Some(new_range));
    state.store(ui.ctx(), id);
    ui.memory_mut(|m| m.request_focus(id));
    (changed, Some(ne))
}

fn typed_edit(ui:&egui::Ui, text:&str, start:usize, end:usize) -> Option<(String,usize,usize)> {
    // A printable key often arrives alongside a distinct Text event on Windows.
    // Let TextEdit own IME, paste and compound edits so event order is preserved.
    let (at,key) = ui.input(|input| {
        let mut key = None;
        for (at,event) in input.events.iter().enumerate() {
            let c = match event {
                egui::Event::Text(s) if s.chars().count()==1 => s.chars().next()?,
                egui::Event::Key {key: Key::Enter, pressed:true, modifiers, ..} if modifiers.is_none() => '\n',
                egui::Event::Key {key: Key::Backspace, pressed:true, modifiers, ..} if modifiers.is_none() => '\u{8}',
                egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut | egui::Event::Ime(_)
                | egui::Event::Key {key:Key::Delete,pressed:true,..} => return None,
                _ => continue,
            };
            if key.is_some() { return None; }
            key = Some((at,c));
        }
        key
    })?;
    let edit=crate::typing::edit(text,start,end,key)?;
    ui.input_mut(|i| { i.events.remove(at); });
    Some(edit)
}
