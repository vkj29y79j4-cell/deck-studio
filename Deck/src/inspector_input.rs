use super::*;

pub struct Entry {
    pub index: usize,
    // None means the displayed value is selected. Never round-trip it through the display string.
    pub text: Option<String>,
}

pub fn display(index: usize, v: f32) -> String {
    match index {
        16 => format!("{:06X}", v as u32),
        31 => format!("{v:.1}°"),
        _ => format!("{:.2}", v)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned(),
    }
}

fn parse(i: usize, text: &str, base: f32) -> Option<f32> {
    let text = text.trim();
    if i == 16 {
        let raw = text.strip_prefix('#').unwrap_or(text);
        if !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let full = match raw.len() {
            3 => raw.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 => raw.to_owned(),
            _ => return None,
        };
        return u32::from_str_radix(&full, 16).ok().map(|v| v as f32);
    }
    let t = text.trim_end_matches(['°', '%']).replace(',', ".");
    let number = |s: &str| s.trim().parse::<f32>().ok();
    let v = if let Some(n) = t.strip_prefix('*') {
        base * number(n)?
    } else if let Some(n) = t.strip_prefix('/') {
        base / number(n)?
    } else if let Some(n) = t.strip_prefix('+') {
        base + number(n)?
    } else if let Some(n) = t.strip_prefix("-=") {
        base - number(n)?
    } else {
        number(&t)?
    };
    (v.is_finite() && v.abs() < 100000.).then_some(v)
}

impl Entry {
    pub fn new(index: usize) -> Self {
        Self { index, text: None }
    }
    pub fn valid(&self, base: f32) -> bool {
        self.text
            .as_ref()
            .is_none_or(|t| parse(self.index, t, base).is_some())
    }
}

pub fn shared_value(n: &Node, i: usize) -> Option<f32> {
    match i {
        2 | 3 => Some(n.rect[i]),
        6 => Some(n.radius),
        29 => Some(n.opacity * 100.),
        31 => Some(n.rotation),
        _ => None,
    }
}

impl State {
    // A relative edit must use each layer's own value, including while scrubbing.
    pub fn adjust_from(
        &mut self,
        old: &State,
        i: usize,
        base: f32,
        end: bool,
        change: impl Fn(f32) -> Option<f32>,
    ) -> bool {
        if old.sel.len() > 1 && matches!(i, 2 | 3 | 6 | 29 | 31) {
            let values = old
                .sel
                .iter()
                .map(|&id| {
                    let v = shared_value(old.slide().get(id), i)?;
                    Some((id, change(v)?))
                })
                .collect::<Option<std::collections::HashMap<_, _>>>();
            let Some(values) = values else { return false };
            for n in &mut self.slide_mut().nodes {
                if let Some(&value) = values.get(&n.id) {
                    match i {
                        31 => n.rotation = edges::angle(value),
                        29 => n.opacity = value.clamp(0., 100.) / 100.,
                        _ => n.set_value(i, value),
                    }
                }
            }
        } else if let Some(value) = change(base) {
            self.adjust(i, value, end);
        } else {
            return false;
        }
        true
    }
}

impl Editor {
    fn set_number(&mut self, i: usize, base: f32, text: Option<&str>, delta: f32) -> bool {
        let old = self.s.clone();
        let ok = self.s.adjust_from(&old, i, base, self.ui.end, |v| {
            let target = if let Some(t) = text {
                parse(i, t, v)?
            } else {
                v
            };
            let value = target + delta;
            (i == 16 || value.abs() < 100000.).then_some(value)
        });
        if old.doc != self.s.doc {
            self.record(old);
        }
        ok
    }

    pub fn finish_number(&mut self, blur: bool) -> bool {
        let Some(entry) = self.ui.entry.take() else {
            return true;
        };
        let Some(text) = entry.text.as_ref() else {
            return true;
        };
        let base = self
            .ui
            .fields
            .borrow()
            .iter()
            .find(|f| f.0 == entry.index)
            .copied();
        let Some((i, v)) = base else { return true };
        if self.set_number(i, v, Some(text), 0.) {
            return true;
        }
        if !blur {
            self.ui.entry = Some(entry);
        }
        false
    }

    pub fn input(&mut self, k: &Keystroke, cx: &mut Cx) {
        let Some(mut entry) = self.ui.entry.take() else {
            return;
        };
        let i = entry.index;
        let fields = self.ui.fields.borrow().clone();
        let Some(pos) = fields.iter().position(|f| f.0 == i) else {
            return;
        };
        let base = fields[pos].1;
        cx.notify();
        match k.key.as_str() {
            "escape" => return,
            "enter" | "tab" => {
                self.ui.entry = Some(entry);
                if self.finish_number(false) && k.key == "tab" {
                    let next = if k.modifiers.shift {
                        pos.checked_sub(1)
                    } else {
                        Some(pos + 1)
                    };
                    if let Some(&(index, _)) = next.and_then(|j| fields.get(j)) {
                        self.ui.entry = Some(Entry::new(index));
                        if let Some(b) = self.ui.field_bounds.borrow().get(&index) {
                            let scroll = &self.ui.inspector_scroll;
                            let viewport = scroll.bounds();
                            let mut offset = scroll.offset();
                            if b.top() < viewport.top() + px(GAP) {
                                offset.y += viewport.top() + px(GAP) - b.top();
                            } else if b.bottom() > viewport.bottom() - px(GAP) {
                                offset.y += viewport.bottom() - px(GAP) - b.bottom();
                            }
                            scroll.set_offset(offset);
                        }
                    }
                }
                return;
            }
            "up" | "down" if i != 16 => {
                let step = if k.modifiers.shift {
                    10.
                } else if k.modifiers.alt {
                    0.1
                } else {
                    1.
                };
                if self.set_number(
                    i,
                    base,
                    entry.text.as_deref(),
                    if k.key == "up" { step } else { -step },
                ) {
                    entry.text = None;
                }
            }
            "a" if k.modifiers.platform => entry.text = None,
            "c" if k.modifiers.platform => {
                let value = entry.text.clone().unwrap_or_else(|| display(i, base));
                cx.write_to_clipboard(ClipboardItem::new_string(value));
            }
            "v" if k.modifiers.platform => {
                if let Some(text) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    entry.text = Some(text.trim().chars().take(32).collect());
                }
            }
            "backspace" | "delete" => {
                entry.text.get_or_insert_with(String::new).pop();
            }
            _ if !k.modifiers.platform && !k.modifiers.control => {
                let raw = k.key_char.as_deref().unwrap_or(&k.key);
                if raw.len() == 1
                    && raw.chars().all(|c| {
                        if i == 16 {
                            c.is_ascii_hexdigit() || c == '#'
                        } else {
                            c.is_ascii_digit() || ".,+-=*/%".contains(c)
                        }
                    })
                {
                    let text = entry.text.get_or_insert_with(String::new);
                    if text.len() < 32 {
                        text.push_str(raw);
                    }
                }
            }
            _ => (),
        }
        self.ui.entry = Some(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::{display, parse};
    #[test]
    fn field_arithmetic_and_invalid_values() {
        for (s, v) in [
            ("12,5", 12.5),
            ("-4", -4.),
            ("+5", 25.),
            ("-=3", 17.),
            ("*2", 40.),
            ("/4", 5.),
        ] {
            assert_eq!(parse(2, s, 20.), Some(v));
        }
        for s in ["", "/0", "NaN", "inf", "*1e9", "abc"] {
            assert_eq!(parse(2, s, 20.), None);
        }
        assert_eq!(display(2, 100.), "100");
        assert_eq!(display(2, 0.25), "0.25");
        assert_eq!(parse(16, " #a5f ", 0.), Some(0xaa55ff as f32));
        assert_eq!(parse(16, "#12345", 0.), None);
    }
}

#[cfg(test)]
mod relative {
    use crate::{State, model::demo};
    #[test]
    fn keep_mixed_widths_and_reject_partial_input() {
        let doc = demo();
        let ids = doc.slides[0].nodes[4..6]
            .iter()
            .map(|n| n.id)
            .collect::<Vec<_>>();
        let old = State {
            doc,
            i: 0,
            sel: ids,
        };
        let mut new = old.clone();
        assert!(new.adjust_from(&old, 2, 0., false, |v| super::parse(2, "/2", v)));
        for &id in &old.sel {
            assert_eq!(
                new.slide().get(id).rect[2],
                old.slide().get(id).rect[2] * 0.5
            );
        }
        let before = new.clone();
        assert!(!new.adjust_from(&before, 2, 0., false, |v| (v > 260.).then_some(v + 1.)));
        assert_eq!(before.doc, new.doc);
    }
}
