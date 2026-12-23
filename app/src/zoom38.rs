use eframe::egui::{Event, MouseWheelUnit};

pub fn wheel(events: &[Event], remainder: &mut f32) -> i32 {
    for ev in events {
        if let Event::MouseWheel { unit, delta, modifiers } = ev {
            if !modifiers.ctrl {
                continue;
            }
            let steps = match unit {
                MouseWheelUnit::Point => delta.y / 50.0,
                MouseWheelUnit::Line => delta.y,
                MouseWheelUnit::Page => delta.y,
            };
            if steps * *remainder < 0.0 { *remainder = 0.0; }
            *remainder += steps;
        }
    }
    let whole = remainder.trunc();
    *remainder -= whole;
    whole.clamp(-5.0, 5.0) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{vec2, Modifiers};

    fn ev(y: f32, unit: MouseWheelUnit, ctrl: bool) -> Event {
        Event::MouseWheel {
            unit,
            delta: vec2(0.0, y),
            modifiers: Modifiers { ctrl, ..Default::default() },
        }
    }

    #[test]
    fn accumulates_points_and_reverses() {
        let mut r = 0.0;
        assert_eq!(wheel(&[ev(30.0, MouseWheelUnit::Point, true)], &mut r), 0);
        assert_eq!(wheel(&[ev(20.0, MouseWheelUnit::Point, true)], &mut r), 1);
        assert_eq!(wheel(&[ev(-55.0, MouseWheelUnit::Point, true)], &mut r), -1);
    }

    #[test]
    fn lines_ignore_non_ctrl_and_cap() {
        let mut r = 0.0;
        assert_eq!(wheel(&[ev(1.0, MouseWheelUnit::Line, false)], &mut r), 0);
        assert_eq!(wheel(&[ev(9.0, MouseWheelUnit::Line, true)], &mut r), 5);
        assert_eq!(wheel(&[ev(-20.0, MouseWheelUnit::Page, true)], &mut r), -5);
    }
}
