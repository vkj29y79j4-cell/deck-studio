use super::*;
use std::{ops::Range, sync::Arc, time::Instant};
use unicode_segmentation::UnicodeSegmentation;

pub const FAMILIES: [&str; 8] = [
    "Helvetica Neue",
    "Georgia",
    "Avenir Next",
    "Menlo",
    "Baskerville",
    "Futura",
    "Didot",
    "Trebuchet MS",
];
#[derive(Clone, Debug, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub flags: u8,
    #[serde(default)]
    pub color: Option<u32>,
}
#[derive(Default)]
pub struct Typing {
    pub sys: Option<Arc<WindowTextSystem>>,
    pub anchor: usize,
    pub menu: bool,
    pub fonts: Vec<String>,
    pub query: String,
    pub index: usize,
    pub next_flags: Option<u8>,
    pub blink_start: Option<Instant>,
    pub drag: bool,
    pub mark: Option<Range<usize>>,
    pub last: Option<Instant>,
    pub blink: bool,
    pub origin: [f32; 2],
    pub zoom: f32,
}
impl Typing {
    pub fn matches(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        self.fonts
            .iter()
            .enumerate()
            .filter(|(_, name)| name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }
    pub fn open_fonts(&mut self, cx: &App) {
        if self.fonts.is_empty() {
            self.fonts = FAMILIES.iter().map(|f| f.to_string()).collect();
            for f in cx.text_system().all_font_names() {
                if !f.starts_with('.') && !self.fonts.contains(&f) {
                    self.fonts.push(f)
                }
            }
        }
        self.menu = !self.menu;
        self.index = 0;
        self.query.clear()
    }
}
impl Node {
    pub fn family_name(&self) -> &str {
        if self.serif {
            "Georgia"
        } else if self.family.is_empty() {
            FAMILIES[0]
        } else {
            &self.family
        }
    }
    pub fn leading(&self) -> f32 {
        self.font * self.line_pct as f32 / 100.
    }
    pub fn base_flags(&self) -> u8 {
        self.decoration | u8::from(self.bold)
    }
    pub fn flags_at(&self, i: usize) -> u8 {
        self.spans
            .iter()
            .find(|s| s.start <= i && i < s.end)
            .map_or(self.base_flags(), |s| s.flags)
    }
    fn segments(&self, r: Range<usize>) -> Vec<Span> {
        let mut start = r.start;
        let mut v = vec![];
        for span in &self.spans {
            if span.end <= start {
                continue;
            }
            if span.start >= r.end {
                break;
            }
            if span.start > start {
                v.push(Span {
                    start,
                    end: span.start,
                    flags: self.base_flags(),
                    color: None,
                });
                start = span.start
            }
            let end = r.end.min(span.end);
            v.push(Span {
                start,
                end,
                flags: span.flags,
                color: span.color,
            });
            start = end;
        }
        if start < r.end {
            v.push(Span {
                start,
                end: r.end,
                flags: self.base_flags(),
                color: None,
            })
        }
        v
    }
    fn normalize(&mut self, spans: Vec<Span>) {
        self.spans.clear();
        for s in spans {
            if s.start >= s.end || (s.flags == self.base_flags() && s.color.is_none()) {
                continue;
            }
            if let Some(prev) = self.spans.last_mut()
                && prev.end == s.start
                && prev.flags == s.flags
                && prev.color == s.color
            {
                prev.end = s.end
            } else {
                self.spans.push(s)
            }
        }
    }
    pub fn format_text(&mut self, r: Range<usize>, bit: u8) {
        if r.is_empty() || r == (0..self.text.len()) {
            let flag = (!self.base_flags()) & bit;
            let base = (self.base_flags() & !bit) | flag;
            self.bold = base & 1 != 0;
            self.decoration = base & !1;
            let mut list = std::mem::take(&mut self.spans);
            for s in &mut list {
                s.flags = (s.flags & !bit) | flag
            }
            self.normalize(list);
            return;
        }
        let mut list = self.segments(0..r.start);
        let mut part = self.segments(r.clone());
        let remove = part.iter().all(|s| s.flags & bit != 0);
        for s in &mut part {
            if remove {
                s.flags &= !bit
            } else {
                s.flags |= bit
            }
        }
        list.extend(part);
        list.extend(self.segments(r.end..self.text.len()));
        self.normalize(list)
    }
    pub fn color_at(&self, i: usize) -> u32 {
        self.spans
            .iter()
            .find(|s| s.start <= i && i < s.end)
            .and_then(|s| s.color)
            .unwrap_or(self.color)
    }
    pub fn color_range(&mut self, r: Range<usize>, color: u32) {
        let mut spans = self.segments(0..r.start);
        let mut middle = self.segments(r.clone());
        for s in &mut middle {
            s.color = (color != self.color).then_some(color)
        }
        spans.extend(middle);
        spans.extend(self.segments(r.end..self.text.len()));
        self.normalize(spans)
    }
    // Rebuild text and spans in a single pass over non-overlapping literal
    // matches. Each replacement inherits its first character's formatting.
    pub fn replace_matches(&mut self, matches: &[Range<usize>], replacement: &str) {
        if matches.is_empty() {
            return;
        }
        let runs = self.segments(0..self.text.len());
        let mut text = String::with_capacity(self.text.len());
        let mut spans = Vec::new();
        let mut pos = 0;
        let mut index = 0;
        let mut append = |s: &str, style: &Span| {
            if s.is_empty() {
                return;
            }
            let start = text.len();
            text.push_str(s);
            if style.flags != self.base_flags() || style.color.is_some() {
                spans.push(Span {
                    start,
                    end: text.len(),
                    flags: style.flags,
                    color: style.color,
                });
            }
        };
        let finish = self.text.len()..self.text.len();
        for hit in matches.iter().chain([&finish]) {
            while pos < hit.start {
                while runs[index].end <= pos {
                    index += 1;
                }
                let end = runs[index].end.min(hit.start);
                append(&self.text[pos..end], &runs[index]);
                pos = end;
            }
            if !hit.is_empty() {
                while runs[index].end <= pos {
                    index += 1;
                }
                if &self.text[hit.clone()] == replacement {
                    // Keep mixed styles in an unchanged match.
                    continue;
                }
                append(replacement, &runs[index]);
                pos = hit.end;
            }
        }
        self.text = text;
        self.normalize(spans);
    }
    fn splice_text(&mut self, r: Range<usize>, input: &str, format: Option<u8>) {
        let color = self.color_at(if r.is_empty() {
            r.start.saturating_sub(1)
        } else {
            r.start
        });
        let flags = self.flags_at(if r.is_empty() {
            r.start.saturating_sub(1)
        } else {
            r.start
        });
        let mut list = self.segments(0..r.start);
        let end = r.start + input.len();
        list.push(Span {
            start: r.start,
            end,
            flags: format.unwrap_or(flags),
            color: (color != self.color).then_some(color),
        });
        for mut s in self.segments(r.end..self.text.len()) {
            s.start = s.start - r.end + end;
            s.end = s.end - r.end + end;
            list.push(s)
        }
        self.text.replace_range(r, input);
        self.normalize(list)
    }
    pub fn runs(&self, r: Range<usize>, z: f32) -> Vec<TextRun> {
        self.segments(r)
            .into_iter()
            .map(|s| {
                let mut face = font(self.family_name().to_owned());
                if s.flags & 1 != 0 {
                    face.weight = FontWeight::BOLD
                }
                if s.flags & 2 != 0 {
                    face.style = FontStyle::Italic
                }
                let thickness = px((self.font * z * 0.055).max(0.5));
                TextRun {
                    len: s.end - s.start,
                    font: face,
                    color: rgb(s.color.unwrap_or(self.color)).into(),
                    background_color: None,
                    underline: (s.flags & 4 != 0).then_some(UnderlineStyle {
                        thickness,
                        ..Default::default()
                    }),
                    strikethrough: (s.flags & 8 != 0).then_some(StrikethroughStyle {
                        thickness,
                        ..Default::default()
                    }),
                }
            })
            .collect()
    }
    pub fn lines(&self, sys: &WindowTextSystem) -> Vec<Line> {
        let mut start = 0;
        let mut rows = vec![];
        for para in self.text.split('\n') {
            let end = start + para.len();
            let mut ends = vec![];
            if self.modes[0] != model::Mode::Hug
                && !para.is_empty()
                && let Ok(lines) = sys.shape_text(
                    para.to_owned().into(),
                    px(self.font),
                    &self.runs(start..end, 1.),
                    Some(px(self.rect[2].max(1.))),
                    None,
                )
                && let Some(l) = lines.first()
            {
                for b in l.wrap_boundaries() {
                    let offset = l.unwrapped_layout.runs[b.run_ix].glyphs[b.glyph_ix].index;
                    if offset > 0 && offset < para.len() && para.is_char_boundary(offset) {
                        ends.push(start + offset)
                    }
                }
            }
            ends.push(end);
            for stop in ends {
                if stop < start {
                    continue;
                }
                let range = start..stop;
                let layout = if stop == start {
                    ShapedLine::default()
                } else {
                    sys.shape_line(
                        self.text[range.clone()].to_owned().into(),
                        px(self.font),
                        &self.runs(range.clone(), 1.),
                        None,
                    )
                };
                let left =
                    (self.rect[2] - f32::from(layout.width)).max(0.) * self.justify as f32 * 0.5;
                rows.push(Line {
                    range,
                    layout,
                    left,
                });
                start = stop;
            }
            start = end + 1;
        }
        rows
    }
}
pub struct Line {
    pub range: Range<usize>,
    pub layout: ShapedLine,
    pub left: f32,
}
impl Line {
    pub fn x(&self, i: usize) -> f32 {
        self.left
            + f32::from(
                self.layout
                    .x_for_index(i.clamp(self.range.start, self.range.end) - self.range.start),
            )
    }
    fn hit(&self, x: f32) -> usize {
        let mut last = self.range.start;
        let mut left = self.left;
        for (i, g) in self.layout.text.grapheme_indices(true) {
            let next = self.range.start + i + g.len();
            let right = self.x(next);
            if x < (left + right) * 0.5 {
                return last;
            }
            last = next;
            left = right;
        }
        last
    }
}
pub fn line_at(lines: &[Line], i: usize) -> usize {
    lines
        .partition_point(|l| l.range.start <= i)
        .saturating_sub(1)
}
fn step(s: &str, i: usize, back: bool, word: bool) -> usize {
    if back {
        if word {
            s[..i].unicode_word_indices().last().map_or(0, |(i, _)| i)
        } else {
            s[..i]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        }
    } else if word {
        s[i..]
            .unicode_word_indices()
            .next()
            .map_or(s.len(), |(p, t)| i + p + t.len())
    } else {
        s[i..]
            .graphemes(true)
            .next()
            .map_or(s.len(), |t| i + t.len())
    }
}
impl Editor {
    pub fn range(&self) -> Range<usize> {
        let a = self.ui.typing.anchor;
        a.min(self.cursor)..a.max(self.cursor)
    }
    pub fn begin_text(&mut self) {
        self.editing = true;
        self.ui.typing.blink = true;
        self.ui.typing.anchor = 0;
        self.cursor = self.s.selected().unwrap().text.len();
        self.ui.typing.last = None;
        self.ui.typing.next_flags = None;
        self.ui.typing.blink_start = Some(Instant::now());
        self.ui.typing.mark = None;
    }
    pub fn text_hit(&self, x: f32, y: f32) -> usize {
        let n = self.s.selected().unwrap();
        let [l, t, _, _] = self.s.slide().world(n);
        let lines = n.lines(self.ui.typing.sys.as_ref().unwrap());
        lines[(((y - t) / n.leading()) as usize).min(lines.len() - 1)].hit(x - l)
    }
    pub fn text_click(&mut self, x: f32, y: f32, clicks: usize, shift: bool) {
        let pos = self.text_hit(x, y);
        let s = &self.s.selected().unwrap().text;
        let (a, b) = if clicks >= 3 {
            (
                s[..pos].rfind('\n').map_or(0, |i| i + 1),
                s[pos..].find('\n').map_or(s.len(), |i| i + pos),
            )
        } else if clicks == 2 {
            s.split_word_bound_indices()
                .find(|(i, w)| *i + w.len() > pos)
                .map_or((pos, pos), |(i, w)| (i, i + w.len()))
        } else {
            (pos, pos)
        };
        if !shift {
            self.ui.typing.anchor = a
        }
        self.cursor = b;
        self.ui.typing.drag = clicks == 1;
        self.ui.typing.mark = None;
        self.ui.typing.last = None;
        self.ui.typing.next_flags = None;
        self.ui.typing.blink_start = Some(Instant::now());
        self.ui.typing.blink = true;
    }
    fn replace_range(&mut self, range: Range<usize>, text: &str) {
        if !self.editing {
            return;
        }
        let Some(n) = self.s.selected() else { return };
        if !n.text.is_char_boundary(range.start)
            || !n.text.is_char_boundary(range.end)
            || range.start > range.end
        {
            return;
        }
        let input = text.replace("\r\n", "\n").replace('\r', "\n");
        if range.is_empty() && input.is_empty() {
            return;
        }
        let dest = range.start + input.len();
        if self
            .ui
            .typing
            .last
            .is_none_or(|t| t.elapsed().as_millis() > 700)
            || !range.is_empty() && self.cursor != self.ui.typing.anchor
        {
            self.record(self.s.clone());
        } else {
            self.ui.recovery.touch();
            self.status = "Edited".into()
        }
        let format = self.ui.typing.next_flags;
        self.s.node().unwrap().splice_text(range, &input, format);
        self.cursor = dest;
        self.ui.typing.anchor = dest;
        self.ui.typing.last = Some(Instant::now());
        self.ui.typing.blink_start = self.ui.typing.last;
        self.ui.typing.blink = true;
        self.ui.typing.mark = None;
    }
    pub fn type_key(&mut self, k: &Keystroke, cx: &mut Cx) -> bool {
        let key = k.key.as_str();
        let m = k.modifiers;
        let cmd = m.platform;
        let range = self.range();
        let Some(n) = self.s.selected() else {
            return false;
        };
        let s = &n.text;
        if cmd
            && !matches!(
                key,
                "left"
                    | "right"
                    | "up"
                    | "down"
                    | "backspace"
                    | "delete"
                    | "a"
                    | "c"
                    | "x"
                    | "v"
                    | "enter"
            )
        {
            return false;
        }
        match key {
            "escape" => self.editing = false,
            "enter" if cmd => self.editing = false,
            "enter" => self.replace_range(range, "\n"),
            "a" if cmd => self.begin_text(),
            "x" | "c" if cmd => {
                if !range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(s[range.clone()].to_string()));
                    if key == "x" {
                        self.replace_range(range, "")
                    }
                }
            }
            "v" if cmd => {
                if let Some(v) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    self.replace_range(range, &v)
                }
            }
            "left" | "right" | "home" | "end" | "up" | "down" | "delete" | "backspace" => {
                let back = matches!(key, "left" | "up" | "home" | "backspace");
                let lines = n.lines(self.ui.typing.sys.as_ref().unwrap());
                let row = line_at(&lines, self.cursor);
                let pos = if matches!(key, "up" | "down") {
                    let x = lines[row].x(self.cursor);
                    if back {
                        if cmd || row == 0 {
                            0
                        } else {
                            lines[row - 1].hit(x)
                        }
                    } else if cmd || row + 1 == lines.len() {
                        s.len()
                    } else {
                        lines[row + 1].hit(x)
                    }
                } else if cmd || matches!(key, "home" | "end") {
                    if back {
                        lines[row].range.start
                    } else {
                        lines[row].range.end
                    }
                } else {
                    step(s, self.cursor, back, m.alt)
                };
                if matches!(key, "delete" | "backspace") {
                    let cut = if range.is_empty() {
                        pos.min(self.cursor)..pos.max(self.cursor)
                    } else {
                        range
                    };
                    self.replace_range(cut, "")
                } else {
                    self.cursor = if !m.shift
                        && !range.is_empty()
                        && matches!(key, "left" | "right")
                        && !cmd
                        && !m.alt
                    {
                        if back { range.start } else { range.end }
                    } else {
                        pos
                    };
                    if !m.shift {
                        self.ui.typing.anchor = self.cursor
                    }
                    self.ui.typing.last = None;
                    self.ui.typing.next_flags = None;
                    self.ui.typing.blink_start = Some(Instant::now());
                    self.ui.typing.blink = true;
                }
            }
            _ => return false,
        }
        cx.notify();
        cx.stop_propagation();
        true
    }
}

fn from16(s: &str, r: Range<usize>) -> Range<usize> {
    let convert = |p: usize| {
        let mut units = 0;
        for (i, c) in s.char_indices() {
            units += c.len_utf16();
            if units > p {
                return i;
            }
        }
        s.len()
    };
    convert(r.start)..convert(r.end)
}
fn to16(s: &str, r: Range<usize>) -> Range<usize> {
    s[..r.start].encode_utf16().count()..s[..r.end].encode_utf16().count()
}
impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Cx,
    ) -> Option<String> {
        let s = &self.s.selected()?.text;
        let r = from16(s, r);
        *actual = Some(to16(s, r.clone()));
        Some(s[r].to_string())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Cx,
    ) -> Option<UTF16Selection> {
        if !self.editing {
            return None;
        }
        Some(UTF16Selection {
            range: to16(&self.s.selected()?.text, self.range()),
            reversed: self.cursor < self.ui.typing.anchor,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Cx) -> Option<Range<usize>> {
        if !self.editing {
            return None;
        }
        Some(to16(&self.s.selected()?.text, self.ui.typing.mark.clone()?))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Cx) {
        self.ui.typing.mark = None;
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        _: &mut Window,
        cx: &mut Cx,
    ) {
        if !self.editing {
            return;
        }
        let r = r
            .map(|r| from16(&self.s.selected().unwrap().text, r))
            .or(self.ui.typing.mark.clone())
            .unwrap_or(self.range());
        self.replace_range(r, s);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        if !self.editing {
            return;
        }
        self.replace_text_in_range(r, s, w, cx);
        let start = self.cursor.saturating_sub(s.len());
        if !s.is_empty() {
            self.ui.typing.mark = Some(start..self.cursor)
        }
        if let Some(sel) = sel {
            let r = from16(s, sel);
            self.ui.typing.anchor = start + r.start;
            self.cursor = start + r.end
        }
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Cx,
    ) -> Option<Bounds<Pixels>> {
        let n = self.s.selected()?;
        let r = from16(&n.text, range);
        let t = &self.ui.typing;
        let lines = n.lines(t.sys.as_ref()?);
        let row = line_at(&lines, r.start);
        let [x, y, _, _] = self.s.slide().world(n);
        let z = t.zoom;
        Some(Bounds::new(
            point(
                px(t.origin[0] + (x + lines[row].x(r.start)) * z),
                px(t.origin[1] + (y + n.leading() * row as f32) * z),
            ),
            size(px(1.), px(n.leading() * z)),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Cx,
    ) -> Option<usize> {
        if !self.editing {
            return None;
        }
        let t = &self.ui.typing;
        let i = self.text_hit(
            (f32::from(p.x) - t.origin[0]) / t.zoom,
            (f32::from(p.y) - t.origin[1]) / t.zoom,
        );
        Some(self.s.selected()?.text[..i].encode_utf16().count())
    }
}
#[cfg(test)]
mod tests {
    use super::{Kind, Node, from16, step, to16};
    #[test]
    fn unicode_clusters() {
        let s = "Я👩‍💻е\u{301}";
        let left = step(s, s.len(), true, false);
        assert_eq!(&s[left..], "е\u{301}");
        assert_eq!(step(s, left, true, false), 2);
        assert_eq!(from16(s, to16(s, 2..left)), 2..left)
    }
    #[test]
    fn ranges_follow_typing() {
        let mut n = Node::new(Kind::Text, [0.; 4], 0);
        n.text = "мой текст".into();
        n.format_text(0..6, 1);
        n.format_text(2..6, 2);
        n.color_range(2..6, 0xff8844);
        assert_eq!(n.flags_at(2), 3);
        n.splice_text(2..6, "ой!", None);
        assert_eq!(n.flags_at(6), 3);
        assert_eq!(n.color_at(6), 0xff8844);
        assert_eq!(n.flags_at(7), 0);
        n.splice_text(0..7, "", None);
        assert!(n.spans.is_empty());
    }
}
