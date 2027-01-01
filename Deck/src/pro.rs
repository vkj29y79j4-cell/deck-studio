use super::*;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub count: u8,
    pub gutter: u8,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            count: 12,
            gutter: 16,
        }
    }
}
impl Grid {
    pub fn valid(self) -> bool {
        matches!(self.count, 4 | 6 | 8 | 12) && matches!(self.gutter, 0 | 8 | 16 | 24 | 32)
    }
    // The slide inset is the outer margin. Preserve a positive column width
    // even on a narrow content area with an unusually large gutter.
    pub fn columns(self, slide: &Slide) -> impl Iterator<Item = (f32, f32)> {
        let [x, _, width, _] = slide.content();
        let n = self.count as f32;
        let gap = (self.gutter as f32).min((width - n) / (n - 1.));
        let size = (width - (n - 1.) * gap) / n;
        (0..self.count).map(move |i| (x + i as f32 * (size + gap), size))
    }
}
impl Deck {
    pub fn for_export(&self, selection: Option<&[usize]>) -> Deck {
        let slides = self
            .slides
            .iter()
            .enumerate()
            .filter(|(i, s)| !s.hidden && selection.is_none_or(|ids| ids.contains(i)))
            .map(|(_, s)| s.clone())
            .collect();
        Deck {
            slides,
            preset: self.preset,
            styles: self.styles.clone(),
            version: self.version,
            grid: self.grid,
        }
    }
}

// Independent from the system clipboard and the layer clipboard. Never retain
// image bytes, content, identity, or a reference to a style in another deck.
pub struct Appearance {
    kind: Kind,
    color: u32,
    end: Option<u32>,
    angle: f32,
    opacity: f32,
    radius: f32,
    stroke: f32,
    font: f32,
    bold: bool,
    serif: bool,
    family: String,
    decoration: u8,
    line_pct: u16,
    justify: u8,
    variant: u8,
}
impl Appearance {
    pub fn capture(n: &Node) -> Self {
        Self {
            kind: n.kind,
            color: n.color,
            end: n.fill.end,
            angle: n.fill.angle,
            opacity: n.opacity,
            radius: n.radius,
            stroke: n.stroke,
            font: n.font,
            bold: n.bold,
            serif: n.serif,
            family: n.family.clone(),
            decoration: n.decoration,
            line_pct: n.line_pct,
            justify: n.justify,
            variant: n.variant,
        }
    }
    pub fn compatible(&self, k: Kind) -> bool {
        self.kind == k
            || !self.kind.block() && !k.block() && self.kind != Kind::Text && k != Kind::Text
    }
    fn apply(&self, n: &mut Node) {
        n.color = self.color;
        n.opacity = self.opacity;
        if n.kind == Kind::Text {
            n.family.clone_from(&self.family);
            n.font = self.font;
            n.bold = self.bold;
            n.serif = self.serif;
            n.line_pct = self.line_pct;
            n.decoration = self.decoration;
            n.justify = self.justify;
            if n.role.is_some() {
                n.role_overrides |= 15;
            }
        } else if n.kind.block() {
            n.font = self.font;
            n.radius = self.radius;
            if n.kind != Kind::Code {
                n.variant = self.variant;
            }
        } else {
            if n.fill.image.is_none() && n.kind != Kind::Icon {
                n.fill.end = self.end;
                n.fill.angle = self.angle;
            }
            n.radius = self.radius;
            n.stroke = self.stroke;
        }
    }
    pub fn paste(&self, slide: &mut Slide, ids: &[Id]) -> usize {
        let mut changed = 0;
        for &id in ids {
            if !self.compatible(slide.get(id).kind) || slide.blocked(id, true) {
                continue;
            }
            if let Some(n) = slide.nodes.iter_mut().find(|n| n.id == id) {
                self.apply(n);
                changed += 1;
            }
        }
        changed
    }
}
fn contrast_ratio(a: u32, b: u32) -> f32 {
    fn luminance(rgb: u32) -> f32 {
        let channel = |shift: u32| {
            let c = ((rgb >> shift) & 255) as f32 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(crate) fn readable_ink(colors: [u32; 5], bg: u32) -> u32 {
    [
        colors[1], colors[0], colors[3], colors[4], colors[2], 0, 0xffffff,
    ]
    .into_iter()
    .find(|&ink| contrast_ratio(ink, bg) >= 4.5)
    .unwrap_or(INK)
}

// Only infer a backdrop when the whole text box is on one solid surface.
fn text_warning(s: &Slide, index: usize, prior: &[(usize, [f32; 4])]) -> Option<&'static str> {
    let n = &s.nodes[index];
    let [x, y, w, h] = s.visible_bounds(n);
    let mut bg = (s.fill.image.is_none() && s.fill.end.is_none()).then_some(s.bg);
    let mut covered = false;
    for &(i, [l, t, width, height]) in prior.iter().rev() {
        if x + w <= l || l + width <= x || y + h <= t || t + height <= y {
            continue;
        }
        let under = &s.nodes[i];
        if under.kind == Kind::Text {
            // The original automatic title/body pair had no shared frame.
            let auto = |v: &Node| v.motion == 1 && v.modes[1] == model::Mode::Hug;
            if (auto(n) || auto(under))
                && n.rotation == 0.
                && under.rotation == 0.
                && (x + w).min(l + width) - x.max(l) > 2.
                && (y + h).min(t + height) - y.max(t) > 2.
            {
                return Some("Text overlap");
            }
            continue;
        }
        let solid = under.fill.image.is_none() && under.fill.end.is_none();
        if covered || (under.kind == Kind::Frame && solid && under.color == 0) {
            continue;
        }
        covered = true;
        bg = (solid
            && matches!(under.kind, Kind::Frame | Kind::Rectangle)
            && under.rotation == 0.
            && under.compound.is_none()
            && s.alpha(under) >= 0.999
            && l <= x
            && t <= y
            && l + width >= x + w
            && t + height >= y + h)
            .then_some(under.color);
    }
    if n.spans.iter().any(|span| span.color.is_some()) {
        return None;
    }
    let threshold = if n.font >= 24. || (n.bold && n.font >= 18.67) {
        3.
    } else {
        4.5
    };
    (contrast_ratio(n.color, bg?) < threshold).then_some("Low contrast")
}

pub struct Hit {
    pub page: usize,
    pub id: Option<Id>,
    pub kind: &'static str,
    pub label: String,
    pub locked: bool,
    pub ranges: Vec<Range<usize>>,
}
#[derive(Default)]
pub struct Finder {
    pub audit: Option<bool>,
    pub pages: usize,
    pub query: String,
    pub replacement: String,
    pub replace: bool,
    pub field: usize,
    pub active: usize,
    pub hits: Vec<Hit>,
    pub confirm: bool,
    pub note: String,
    pub select_all: bool,
}
fn clip(text: &str, start: usize) -> String {
    let prefix = text[..start]
        .chars()
        .rev()
        .take(20)
        .map(char::len_utf8)
        .sum::<usize>();
    let mut s = if start > prefix {
        "…".into()
    } else {
        String::new()
    };
    s.extend(
        text[start - prefix..]
            .chars()
            .take(92)
            .map(|c| if c.is_control() { ' ' } else { c }),
    );
    s
}
impl Finder {
    pub fn update(&mut self, deck: &Deck) {
        self.hits.clear();
        self.active = 0;
        self.confirm = false;
        self.note.clear();
        let q = self.query.as_str();
        let number = q.strip_prefix('#').and_then(|s| s.parse::<usize>().ok());
        if q.is_empty() || number.is_some() {
            for (i, s) in deck.slides.iter().enumerate() {
                if number.is_some_and(|n| n != i + 1) {
                    continue;
                }
                let title = s
                    .nodes
                    .iter()
                    .find(|n| {
                        n.kind == Kind::Text && !s.blocked(n.id, false) && !n.text.trim().is_empty()
                    })
                    .map_or("Untitled", |n| n.text.as_str());
                self.hits.push(Hit {
                    page: i,
                    id: None,
                    label: clip(title, 0),
                    kind: "Slide",
                    locked: false,
                    ranges: vec![],
                });
            }
            return;
        }
        let Ok(re) = RegexBuilder::new(&regex::escape(q))
            .case_insensitive(true)
            .build()
        else {
            return;
        };
        for (page, s) in deck.slides.iter().enumerate() {
            for n in &s.nodes {
                let content = matches!(n.kind, Kind::Text | Kind::Code | Kind::Table | Kind::Chart);
                let first = content.then(|| re.find(&n.text)).flatten();
                let name = n.name();
                if first.is_none() && !re.is_match(&name) {
                    continue;
                }
                if s.blocked(n.id, false) {
                    continue;
                }
                let locked = s.blocked(n.id, true);
                let label = first.map_or_else(|| clip(&name, 0), |m| clip(&n.text, m.start()));
                let ranges = if first.is_some() && n.kind == Kind::Text && !locked && !s.hidden {
                    re.find_iter(&n.text).map(|m| m.range()).collect()
                } else {
                    vec![]
                };
                let kind = match n.kind {
                    Kind::Text => "Text",
                    Kind::Code => "Code",
                    Kind::Chart => "Chart",
                    Kind::Table => "Table",
                    Kind::Frame => "Frame",
                    _ => "Layer",
                };
                self.hits.push(Hit {
                    page,
                    id: Some(n.id),
                    label,
                    kind,
                    locked,
                    ranges,
                });
            }
        }
    }
    pub fn review(
        deck: &Deck,
        selected: Option<&[usize]>,
        measure: impl Fn(&Node) -> [f32; 2],
    ) -> Self {
        let mut state = Self {
            audit: Some(selected.is_some()),
            ..Default::default()
        };
        state.hits = crate::export::issues(deck, selected);
        for (page, s) in deck.slides.iter().enumerate() {
            if s.hidden || selected.is_some_and(|ids| !ids.contains(&page)) {
                continue;
            }
            state.pages += 1;
            let mut seen = false;
            let mut prior = Vec::new();
            for (index, n) in s.nodes.iter().enumerate() {
                if s.blocked(n.id, false) || s.alpha(n) <= 0.001 {
                    continue;
                }
                seen = true;
                let [x, y, w, h] = s.visible_bounds(n);
                let reason = if x + w <= 0. || y + h <= 0. || x >= 1280. || y >= 720. {
                    Some("Off slide")
                } else if x < -0.5 || y < -0.5 || x + w > 1280.5 || y + h > 720.5 {
                    Some("Crosses edge")
                } else if n.kind == Kind::Table && n.text.trim().is_empty() {
                    Some("Empty table")
                } else if n.kind == Kind::Chart && blocks::suspect_header(&n.text) {
                    Some("Check header")
                } else if n.kind == Kind::Text {
                    if n.text.trim().is_empty() {
                        Some("Empty text")
                    } else {
                        let size = measure(n);
                        if size[0] > n.rect[2] + 2.5 || size[1] > n.rect[3] + 0.5 {
                            Some("Text overflow")
                        } else {
                            text_warning(s, index, &prior)
                        }
                    }
                } else {
                    None
                };
                prior.push((index, [x, y, w, h]));
                if let Some(reason) = reason {
                    let label = if n.name().trim().is_empty() {
                        format!("{:?}", n.kind)
                    } else {
                        clip(&n.name(), 0)
                    };
                    state.hits.push(Hit {
                        page,
                        id: Some(n.id),
                        label,
                        kind: reason,
                        locked: s.blocked(n.id, true),
                        ranges: vec![],
                    });
                }
            }
            if !seen && s.fill.image.is_none() {
                state.hits.push(Hit {
                    page,
                    id: None,
                    label: "No visible layers".into(),
                    kind: "Empty slide",
                    locked: false,
                    ranges: vec![],
                });
            }
        }
        state
    }
    pub fn total(&self) -> usize {
        self.hits.iter().map(|h| h.ranges.len()).sum()
    }
    pub fn step(&mut self, delta: isize) {
        self.confirm = false;
        self.active = self
            .active
            .saturating_add_signed(delta)
            .min(self.hits.len().saturating_sub(1));
    }
    fn replace_in(&self, deck: &mut Deck, all: bool) -> usize {
        let mut count = 0;
        for (index, h) in self.hits.iter().enumerate() {
            if (!all && index != self.active) || h.ranges.is_empty() {
                continue;
            }
            let s = &mut deck.slides[h.page];
            let Some(n) = s.nodes.iter_mut().find(|n| Some(n.id) == h.id) else {
                continue;
            };
            n.replace_matches(&h.ranges, &self.replacement);
            count += h.ranges.len();
        }
        count
    }
}
impl Editor {
    pub fn open_finder(&mut self, replace: bool) {
        let mut f = Finder {
            replace,
            ..Default::default()
        };
        f.update(&self.s.doc);
        f.active = self.s.i;
        self.ui.finder = Some(f);
    }
    pub fn go_hit(&mut self, index: usize, w: &Window, cx: &mut Cx) {
        let Some(f) = self.ui.finder.take() else {
            return;
        };
        let Some(hit) = f.hits.get(index) else { return };
        self.status.clear();
        self.ui.slide_grid = false;
        self.s.i = hit.page;
        self.ui.slide_sel = vec![hit.page];
        self.s.sel = hit.id.filter(|_| !hit.locked).into_iter().collect();
        self.ui.tree.revealed = None;
        self.ui.slide_focus = self.s.sel.is_empty();
        self.ui.camera = None;
        self.zoom = 1.;
        self.pan = [0.; 2];
        if hit.id.is_some() {
            self.layers = true;
            self.hide = false;
            if hit.locked {
                self.status = "Layer locked".into();
            } else if let Some([xs, ys]) = snap::bounds(self.s.slide(), &self.s.sel)
                && (xs[0] < 0. || xs[2] > 1280. || ys[0] < 0. || ys[2] > 720.)
            {
                self.viewport(Cmd::FocusSelection, w, cx);
            }
            if !hit.locked
                && matches!(
                    hit.kind,
                    "Chart data" | "Check header" | "Cell overflow" | "Empty table"
                )
            {
                self.edit_block();
                if let Some(d) = self.ui.draft.as_mut() {
                    if hit.kind == "Cell overflow" {
                        if let Some(cell) = blocks::table_layout(&d.node).overflow.as_deref() {
                            d.select(
                                cell[1..].parse::<usize>().unwrap_or(1) - 1,
                                (cell.as_bytes()[0] - b'A') as usize,
                            );
                        }
                    }
                    if hit.kind == "Chart data"
                        && let Some((r, c)) = blocks::invalid_chart_cells(&d.rows).into_iter().min()
                    {
                        d.select(r, c);
                    }
                }
            }
        } else {
            self.layers = false;
        }
        cx.notify();
    }
    pub fn replace_hits(&mut self, all: bool, w: &Window, cx: &mut Cx) {
        let Some(mut f) = self.ui.finder.take() else {
            return;
        };
        if all && !f.confirm {
            f.confirm = true;
        } else {
            let before = self.s.clone();
            let index = f.active;
            let count = f.replace_in(&mut self.s.doc, all);
            if self.s.doc != before.doc {
                for (slide, old) in self.s.doc.slides.iter_mut().zip(&before.doc.slides) {
                    if slide != old {
                        slide.layout(|n| view::measure(n, w));
                    }
                }
                if let Err(e) = self.s.doc.validate() {
                    self.s = before;
                    f.note = e;
                    f.confirm = false;
                } else {
                    self.record(before);
                    f.update(&self.s.doc);
                    f.active = index.min(f.hits.len().saturating_sub(1));
                    f.note = format!("{count} replaced  ·  ⌘Z to undo");
                }
            } else {
                f.confirm = false;
                f.note = "No changes".into();
            }
        }
        self.ui.finder = Some(f);
        cx.notify();
    }
    pub fn finder_key(&mut self, k: &Keystroke, w: &mut Window, cx: &mut Cx) {
        let Some(f) = self.ui.finder.as_mut() else {
            return;
        };
        cx.notify();
        cx.stop_propagation();
        if f.audit.is_some() {
            match k.key.as_str() {
                "escape" => self.ui.finder = None,
                "up" => f.step(-1),
                "down" => f.step(1),
                "enter" if !f.hits.is_empty() => {
                    let i = f.active;
                    self.go_hit(i, w, cx);
                }
                _ => {}
            }
            return;
        }
        match k.key.as_str() {
            "escape" if f.confirm => f.confirm = false,
            "escape" => self.ui.finder = None,
            "z" if k.modifiers.platform => {
                self.ui.finder = None;
                self.run(
                    if k.modifiers.shift {
                        Cmd::Redo
                    } else {
                        Cmd::Undo
                    },
                    w,
                    cx,
                );
            }
            "enter" if k.modifiers.platform && f.replace && f.total() > 0 => {
                self.replace_hits(true, w, cx)
            }
            "enter" if f.field == 1 => self.replace_hits(false, w, cx),
            "enter" if !f.hits.is_empty() => {
                let i = f.active;
                self.go_hit(i, w, cx);
            }
            "up" => f.step(-1),
            "down" => f.step(1),
            "tab" => {
                f.replace = true;
                f.field = 1 - f.field;
                f.confirm = false;
                f.select_all = false;
            }
            "f" if k.modifiers.platform => {
                f.field = 0;
                f.select_all = true;
                f.confirm = false;
            }
            "a" if k.modifiers.platform => {
                f.select_all = true;
                f.confirm = false;
            }
            _ => {
                let input = if f.field == 0 {
                    &mut f.query
                } else {
                    &mut f.replacement
                };
                if k.key == "backspace" || k.key == "delete" {
                    if f.select_all || k.modifiers.platform {
                        input.clear()
                    } else {
                        input.pop();
                    }
                } else if let Some(v) = blocks::typed(k, cx) {
                    if f.select_all {
                        input.clear();
                    }
                    input.extend(
                        v.chars()
                            .filter(|c| !c.is_control())
                            .take(160usize.saturating_sub(input.chars().count())),
                    );
                } else {
                    return;
                }
                f.select_all = false;
                f.confirm = false;
                f.note.clear();
                if f.field == 0 {
                    f.update(&self.s.doc)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn grid_fits_insets_and_legacy_files() {
        let d = showcase::build();
        let cols: Vec<_> = d.grid.columns(&d.slides[1]).collect();
        assert_eq!(cols.len(), 12);
        assert_eq!(cols[0], (66., 81.));
        assert_eq!(cols[11].0 + cols[11].1, 1214.);
        let mut v = serde_json::to_value(&d).unwrap();
        v.as_object_mut().unwrap().remove("grid");
        let mut old: Deck = serde_json::from_value(v).unwrap();
        assert_eq!(old.grid, Grid::default());
        old.grid.count = 0;
        assert!(old.validate().is_err());
    }
    #[::core::prelude::v1::test]
    fn replace_preserves_runs_and_respects_locks() {
        let mut d = demo();
        for s in &mut d.slides {
            let n = &mut s.nodes[0];
            n.text = "Июль июль!".into();
            n.format_text(0.."Июль".len(), 2);
        }
        d.slides[1].nodes[0].locked = true;
        d.slides[2].hidden = true;
        let mut f = Finder {
            query: "июль".into(),
            replacement: "Май".into(),
            ..Default::default()
        };
        f.update(&d);
        assert_eq!(f.total(), 2);
        assert_eq!(f.replace_in(&mut d, true), 2);
        let n = &d.slides[0].nodes[0];
        assert_eq!(n.text, "Май Май!");
        assert_ne!(n.flags_at(0), n.flags_at("Май ".len()));
        for s in &d.slides[1..] {
            assert_eq!(s.nodes[0].text, "Июль июль!");
        }
    }
    #[::core::prelude::v1::test]
    fn review_and_export_share_scope() {
        let mut d = demo();
        d.slides[1].hidden = true;
        d.slides[2].nodes.clear();
        let sel = Some(&[2usize, 1, 0, 2][..]);
        let out = d.for_export(sel);
        assert!(out.slides == [d.slides[0].clone(), d.slides[2].clone()]);
        let f = Finder::review(&d, sel, |_| [0., 0.]);
        assert_eq!(f.pages, 2);
        assert!(f.hits.iter().any(|h| h.page == 2 && h.id.is_none()));
        assert!(f.hits.iter().all(|h| h.page != 1));
    }
    #[::core::prelude::v1::test]
    fn paste_preserves_text_and_skips_locked_targets() {
        let mut d = demo();
        let s = &mut d.slides[1];
        let mut src = s.nodes[0].clone();
        src.font = 42.;
        let style = Appearance::capture(&src);
        s.nodes[0].locked = true;
        let ids = [s.nodes[0].id, s.nodes[1].id];
        let text = s.nodes[1].text.clone();
        assert_eq!(style.paste(s, &ids), 1);
        assert_eq!(s.nodes[1].font, 42.);
        assert_eq!(s.nodes[1].text, text);
        assert_ne!(s.nodes[0].font, 42.);
    }
}

#[::core::prelude::v1::test]
fn review_readability_and_card_backgrounds() {
    let mut d = demo();
    d.slides.truncate(1);
    let slide = &mut d.slides[0];
    slide.bg = INK;
    let mut text = Node::new(Kind::Text, [60., 40., 300., 60.], INK);
    text.motion = 1;
    text.modes[1] = model::Mode::Hug;
    slide.nodes = vec![text.clone()];
    let review = |doc: &Deck| {
        Finder::review(doc, None, |_| [100., 60.])
            .hits
            .into_iter()
            .map(|h| h.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(review(&d), vec!["Low contrast"]);
    d.slides[0]
        .nodes
        .insert(0, Node::new(Kind::Rectangle, [20., 20., 460., 180.], PAPER));
    assert!(review(&d).is_empty());
    text.id = Id::new_v4();
    text.rect[1] = 88.;
    d.slides[0].nodes.push(text);
    assert_eq!(review(&d), vec!["Text overlap"]);
    for (_, colors) in PALETTES {
        for bg in [INK, PAPER, 0x777777, 0x101010, 0xffffff, 0] {
            assert!(contrast_ratio(readable_ink(colors, bg), bg) >= 4.5);
        }
    }
}
