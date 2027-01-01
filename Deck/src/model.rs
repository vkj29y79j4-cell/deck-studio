use serde::{Deserialize, Serialize};
use std::{io::Write, path::Path};
use taffy::prelude::*;
use uuid::Uuid;

pub type Id = Uuid;
#[derive(Clone, Copy, Debug, PartialEq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Icon,
    Code,
    Table,
    Chart,
    Line,
    Arrow,
    Triangle,
    Diamond,
    Star,
    Hexagon,
    Text,
    Rectangle,
    Ellipse,
    Frame,
}
#[derive(Clone, Copy, Debug, PartialEq, Hash, Serialize, Deserialize)]
pub enum Mode {
    Fixed,
    Hug,
    Fill,
}
#[derive(Clone, Copy, Debug, PartialEq, Hash, Serialize, Deserialize)]
pub enum Flow {
    Free,
    Row,
    Column,
    Grid,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChartFrame {
    pub line: f32,
    pub zero: f32,
    pub positions: Vec<f32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StyleRole {
    Heading,
    Body,
    Accent,
}
impl StyleRole {
    pub const ALL: [StyleRole; 3] = [StyleRole::Heading, StyleRole::Body, StyleRole::Accent];
    pub fn label(self) -> &'static str {
        match self {
            StyleRole::Heading => "Heading",
            StyleRole::Body => "Body",
            StyleRole::Accent => "Accent",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextToken {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub color: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeckStyles {
    pub heading: TextToken,
    pub body: TextToken,
    pub accent: TextToken,
}
impl DeckStyles {
    pub fn for_preset(preset: usize) -> Self {
        let pal = PALETTES[preset.min(PALETTES.len() - 1)].1;
        Self {
            heading: TextToken {
                family: "Georgia".into(),
                size: 72.,
                bold: false,
                color: pal[1],
            },
            body: TextToken {
                family: "Helvetica Neue".into(),
                size: 24.,
                bold: false,
                color: pal[1],
            },
            accent: TextToken {
                family: "Helvetica Neue".into(),
                size: 22.,
                bold: true,
                color: pal[2],
            },
        }
    }
    pub fn get(&self, role: StyleRole) -> &TextToken {
        match role {
            StyleRole::Heading => &self.heading,
            StyleRole::Body => &self.body,
            StyleRole::Accent => &self.accent,
        }
    }
    pub fn get_mut(&mut self, role: StyleRole) -> &mut TextToken {
        match role {
            StyleRole::Heading => &mut self.heading,
            StyleRole::Body => &mut self.body,
            StyleRole::Accent => &mut self.accent,
        }
    }
}
fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<StyleRole>,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub role_overrides: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compound: Option<crate::boolean::Mask>,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub variant: u8,
    #[serde(default)]
    pub highlight: usize,
    #[serde(default)]
    pub motion: u8,
    #[serde(skip)]
    pub travel: f32,
    #[serde(skip)]
    pub chart_frame: Option<ChartFrame>,

    #[serde(default)]
    pub origin: Option<Id>,
    #[serde(default)]
    pub flip: [bool; 2],
    #[serde(default = "stroke_default")]
    pub stroke: f32,
    #[serde(default = "opaque")]
    pub opacity: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub fill: PaintStyle,
    #[serde(default)]
    pub padding: Option<[f32; 4]>,
    pub id: Id,
    pub parent: Option<Id>,
    pub kind: Kind,
    pub rect: [f32; 4],
    pub color: u32,
    pub text: String,
    pub font: f32,
    pub bold: bool,
    pub serif: bool,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub justify: u8,
    #[serde(default)]
    pub decoration: u8,
    #[serde(default = "default_leading")]
    pub line_pct: u16,
    #[serde(default)]
    pub spans: Vec<crate::typekit::Span>,
    pub radius: f32,
    pub flow: Flow,
    #[serde(default)]
    pub anchor: u8,
    #[serde(default = "default_columns")]
    pub columns: u8,
    pub gap: f32,
    pub pad: f32,
    pub modes: [Mode; 2],
}
fn default_columns() -> u8 {
    2
}
fn default_leading() -> u16 {
    118
}
impl Node {
    pub fn new(kind: Kind, rect: [f32; 4], color: u32) -> Self {
        Self {
            role: None,
            role_overrides: 0,
            unit: String::new(),
            compound: None,
            label: String::new(),
            variant: 0,
            highlight: 0,
            motion: 0,
            travel: 0.,
            chart_frame: None,
            origin: None,
            flip: [false; 2],
            stroke: stroke_default(),
            opacity: 1.,
            rotation: 0.,
            hidden: false,
            locked: false,
            fill: Default::default(),
            padding: None,
            id: Id::new_v4(),
            parent: None,
            kind,
            rect,
            color,
            text: "Text".into(),
            font: 44.,
            bold: false,
            serif: false,
            family: String::new(),
            justify: 0,
            decoration: 0,
            line_pct: 118,
            spans: vec![],
            radius: if kind == Kind::Rectangle { 16. } else { 0. },
            flow: Flow::Free,
            anchor: 0,
            columns: 2,
            gap: 16.,
            pad: 24.,
            modes: if kind == Kind::Text {
                [Mode::Hug; 2]
            } else {
                [Mode::Fixed; 2]
            },
        }
    }
    pub fn name(&self) -> String {
        if !self.label.is_empty() {
            return self.label.clone();
        }
        if self.kind == Kind::Text {
            self.text.chars().take(24).collect()
        } else {
            format!("{:?}", self.kind)
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub inset: [f32; 4],
    #[serde(default = "default_time")]
    pub duration: f32,
    #[serde(default)]
    pub fill: PaintStyle,
    #[serde(default)]
    pub transition: u8,
    pub bg: u32,
    pub nodes: Vec<Node>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ValidationError {
    pub message: String,
    pub slide: Option<usize>,
    pub node: Option<Id>,
    pub layer_name: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deck {
    #[serde(default)]
    pub grid: crate::pro::Grid,
    #[serde(default)]
    pub preset: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub styles: Option<DeckStyles>,
    pub version: u32,
    pub slides: Vec<Slide>,
}
impl Deck {
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate_detailed().map_err(|e| e.message)?;
        let save = || -> std::io::Result<()> {
            let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            {
                let mut out = std::io::BufWriter::new(tmp.as_file_mut());
                crate::storage::write(&mut out, self, None).map_err(std::io::Error::other)?;
                out.flush()?;
            }
            tmp.as_file().sync_all()?;
            tmp.persist(path)?;
            Ok(())
        };
        save().map_err(|e| e.to_string())
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        crate::storage::read(path).map(|v| v.0)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.validate_detailed().map_err(|e| e.message)
    }
    pub fn validate_detailed(&self) -> Result<(), ValidationError> {
        let d = self;
        if !d.grid.valid() || d.version != 1 || d.slides.is_empty() || d.preset >= PALETTES.len() {
            return Err(ValidationError {
                message: "Unsupported document".into(),
                slide: None,
                node: None,
                layer_name: None,
            });
        }
        for (si, s) in d.slides.iter().enumerate() {
            if !s.fill.placement.valid()
                || s.inset.iter().any(|v| !v.is_finite() || *v < 0.)
                || s.inset[0] + s.inset[2] > 1152.
                || s.inset[1] + s.inset[3] > 640.
                || !s.duration.is_finite()
                || !(0.1..=5.).contains(&s.duration)
            {
                return Err(ValidationError {
                    message: format!("Invalid slide dimensions or duration on slide {}", si + 1),
                    slide: Some(si),
                    node: None,
                    layer_name: None,
                });
            }
            let mut known = std::collections::HashSet::new();
            for n in &s.nodes {
                let mut end = 0;
                for span in &n.spans {
                    if span.start < end
                        || span.end <= span.start
                        || !n.text.is_char_boundary(span.start)
                        || !n.text.is_char_boundary(span.end)
                    {
                        return Err(ValidationError {
                            message: format!(
                                "Invalid text range in \"{}\" on slide {}",
                                n.name(),
                                si + 1
                            ),
                            slide: Some(si),
                            node: Some(n.id),
                            layer_name: Some(n.name()),
                        });
                    }
                    end = span.end;
                }
                if !n.rect.iter().all(|v| v.is_finite() && v.abs() < 1e6) {
                    return Err(ValidationError {
                        message: format!(
                            "Invalid layer \"{}\": geometry out of bounds on slide {}",
                            n.name(),
                            si + 1
                        ),
                        slide: Some(si),
                        node: Some(n.id),
                        layer_name: Some(n.name()),
                    });
                }
                if n.compound
                    .as_ref()
                    .is_some_and(|m| n.kind != Kind::Rectangle || !m.valid())
                    || !n.fill.placement.valid()
                    || n.anchor > 8
                    || !(1..=24).contains(&n.columns)
                    || !n.rotation.is_finite()
                    || !(0.0..=1.0).contains(&n.opacity)
                    || !(80..=250).contains(&n.line_pct)
                    || n.justify > 2
                    || n.parent.is_some_and(|p| !known.contains(&p))
                    || !known.insert(n.id)
                    || n.font < 1.
                    || n.font > 512.
                    || n.rect[2] <= 0.
                    || n.rect[3] <= 0.
                    || !n.gap.is_finite()
                    || n.gap < 0.
                    || !n.pad.is_finite()
                    || n.pad < 0.
                {
                    return Err(ValidationError {
                        message: format!("Invalid layer \"{}\" on slide {}", n.name(), si + 1),
                        slide: Some(si),
                        node: Some(n.id),
                        layer_name: Some(n.name()),
                    });
                }
            }
        }
        Ok(())
    }
}
impl Slide {
    pub fn get(&self, id: Id) -> &Node {
        self.nodes.iter().find(|n| n.id == id).unwrap()
    }
    pub fn descendants(&self, ids: &[Id]) -> Vec<Id> {
        let mut out = ids.to_vec();
        for n in &self.nodes {
            if n.parent.is_some_and(|p| out.contains(&p)) && !out.contains(&n.id) {
                out.push(n.id)
            }
        }
        out
    }
    pub fn layout(&mut self, measure: impl Fn(&Node) -> [f32; 2]) {
        let mut tree = TaffyTree::<()>::new();
        tree.disable_rounding();
        let mut map = std::collections::HashMap::new();
        for n in self.nodes.iter().rev() {
            let auto = n.parent.is_some_and(|id| self.get(id).flow != Flow::Free);
            let intrinsic = if n.kind == Kind::Text {
                measure(n)
            } else {
                [n.rect[2], n.rect[3]]
            };
            let dim = |i: usize| match n.modes[i] {
                Mode::Hug if n.flow != Flow::Free => auto_size(),
                Mode::Hug => length(intrinsic[i].max(1.)),
                Mode::Fill if auto => {
                    let p = self.get(n.parent.unwrap());
                    if p.modes[i] == Mode::Hug {
                        length(intrinsic[i])
                    } else if p.flow == Flow::Grid {
                        percent(1f32)
                    } else if (p.flow == Flow::Row) == (i == 0) {
                        length(0f32)
                    } else {
                        percent(1f32)
                    }
                }
                Mode::Fill => percent(1f32),
                _ => length(n.rect[2 + i]),
            };
            let grow = auto && {
                let p = self.get(n.parent.unwrap());
                let i = usize::from(p.flow == Flow::Column);
                n.modes[i] == Mode::Fill && p.modes[i] != Mode::Hug
            };
            let kids: Vec<_> = self
                .nodes
                .iter()
                .filter(|x| x.parent == Some(n.id))
                .map(|x| map[&x.id])
                .collect();
            let grid = n.flow == Flow::Grid;
            let col = n.flow == Flow::Column;
            let (ax, ay) = ((n.anchor % 3) as usize, (n.anchor / 3) as usize);
            let items = [AlignItems::Start, AlignItems::Center, AlignItems::End];
            let content = [AlignContent::Start, AlignContent::Center, AlignContent::End];
            let tracks = |count: usize, axis: usize| {
                (0..count)
                    .map(|_| {
                        if n.modes[axis] == Mode::Hug {
                            taffy::prelude::auto()
                        } else {
                            taffy::style_helpers::flex(1f32)
                        }
                    })
                    .collect()
            };
            let cols = n.columns as usize;
            let rows = if grid {
                self.nodes
                    .iter()
                    .filter(|x| x.parent == Some(n.id) && !x.hidden)
                    .count()
                    .div_ceil(cols)
            } else {
                0
            };
            let style = Style {
                display: if n.hidden {
                    Display::None
                } else if grid {
                    Display::Grid
                } else {
                    Display::Flex
                },
                size: Size {
                    width: dim(0),
                    height: dim(1),
                },
                min_size: Size {
                    width: length(1f32),
                    height: length(1f32),
                },
                flex_direction: if n.flow == Flow::Column {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                },
                position: if auto {
                    Position::Relative
                } else {
                    Position::Absolute
                },
                inset: if auto {
                    taffy::prelude::auto()
                } else {
                    Rect {
                        left: length(if n.modes[0] == Mode::Fill {
                            0.
                        } else {
                            n.rect[0]
                        }),
                        top: length(if n.modes[1] == Mode::Fill {
                            0.
                        } else {
                            n.rect[1]
                        }),
                        right: taffy::prelude::auto(),
                        bottom: taffy::prelude::auto(),
                    }
                },
                padding: if n.flow == Flow::Free {
                    length(0f32)
                } else {
                    {
                        let [l, t, r, b] = n.padding.unwrap_or([n.pad; 4]);
                        Rect {
                            left: length(l),
                            right: length(r),
                            top: length(t),
                            bottom: length(b),
                        }
                    }
                },
                gap: length(n.gap),
                flex_grow: if grow { 1. } else { 0. },
                flex_shrink: 0.,
                align_items: Some(items[if col { ax } else { ay }]),
                justify_content: Some(content[if col { ay } else { ax }]),
                justify_items: grid.then_some(items[ax]),
                align_content: grid.then_some(content[ay]),
                grid_template_columns: tracks(if grid { cols } else { 0 }, 0),
                grid_template_rows: tracks(rows, 1),
                ..Default::default()
            };
            map.insert(n.id, tree.new_with_children(style, &kids).unwrap());
        }
        let roots: Vec<_> = self
            .nodes
            .iter()
            .filter(|n| n.parent.is_none())
            .map(|n| map[&n.id])
            .collect();
        let [_, _, width, height] = self.content();
        let root = tree
            .new_with_children(
                Style {
                    size: Size {
                        width: length(width),
                        height: length(height),
                    },
                    ..Default::default()
                },
                &roots,
            )
            .unwrap();
        tree.compute_layout(root, Size::MAX_CONTENT).unwrap();
        let self_visible: std::collections::HashSet<_> = self
            .nodes
            .iter()
            .filter(|n| !self.blocked(n.id, false))
            .map(|n| n.id)
            .collect();
        for n in &mut self.nodes {
            if !self_visible.contains(&n.id) {
                continue;
            }
            let l = tree.layout(map[&n.id]).unwrap();
            n.rect = [l.location.x, l.location.y, l.size.width, l.size.height];
        }
    }
    pub fn alpha(&self, n: &Node) -> f32 {
        let mut a = n.opacity;
        let mut p = n.parent;
        while let Some(id) = p {
            let parent = self.get(id);
            a *= parent.opacity;
            p = parent.parent
        }
        a
    }
    pub fn world(&self, n: &Node) -> [f32; 4] {
        let mut r = n.rect;
        r[0] += self.inset[0];
        r[1] += self.inset[1];
        let mut p = n.parent;
        while let Some(id) = p {
            let a = self.get(id);
            r[0] += a.rect[0];
            r[1] += a.rect[1];
            p = a.parent
        }
        r
    }
    pub fn visible_bounds(&self, n: &Node) -> [f32; 4] {
        let [x, y, w, h] = self.world(n);
        if n.kind.linear() {
            return n.contour_bounds(x, y, n.rotation);
        }
        if n.rotation == 0. {
            return [x, y, w, h];
        }
        let (s, c) = n.rotation.to_radians().sin_cos();
        let (s, c) = (s.abs(), c.abs());
        let bw = w * c + h * s;
        let bh = h * c + w * s;
        [x + (w - bw) * 0.5, y + (h - bh) * 0.5, bw, bh]
    }
    pub fn group(&mut self, ids: &[Id]) -> Option<Id> {
        let p = self.get(*ids.first()?).parent;
        if ids.iter().any(|id| self.get(*id).parent != p) {
            return None;
        }
        let mut rs: Vec<_> = ids.iter().map(|id| self.get(*id).rect).collect();
        let lo = |i: usize| rs.iter().map(|r| r[i]).fold(f32::INFINITY, f32::min);
        let hi = |i: usize| {
            rs.iter()
                .map(|r| r[i] + r[i + 2])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        let (x, y) = (lo(0), lo(1));
        let mut frame = Node::new(Kind::Frame, [x, y, hi(0) - x, hi(1) - y], 0);
        let axis = usize::from(hi(1) - y - rs[0][3] > hi(0) - x - rs[0][2]);
        rs.sort_by(|a, b| a[axis].total_cmp(&b[axis]));
        frame.flow = if axis == 0 { Flow::Row } else { Flow::Column };
        frame.pad = 0.;
        frame.modes = [Mode::Hug; 2];
        frame.parent = p;
        if rs.len() > 1 {
            frame.gap = (rs[1][axis] - rs[0][axis] - rs[0][axis + 2]).max(0.)
        }
        let id = frame.id;
        let at = self.nodes.iter().position(|n| ids.contains(&n.id))?;
        let mut moved = vec![];
        self.nodes.retain(|n| {
            if ids.contains(&n.id) {
                let mut a = n.clone();
                a.parent = Some(id);
                moved.push(a);
                false
            } else {
                true
            }
        });
        moved.sort_by(|a, b| a.rect[axis].total_cmp(&b.rect[axis]));
        self.nodes
            .splice(at..at, std::iter::once(frame).chain(moved));
        Some(id)
    }
}
fn auto_size() -> Dimension {
    auto()
}
pub const INK: u32 = 0x20201f;
pub const PAPER: u32 = 0xf5f2e9;
pub const RED: u32 = 0xf4512a;
pub fn demo() -> Deck {
    use Kind::*;
    let label = |x, y, font, color, s: &str| {
        let mut n = Node::new(Text, [x, y, 100., 60.], color);
        n.font = font;
        n.text = s.into();
        n.serif = font > 60.;
        n
    };
    let mut a = Slide {
        hidden: false,
        fill: Default::default(),
        transition: 0,
        inset: [0.; 4],
        duration: default_time(),
        bg: PAPER,
        nodes: vec![
            label(68., 54., 21., INK, "STUDIO PRACTICE     /     01"),
            label(58., 184., 145., INK, "Form in\nmotion."),
            label(68., 626., 23., INK, "Studies in geometry and rhythm"),
            label(1128., 626., 23., INK, "01 / 03"),
        ],
    };
    a.nodes[0].bold = true;
    a.nodes[1].line_pct = 93;
    a.nodes[1].format_text(8..15, 2);
    for i in 0..15 {
        let t = i as f32;
        let size = 542. - t * 33.;
        a.nodes.push(Node::new(
            Ellipse,
            [682. + t * 24., 78. + t * 16.5, size, size],
            if i % 2 == 0 { RED } else { PAPER },
        ));
    }
    a.nodes
        .push(Node::new(Ellipse, [1018., 309., 80., 80.], INK));
    let mut b = Slide {
        hidden: false,
        fill: Default::default(),
        transition: 0,
        inset: [0.; 4],
        duration: default_time(),
        bg: INK,
        nodes: vec![
            label(62., 60., 84., PAPER, "A visual vocabulary"),
            label(66., 626., 22., PAPER, "Three elements, one system."),
        ],
    };
    let mut f = Node::new(Frame, [66., 210., 1148., 355.], 0);
    f.flow = Flow::Row;
    f.pad = 0.;
    let id = f.id;
    b.nodes.push(f);
    for (i, c) in [RED, 0xc3b9fa, 0xd7e886].into_iter().enumerate() {
        let mut n = Node::new(Rectangle, [0., 0., 300., 355.], c);
        n.parent = Some(id);
        n.modes = [Mode::Fill; 2];
        let mut l = label(
            30.,
            28.,
            40.,
            INK,
            ["01   Shape", "02   Scale", "03   Color"][i],
        );
        l.parent = Some(n.id);
        b.nodes.extend([n, l]);
    }
    for (index, k) in [(3, Ellipse), (5, Diamond), (7, Star)] {
        let mut mark = Node::new(k, [196., 180., 144., 144.], INK);
        mark.parent = Some(b.nodes[index].id);
        b.nodes.push(mark);
    }
    let mut c = Slide {
        hidden: false,
        fill: Default::default(),
        transition: 0,
        inset: [0.; 4],
        duration: default_time(),
        bg: RED,
        nodes: vec![
            label(64., 60., 22., INK, "Studio Practice     /     Vol. 01"),
            label(58., 242., 156., INK, "Thank you."),
            label(64., 625., 22., INK, "Questions & discussion"),
        ],
    };
    c.nodes[1].format_text(6..10, 2);
    for i in 0..6 {
        let t = i as f32;
        c.nodes.push(Node::new(
            Ellipse,
            [950. + t * 31., 179. + t * 25., 109., 340. - t * 50.],
            if i % 2 == 0 { INK } else { PAPER },
        ));
    }
    Deck {
        grid: Default::default(),
        preset: 0,
        styles: None,
        version: 1,
        slides: vec![a, b, c],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn measure(_: &Node) -> [f32; 2] {
        [90., 32.]
    }
    #[test]
    fn fill_and_nested_coordinates() {
        let mut d = demo();
        let s = &mut d.slides[1];
        s.layout(measure);
        let r = s.world(&s.nodes[3]);
        assert_eq!(r, [66., 210., 372., 355.]);
        assert_eq!(s.world(&s.nodes[4])[0], 96.);
        s.nodes[2].pad = 12.;
        s.layout(measure);
        assert_eq!(s.world(&s.nodes[3]), [78., 222., 364., 331.]);
        let old = s.clone();
        s.layout(measure);
        assert_eq!(old, *s);
    }
    #[test]
    fn grouping_hug_and_release() {
        let mut s = Slide {
            hidden: false,
            fill: Default::default(),
            transition: 0,
            inset: [0.; 4],
            duration: default_time(),
            bg: PAPER,
            nodes: vec![
                Node::new(Kind::Rectangle, [10., 15., 80., 30.], RED),
                Node::new(Kind::Rectangle, [105., 15., 50., 30.], RED),
            ],
        };
        let ids = [s.nodes[1].id, s.nodes[0].id];
        let id = s.group(&ids).unwrap();
        s.layout(measure);
        assert_eq!(s.get(id).rect, [10., 15., 145., 30.]);
        assert_eq!(s.world(s.get(ids[0]))[0], 105.);
        s.nodes[0].gap = 25.;
        s.layout(measure);
        assert_eq!(s.get(id).rect[2], 155.);
        let before = s.world(s.get(ids[0]));
        s.nodes[0].flow = Flow::Free;
        s.layout(measure);
        assert_eq!(s.world(s.get(ids[0])), before)
    }
    #[test]
    fn save_reload() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("demo.deck");
        let mut d = demo();
        d.save(&p).unwrap();
        d.slides[0].nodes[0].text = "Привет".into();
        d.save(&p).unwrap();
        assert_eq!(Deck::load(&p).unwrap(), d);
    }
    #[test]
    fn invalid_parent_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("bad.deck");
        let mut d = demo();
        d.slides[0].nodes[0].parent = Some(Id::new_v4());
        assert!(d.save(&p).is_err());
        assert!(!p.exists());
        std::fs::write(&p, serde_json::to_vec(&d).unwrap()).unwrap();
        assert!(Deck::load(&p).is_err())
    }
    #[test]
    fn save_refuses_invalid_layout_and_preserves_previous_file() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("row.deck");
        let mut d = demo();
        d.slides.truncate(1);
        d.slides[0].inset = [0.; 4];
        let mut f = Node::new(Kind::Frame, [0., 0., 1000., 200.], 0);
        f.flow = Flow::Row;
        let fid = f.id;
        let mut nodes = vec![f];
        for _ in 0..12 {
            let mut n = Node::new(Kind::Rectangle, [0., 0., 60., 60.], 0);
            n.parent = Some(fid);
            nodes.push(n);
        }
        let offending_id = nodes[11].id;
        d.slides[0].nodes = nodes;
        d.save(&p).unwrap();
        let saved = d.clone();

        d.slides[0].nodes[0].gap = 99999.;
        d.slides[0].layout(|_| [1., 1.]);
        let err = d.validate_detailed().unwrap_err();
        assert_eq!(err.slide, Some(0));
        assert_eq!(err.node, Some(offending_id));
        assert!(err.message.contains("geometry out of bounds"));
        assert!(d.save(&p).is_err());
        assert_eq!(Deck::load(&p).unwrap(), saved);
    }
    #[test]
    fn align_uses_visible_bounds_for_rotated_shapes() {
        for angle in [0., 45., 90.] {
            // Slide with non-zero inset
            let mut s = demo().slides.remove(0);
            s.inset = [32., 48., 96., 72.];
            let content = s.content();
            let mut r = Node::new(Kind::Rectangle, [100., 120., 300., 40.], 0);
            r.rotation = angle;
            let rid = r.id;
            s.nodes = vec![r];
            for dir in 0..6 {
                s.align(&[rid], dir);
                let vb = s.visible_bounds(s.get(rid));
                let axis = dir / 3;
                let slot = (dir % 3) as f32 / 2.;
                let expected = content[axis] + (content[axis + 2] - vb[axis + 2]) * slot;
                assert!(
                    (vb[axis] - expected).abs() < 1e-3,
                    "slide angle={angle} dir={dir} vb={vb:?} expected={expected}"
                );
            }
            // Inside free frame
            let f = Node::new(Kind::Frame, [50., 60., 500., 400.], 0);
            let fid = f.id;
            let mut child = Node::new(Kind::Rectangle, [70., 140., 300., 40.], 0);
            child.parent = Some(fid);
            child.rotation = angle;
            let cid = child.id;
            s.nodes = vec![f, child];
            let pw = s.world(s.get(fid));
            for dir in 0..6 {
                s.align(&[cid], dir);
                let vb = s.visible_bounds(s.get(cid));
                let axis = dir / 3;
                let slot = (dir % 3) as f32 / 2.;
                let expected = pw[axis] + (pw[axis + 2] - vb[axis + 2]) * slot;
                assert!(
                    (vb[axis] - expected).abs() < 1e-3,
                    "frame angle={angle} dir={dir} vb={vb:?} expected={expected}"
                );
            }
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaintStyle {
    #[serde(default)]
    pub placement: crate::framing::Placement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<crate::photos::Credit>,
    pub end: Option<u32>,
    pub angle: f32,
    pub image: Option<std::sync::Arc<String>>,
}
pub const PALETTES: [(&str, [u32; 5]); 12] = [
    ("Studio", [PAPER, INK, RED, 0xc3b9fa, 0xd7e886]),
    ("Nordic", [0xf1f6fb, 0x11223c, 0x407aff, 0x87ceeb, 0xb7e6da]),
    ("Plum", [0xfff0f7, 0x350f33, 0xea5684, 0xcba6ff, 0xffccb3]),
    (
        "Botanical",
        [0xf5f2d9, 0x162e27, 0x459971, 0xc6de83, 0xefa879],
    ),
    ("Cobalt", [0xf4f5ff, 0x100d42, 0x5049fe, 0x95c6fa, 0xffdd42]),
    (
        "Graphite",
        [0xf4f4f4, 0x171719, 0x858588, 0xbcbcc0, 0xdddddf],
    ),
    ("Dune", [0xfff3dd, 0x442d21, 0xc9653b, 0xdcb985, 0xa7c3bb]),
    (
        "Midnight",
        [0x141521, 0xf2f4ff, 0x7260ec, 0x466395, 0x226059],
    ),
    ("Ember", [0x23181a, 0xffecdf, 0xd64828, 0x813543, 0x915a22]),
    ("Marine", [0x062335, 0xd9fbff, 0x1078ac, 0x135e68, 0x39528c]),
    ("Orchid", [0x281a38, 0xfff1ff, 0xa84890, 0x5552ae, 0x824255]),
    ("Moss", [0x14271c, 0xeafddf, 0x4c8551, 0x38695c, 0x777435]),
];
impl Deck {
    pub fn resolved_styles(&self) -> DeckStyles {
        self.styles
            .clone()
            .unwrap_or_else(|| DeckStyles::for_preset(self.preset))
    }
    pub fn apply_token_to_node(n: &mut Node, token: &TextToken) {
        if n.role_overrides & 1 == 0 {
            n.family = token.family.clone();
            n.serif = false;
        }
        if n.role_overrides & 2 == 0 {
            n.font = token.size.clamp(6., 400.);
        }
        if n.role_overrides & 4 == 0 {
            n.bold = token.bold;
        }
        if n.role_overrides & 8 == 0 {
            n.color = token.color;
        }
    }
    pub fn assign_role(&mut self, slide_idx: usize, node_id: Id, role: Option<StyleRole>) {
        let token = role.map(|r| self.resolved_styles().get(r).clone());
        if let Some(slide) = self.slides.get_mut(slide_idx)
            && let Some(n) = slide.nodes.iter_mut().find(|n| n.id == node_id)
        {
            n.role = role;
            n.role_overrides = 0;
            if let Some(tok) = &token {
                Self::apply_token_to_node(n, tok);
            }
        }
    }
    pub fn update_role_style(&mut self, role: StyleRole, token: TextToken) {
        let styles = self
            .styles
            .get_or_insert_with(|| DeckStyles::for_preset(self.preset));
        *styles.get_mut(role) = token.clone();
        for slide in &mut self.slides {
            for n in &mut slide.nodes {
                if n.kind == Kind::Text && n.role == Some(role) {
                    Self::apply_token_to_node(n, &token);
                }
            }
        }
    }
    pub fn reset_node_overrides(&mut self, slide_idx: usize, node_id: Id) {
        let styles = self.resolved_styles();
        if let Some(slide) = self.slides.get_mut(slide_idx)
            && let Some(n) = slide.nodes.iter_mut().find(|n| n.id == node_id)
            && let Some(role) = n.role
        {
            n.role_overrides = 0;
            Self::apply_token_to_node(n, styles.get(role));
        }
    }
    pub fn move_slides(&mut self, indices: &[usize], insert_before: usize) -> (usize, Vec<usize>) {
        let len = self.slides.len();
        let mut selected: Vec<usize> = indices.iter().copied().filter(|&i| i < len).collect();
        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() {
            return (0, vec![]);
        }
        let target = insert_before.min(len);
        let removed_before = selected.iter().filter(|&&i| i < target).count();
        let slot = target - removed_before;
        let selected_set: std::collections::HashSet<usize> = selected.iter().copied().collect();
        let mut remaining = Vec::with_capacity(len - selected.len());
        let mut moved = Vec::with_capacity(selected.len());
        for (i, slide) in self.slides.drain(..).enumerate() {
            if selected_set.contains(&i) {
                moved.push(slide);
            } else {
                remaining.push(slide);
            }
        }
        let moved_len = moved.len();
        let mut next = Vec::with_capacity(len);
        next.extend(remaining.drain(..slot));
        next.extend(moved);
        next.extend(remaining);
        self.slides = next;
        (slot, (slot..slot + moved_len).collect())
    }
    pub fn smart_breaks_after_move(&self, indices: &[usize], insert_before: usize) -> Vec<usize> {
        let len = self.slides.len();
        let mut selected: Vec<usize> = indices.iter().copied().filter(|&i| i < len).collect();
        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() {
            return vec![];
        }
        let target = insert_before.min(len);
        let removed_before = selected.iter().filter(|&&i| i < target).count();
        let slot = target - removed_before;
        let selected_set: std::collections::HashSet<usize> = selected.iter().copied().collect();
        let mut remaining: Vec<usize> = (0..len).filter(|i| !selected_set.contains(i)).collect();
        let mut order = Vec::with_capacity(len);
        order.extend(remaining.drain(..slot));
        order.extend(selected);
        order.extend(remaining);

        let mut broken = vec![];
        for (new_pos, &orig_idx) in order.iter().enumerate() {
            let slide = &self.slides[orig_idx];
            if slide.transition != 3 {
                continue;
            }
            let was_linked = orig_idx > 0
                && self.slides[orig_idx - 1].linked(slide)
                && self.slides[orig_idx - 1].fill.image == slide.fill.image;
            if !was_linked {
                continue;
            }
            let still_linked = new_pos > 0
                && self.slides[order[new_pos - 1]].linked(slide)
                && self.slides[order[new_pos - 1]].fill.image == slide.fill.image;
            if !still_linked {
                broken.push(new_pos + 1);
            }
        }
        broken
    }
    pub fn recolor(&mut self, i: usize) {
        let from = PALETTES[self.preset.min(PALETTES.len() - 1)].1;
        let apply = |c: &mut u32| {
            if let Some(j) = from.iter().position(|v| v == c) {
                *c = PALETTES[i].1[j]
            }
        };
        for s in &mut self.slides {
            apply(&mut s.bg);
            if let Some(c) = &mut s.fill.end {
                apply(c)
            }
            for n in &mut s.nodes {
                apply(&mut n.color);
                for span in &mut n.spans {
                    if let Some(c) = &mut span.color {
                        apply(c)
                    }
                }
                if let Some(c) = &mut n.fill.end {
                    apply(c)
                }
            }
        }
        if let Some(styles) = &mut self.styles {
            apply(&mut styles.heading.color);
            apply(&mut styles.body.color);
            apply(&mut styles.accent.color);
        }
        self.preset = i;
    }
}
impl Slide {
    pub fn chain(&self, id: Id) -> Vec<Id> {
        let mut a = vec![id];
        while let Some(p) = self.get(*a.last().unwrap()).parent {
            a.push(p)
        }
        a.reverse();
        a
    }
    pub fn blocked(&self, id: Id, lock: bool) -> bool {
        self.chain(id).iter().any(|i| {
            let n = self.get(*i);
            n.hidden || lock && n.locked
        })
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<Id> {
        self.hits(x, y).next()
    }
    pub fn hits(&self, x: f32, y: f32) -> impl Iterator<Item = Id> + '_ {
        self.nodes
            .iter()
            .rev()
            .filter(move |n| {
                if self.blocked(n.id, true) {
                    return false;
                }
                let [a, b, w, h] = self.world(n);
                let [x, y] = crate::edges::around([x, y], [a + w / 2., b + h / 2.], -n.rotation);
                let u = (x - a) / w;
                let v = (y - b) / h;
                if let Some(mask) = &n.compound {
                    mask.spans(v)
                        .iter()
                        .any(|&(left, right)| left <= u && u <= right)
                } else if n.kind.vector() {
                    n.contains(x - a, y - b)
                } else if n.kind == Kind::Ellipse {
                    (u - 0.5).powi(2) + (v - 0.5).powi(2) <= 0.25
                } else {
                    (0.0..=1.).contains(&u) && (0.0..=1.).contains(&v)
                }
            })
            .map(|n| n.id)
    }
}
impl Node {
    pub fn set_value(&mut self, i: usize, v: f32) {
        match i {
            0 | 1 => self.rect[i] = v,
            2 | 3 => {
                self.rect[i] = v.max(1.);
                self.modes[i - 2] = Mode::Fixed
            }
            4 => self.gap = v.max(0.),
            5 => {
                self.pad = v.max(0.);
                self.padding = None
            }
            6 => self.radius = v.max(0.),
            7 => self.font = v.clamp(6., 400.),
            8..=11 => self.padding.get_or_insert([self.pad; 4])[i - 8] = v.max(0.),
            _ => {}
        }
    }
}

impl Slide {
    pub fn pick(&self, hit: Id, sel: &[Id], direct: bool, deeper: bool) -> Id {
        if direct {
            return hit;
        }
        let path = self.chain(hit);
        if let Some(i) = path.iter().rposition(|id| sel.contains(id)) {
            path[(i + usize::from(deeper)).min(path.len() - 1)]
        } else {
            path[0]
        }
    }
    pub fn reorder(&mut self, id: Id, parent: Id, axis: usize, target: f32) {
        let siblings: Vec<_> = self
            .nodes
            .iter()
            .filter(|n| n.parent == Some(parent) && n.id != id && !n.hidden)
            .map(|n| (n.id, self.world(n)))
            .collect();
        if siblings.is_empty() {
            return;
        }
        let before = siblings
            .iter()
            .find(|(_, r)| target < r[axis] + r[axis + 2] * 0.5)
            .map(|a| a.0);
        let family = self.descendants(&[id]);
        let mut moving = vec![];
        self.nodes.retain(|n| {
            if family.contains(&n.id) {
                moving.push(n.clone());
                false
            } else {
                true
            }
        });
        let at = if let Some(b) = before {
            self.nodes.iter().position(|n| n.id == b).unwrap()
        } else {
            let last = self.descendants(&[siblings.last().unwrap().0]);
            self.nodes
                .iter()
                .rposition(|n| last.contains(&n.id))
                .unwrap()
                + 1
        };
        self.nodes.splice(at..at, moving);
    }
}
impl Node {
    pub fn resize(&mut self, r: [f32; 4], i: i8, j: i8, dx: f32, dy: f32) {
        for (axis, dir, d) in [(0, i, dx), (1, j, dy)] {
            if dir == 0 {
                continue;
            }
            let size = (r[axis + 2] + d * dir as f32).max(2.);
            if dir < 0 {
                self.rect[axis] = r[axis] + r[axis + 2] - size
            }
            self.set_value(axis + 2, size)
        }
    }
}
#[cfg(test)]
mod studio_tests {
    use super::*;
    #[test]
    fn slide_two_selection() {
        let mut d = demo();
        let s = &mut d.slides[1];
        s.layout(|_| [80., 24.]);
        let hit = s.hit(120., 247.).unwrap();
        let p = s.pick(hit, &[], false, false);
        assert_eq!(s.get(p).kind, Kind::Frame);
        let child = s.pick(hit, &[p], false, true);
        assert_eq!(s.get(child).kind, Kind::Rectangle);
        assert_eq!(s.get(s.pick(hit, &[], true, false)).kind, Kind::Text);
        s.nodes[2].locked = true;
        assert!(s.hit(120., 247.).is_none());
        s.nodes[2].hidden = true;
        let old = s.nodes[3].rect;
        s.layout(|_| [80., 24.]);
        assert_eq!(old, s.nodes[3].rect);
    }
    #[test]
    fn fill_and_drag() {
        let mut d = demo();
        let s = &mut d.slides[1];
        s.layout(|_| [80., 24.]);
        let p = s.nodes[2].id;
        let first = s.nodes[3].id;
        s.reorder(first, p, 0, 1200.);
        s.layout(|_| [80., 24.]);
        assert_eq!(s.get(first).rect[0], 776.);
        s.nodes[2].set_value(8, 30.);
        s.layout(|_| [80., 24.]);
        assert_eq!(s.nodes[3].rect[0], 30.);
        s.nodes[2].modes = [Mode::Fill; 2];
        s.layout(|_| [80., 24.]);
        assert_eq!(s.nodes[2].rect, [0., 0., 1280., 720.]);
    }
    #[test]
    fn all_handles() {
        for i in -1..=1 {
            for j in -1..=1 {
                if i == 0 && j == 0 {
                    continue;
                }
                let r = [10., 10., 100., 100.];
                let mut n = Node::new(Kind::Rectangle, r, RED);
                n.resize(r, i, j, 3., 5.);
                assert_eq!(
                    n.rect,
                    [
                        if i < 0 { 13. } else { 10. },
                        if j < 0 { 15. } else { 10. },
                        100. + i as f32 * 3.,
                        100. + j as f32 * 5.
                    ]
                )
            }
        }
    }
    #[test]
    fn themes_and_persistence() {
        let mut d = demo();
        d.slides[0].nodes[0].color = 0x789abc;
        d.slides[1].fill.end = Some(RED);
        d.slides[2].transition = 2;
        d.recolor(8);
        assert_eq!(d.slides[0].nodes[0].color, 0x789abc);
        assert_eq!(d.slides[2].bg, PALETTES[8].1[2]);
        assert_eq!(d.slides[1].fill.end, Some(d.slides[2].bg));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("studio.deck");
        d.save(&path).unwrap();
        assert_eq!(Deck::load(&path).unwrap(), d);
    }
}

fn stroke_default() -> f32 {
    4.
}
fn opaque() -> f32 {
    1.
}
pub(crate) fn default_time() -> f32 {
    0.36
}
impl Kind {
    pub fn linear(self) -> bool {
        matches!(self, Kind::Line | Kind::Arrow)
    }
    pub fn vector(self) -> bool {
        self.linear()
            || matches!(
                self,
                Kind::Star | Kind::Hexagon | Kind::Triangle | Kind::Diamond
            )
    }
}
impl Node {
    pub(crate) fn contour_bounds(&self, x: f32, y: f32, rotation: f32) -> [f32; 4] {
        let [_, _, w, h] = self.rect;
        let points = self.outline();
        if points.is_empty() {
            return [x, y, w, h];
        }
        let (sin, cos) = rotation.to_radians().sin_cos();
        let (cx, cy) = (w * 0.5, h * 0.5);
        let (mut left, mut top) = (f32::INFINITY, f32::INFINITY);
        let (mut right, mut bottom) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for [px, py] in points {
            let (dx, dy) = (px - cx, py - cy);
            let sx = x + cx + dx * cos - dy * sin;
            let sy = y + cy + dx * sin + dy * cos;
            left = left.min(sx);
            top = top.min(sy);
            right = right.max(sx);
            bottom = bottom.max(sy);
        }
        [left, top, right - left, bottom - top]
    }
    // The same outline drives rendering and pointer selection.
    pub fn outline(&self) -> Vec<[f32; 2]> {
        let [_, _, w, h] = self.rect;
        if self.kind.linear() {
            let len = w.hypot(h).max(0.1);
            let r = self.stroke * 0.5;
            let head = (r * 6. + 8.).min(len * 0.45);
            let points = if self.kind == Kind::Arrow {
                vec![
                    (0., -r),
                    (len - head, -r),
                    (len - head, -head * 0.53),
                    (len, 0.),
                    (len - head, head * 0.53),
                    (len - head, r),
                    (0., r),
                ]
            } else {
                vec![(0., -r), (len, -r), (len, r), (0., r)]
            };
            return points
                .into_iter()
                .map(|(a, b)| {
                    let x = (w * a - h * b) / len;
                    let y = (h * a + w * b) / len;
                    [
                        if self.flip[0] { w - x } else { x },
                        if self.flip[1] { h - y } else { y },
                    ]
                })
                .collect();
        }
        let count = match self.kind {
            Kind::Triangle => 3,
            Kind::Diamond => 4,
            Kind::Star => 10,
            Kind::Hexagon => 6,
            _ => return vec![],
        };
        let mut points: Vec<_> = (0..count)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / count as f32;
                let radius = if self.kind == Kind::Star && i % 2 == 1 {
                    0.46
                } else {
                    1.
                };
                [a.sin() * radius, -a.cos() * radius]
            })
            .collect();
        for (i, size) in [w, h].into_iter().enumerate() {
            let min = points.iter().map(|v| v[i]).fold(f32::INFINITY, f32::min);
            let max = points
                .iter()
                .map(|v| v[i])
                .fold(f32::NEG_INFINITY, f32::max);
            for p in &mut points {
                p[i] = (p[i] - min) * size / (max - min)
            }
        }
        points
    }
    fn contains(&self, x: f32, y: f32) -> bool {
        if self.kind.linear() {
            let [_, _, w, h] = self.rect;
            let u = if self.flip[0] { w - x } else { x };
            let v = if self.flip[1] { h - y } else { y };
            let t = ((u * w + v * h) / (w * w + h * h)).clamp(0., 1.);
            if (u - t * w).hypot(v - t * h) < self.stroke * 0.5 + 5. {
                return true;
            }
        }
        let points = self.outline();
        let mut inside = false;
        for (i, &[a, b]) in points.iter().enumerate() {
            let [c, d] = points[(i + 1) % points.len()];
            if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
                inside = !inside
            }
        }
        inside
    }
}
impl Slide {
    pub fn content(&self) -> [f32; 4] {
        let [l, t, r, b] = self.inset;
        [l, t, 1280. - l - r, 720. - t - b]
    }
    pub fn set_padding(&mut self, side: usize, value: f32) {
        let mut next = self.inset;
        if side == 4 {
            next = [value.clamp(0., 320.); 4]
        } else {
            let limit = if side % 2 == 0 { 1152. } else { 640. };
            next[side] = value.clamp(0., (limit - next[(side + 2) % 4]).max(0.));
        }
        self.apply_inset(next);
    }
    // Fit the existing composition uniformly around the content center. Fill axes
    // are resolved by Taffy against the new live area on the next layout pass.
    pub fn apply_inset(&mut self, next: [f32; 4]) {
        if self.inset == next {
            return;
        }
        let before = self.content();
        self.inset = next;
        let after = self.content();
        let scale = |r: [f32; 4]| (r[2] / 1280.).min(r[3] / 720.);
        let k = scale(after) / scale(before);
        for n in &mut self.nodes {
            for i in 0..2 {
                n.rect[i] *= k;
                if n.parent.is_none() {
                    n.rect[i] += (after[2 + i] - before[2 + i] * k) * 0.5
                }
                n.rect[i + 2] *= k;
            }
            n.radius *= k;
            n.gap *= k;
            n.pad *= k;
            if let Some(p) = &mut n.padding {
                for v in p {
                    *v *= k
                }
            }
            if n.kind == Kind::Text || n.kind.block() {
                n.font = (n.font * k).clamp(1., 512.)
            }
            if n.kind.linear() {
                n.stroke = (n.stroke * k).clamp(0.25, 128.)
            }
        }
    }
    pub fn align(&mut self, ids: &[Id], direction: usize) {
        let axis = direction / 3;
        let slot = (direction % 3) as f32 / 2.;
        let content = self.content();
        for &id in ids {
            let node = self.get(id);
            let (origin, length) = if let Some(p) = node.parent {
                let parent = self.get(p);
                if parent.flow != Flow::Free || ids.contains(&p) {
                    continue;
                }
                let pw = self.world(parent);
                (pw[axis], pw[axis + 2])
            } else {
                (content[axis], content[axis + 2])
            };
            let vb = self.visible_bounds(node);
            let target = origin + (length - vb[axis + 2]) * slot;
            let delta = target - vb[axis];
            if let Some(node) = self.nodes.iter_mut().find(|n| n.id == id) {
                node.rect[axis] += delta;
            }
        }
    }
    pub fn distribute(&mut self, ids: &[Id], axis: usize) {
        if axis > 1 {
            return;
        }
        let mut eligible: Vec<(Id, [f32; 4])> = ids
            .iter()
            .copied()
            .filter(|&id| {
                self.nodes.iter().any(|n| n.id == id)
                    && self
                        .get(id)
                        .parent
                        .is_none_or(|p| self.get(p).flow == Flow::Free && !ids.contains(&p))
            })
            .map(|id| (id, self.visible_bounds(self.get(id))))
            .collect();
        if eligible.len() < 3 {
            return;
        }
        eligible.sort_by(|a, b| a.1[axis].total_cmp(&b.1[axis]));
        let first_start = eligible.first().unwrap().1[axis];
        let last = eligible.last().unwrap().1;
        let last_end = last[axis] + last[axis + 2];
        let total_size: f32 = eligible.iter().map(|(_, r)| r[axis + 2]).sum();
        let gap = (last_end - first_start - total_size) / (eligible.len() - 1) as f32;
        let mut cursor = first_start + eligible[0].1[axis + 2] + gap;
        let count = eligible.len();
        for (id, vb) in eligible.into_iter().take(count - 1).skip(1) {
            let delta = cursor - vb[axis];
            if let Some(node) = self.nodes.iter_mut().find(|n| n.id == id) {
                node.rect[axis] += delta;
            }
            cursor += vb[axis + 2] + gap;
        }
    }
    pub fn linked(&self, other: &Slide) -> bool {
        let ids: std::collections::HashSet<_> = self
            .nodes
            .iter()
            .map(|n| n.origin.unwrap_or(n.id))
            .collect();
        other
            .nodes
            .iter()
            .any(|n| ids.contains(&n.origin.unwrap_or(n.id)))
    }
    // Flatten only the preview frame so that changes of parent do not apply movement twice.
    #[cfg(test)]
    pub fn tween(&self, to: &Slide, t: f32) -> Slide {
        self.tween_at(to, t, t)
    }
    pub fn tween_at(&self, to: &Slide, t: f32, clock: f32) -> Slide {
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let color = |a: u32, b: u32| {
            [0, 8, 16].into_iter().fold(0u32, |c, i| {
                c | ((lerp(((a >> i) & 255u32) as f32, ((b >> i) & 255u32) as f32).round() as u32)
                    << i)
            })
        };
        let blend = |a: u32, af: &PaintStyle, b: u32, bf: &PaintStyle| {
            let mut f = bf.clone();
            f.angle = lerp(af.angle, bf.angle);
            f.placement = af.placement.blend(bf.placement, t);
            if af.end.is_some() || bf.end.is_some() {
                f.end = Some(color(af.end.unwrap_or(a), bf.end.unwrap_or(b)))
            }
            f
        };
        let mut frame = Slide {
            hidden: false,
            inset: [0.; 4],
            duration: to.duration,
            bg: color(self.bg, to.bg),
            nodes: vec![],
            transition: 0,
            fill: blend(self.bg, &self.fill, to.bg, &to.fill),
        };
        let flat = |s: &Slide| {
            s.nodes
                .iter()
                .filter(|n| !s.blocked(n.id, false))
                .map(|n| {
                    let mut o = n.clone();
                    o.rect = s.world(n);
                    o.opacity = s.alpha(n);
                    o.parent = None;
                    o
                })
                .collect::<Vec<Node>>()
        };
        let old = flat(self);
        let next = flat(to);
        let mut matched: std::collections::HashMap<_, _> =
            old.iter().map(|n| (n.origin.unwrap_or(n.id), n)).collect();
        for mut n in next {
            if let Some(a) = matched.remove(&n.origin.unwrap_or(n.id)) {
                n.opacity = lerp(a.opacity, n.opacity);
                n.rotation = a.rotation + crate::edges::angle(n.rotation - a.rotation) * t;
                // Roll the outgoing and incoming word groups through their line masks.
                if n.kind == Kind::Text && a.text != n.text && n.motion != 3 {
                    if n.motion == 2 {
                        frame.nodes.push(if t < 0.5 { a.clone() } else { n });
                        continue;
                    }
                    if clock < 0.895 {
                        let mut prior = a.clone();
                        prior.travel = -clock / 0.895;
                        frame.nodes.push(prior);
                    }
                    if clock > 0.105 {
                        n.travel = (1. - clock) / 0.895;
                        frame.nodes.push(n);
                    }
                    continue;
                }
                if n.kind == Kind::Text && a.text != n.text {
                    if t < 0.5 {
                        let mut prior = a.clone();
                        prior.opacity *= (1. - t * 2.).clamp(0., 1.);
                        frame.nodes.push(prior);
                    } else {
                        n.opacity *= (t * 2. - 1.).clamp(0., 1.);
                        frame.nodes.push(n);
                    }
                    continue;
                }
                if n.kind == Kind::Chart
                    && a.kind == n.kind
                    && (a.variant == n.variant || (a.variant <= 1 && n.variant <= 1))
                    && (a.text != n.text || a.variant != n.variant)
                    && let Some((data, mut frame_data)) =
                        crate::blocks::interpolate_series(&a.text, &n.text, t)
                {
                    n.rect = std::array::from_fn(|i| lerp(a.rect[i], n.rect[i]));
                    n.color = color(a.color, n.color);
                    n.font = lerp(a.font, n.font);
                    n.radius = lerp(a.radius, n.radius);
                    frame_data.line = lerp(a.variant as f32, n.variant as f32);
                    n.chart_frame = Some(frame_data);
                    n.text = data;
                    frame.nodes.push(n);
                    continue;
                }
                if n.kind.block()
                    && (a.variant != n.variant || a.text != n.text || a.highlight != n.highlight)
                {
                    n.rect = std::array::from_fn(|i| lerp(a.rect[i], n.rect[i]));
                    let mut prior = a.clone();
                    prior.rect = n.rect;
                    prior.travel = -t;
                    n.travel = 1. - t;
                    frame.nodes.extend([prior, n]);
                    continue;
                }
                n.rect = std::array::from_fn(|i| lerp(a.rect[i], n.rect[i]));
                n.font = lerp(a.font, n.font);
                n.radius = lerp(a.radius, n.radius);
                n.stroke = lerp(a.stroke, n.stroke);
                if a.kind != n.kind
                    || a.compound != n.compound
                    || a.text != n.text
                    || a.fill.image != n.fill.image
                    || a.flip != n.flip
                    || a.family != n.family
                    || a.justify != n.justify
                    || a.spans != n.spans
                    || a.decoration != n.decoration
                    || a.serif != n.serif
                    || a.bold != n.bold
                    || n.kind == Kind::Frame && (a.color == 0) != (n.color == 0)
                {
                    let mut prior = a.clone();
                    prior.rect = n.rect;
                    prior.font = n.font;
                    prior.opacity = n.opacity * (1. - t);
                    frame.nodes.push(prior);
                    n.opacity *= t;
                } else {
                    n.fill = blend(a.color, &a.fill, n.color, &n.fill);
                    n.color = color(a.color, n.color)
                }
            } else {
                if n.kind.block() || (n.kind == Kind::Text && n.motion < 2) {
                    n.travel = if n.kind == Kind::Text {
                        1. - clock
                    } else {
                        1. - t
                    }
                } else {
                    n.opacity *= t
                }
            }
            frame.nodes.push(n)
        }
        for mut n in old.iter().cloned() {
            if matched.contains_key(&n.origin.unwrap_or(n.id)) {
                if !n.kind.block() {
                    n.opacity *= 1. - t;
                }
                if n.kind.block() || (n.kind == Kind::Text && n.motion < 2) {
                    n.travel = if n.kind == Kind::Text { -clock } else { -t }
                }
                frame.nodes.push(n)
            }
        }
        frame
    }
}

#[cfg(test)]
mod feature_tests {
    use super::*;
    #[test]
    fn nine_anchors_respect_each_padding_edge() {
        let mut d = demo();
        let s = &mut d.slides[0];
        let mut f = Node::new(Kind::Frame, [0., 0., 300., 200.], 0);
        f.padding = Some([10., 20., 30., 40.]);
        f.columns = 1;
        let mut child = Node::new(Kind::Icon, [0., 0., 60., 40.], 0);
        child.parent = Some(f.id);
        s.nodes = vec![f, child];
        for flow in [Flow::Row, Flow::Column, Flow::Grid] {
            s.nodes[0].flow = flow;
            for anchor in 0..9 {
                s.nodes[0].anchor = anchor;
                s.layout(|_| [0.; 2]);
                assert_eq!(
                    s.nodes[1].rect,
                    [
                        10. + (anchor % 3) as f32 * 100.,
                        20. + (anchor / 3) as f32 * 50.,
                        60.,
                        40.
                    ],
                    "{flow:?}, {anchor}"
                );
            }
        }
        s.nodes[0].columns = 2;
        s.nodes[0].gap = 20.;
        s.nodes[1].modes = [Mode::Fill; 2];
        for _ in 0..2 {
            let mut n = s.nodes[1].clone();
            n.id = Id::new_v4();
            s.nodes.push(n);
        }
        s.layout(|_| [0.; 2]);
        assert_eq!(s.nodes[1].rect, [10., 20., 120., 60.]);
        assert_eq!(s.nodes[2].rect, [150., 20., 120., 60.]);
        assert_eq!(s.nodes[3].rect, [10., 100., 120., 60.]);
    }
    #[test]
    fn opacity_survives_reload_and_smart_transition() {
        let mut d = demo();
        d.slides[1].nodes[2].opacity = 0.5;
        d.slides[1].nodes[3].opacity = 0.5;
        let saved: Deck = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        let a = &saved.slides[1];
        assert_eq!(a.alpha(&a.nodes[3]), 0.25);
        let mut b = a.clone();
        b.nodes[2].opacity = 1.;
        assert_eq!(a.tween(&b, 0.5).nodes[3].opacity, 0.375);
    }
    #[test]
    fn padding_keeps_demo_centered_and_fill_respects_all_edges() {
        let mut d = demo();
        let s = &mut d.slides[1];
        s.layout(|_| [60., 30.]);
        let original = s.world(&s.nodes[2]);
        s.set_padding(4, 48.);
        s.layout(|_| [60., 30.]);
        let [x, _, w, _] = s.world(&s.nodes[2]);
        assert!((2. * x + w - 1280.).abs() < 0.01);
        assert!(s.world(&s.nodes[1])[1] + 30. <= 672.);
        s.set_padding(4, 0.);
        s.layout(|_| [60., 30.]);
        for (i, v) in original.iter().enumerate() {
            assert!((s.world(&s.nodes[2])[i] - v).abs() < 0.01)
        }
        s.apply_inset([32., 48., 96., 72.]);
        s.nodes[2].modes = [Mode::Fill; 2];
        s.layout(|_| [60., 30.]);
        assert_eq!(s.world(&s.nodes[2]), [32., 48., 1152., 600.]);
        s.set_padding(1, 4000.);
        assert!(s.content()[3] >= 80.);
    }
    #[test]
    fn smart_interpolates_in_world_space() {
        let mut d = demo();
        let a = &mut d.slides[1];
        a.layout(|_| [60., 30.]);
        let mut b = a.clone();
        for n in &mut b.nodes {
            n.origin = Some(n.id)
        }
        crate::remap(&mut b.nodes);
        b.nodes[2].rect[0] += 100.;
        b.nodes[3].color = 0x101010;
        assert!(a.linked(&b));
        assert!(!a.linked(&demo().slides[0]));
        let m = a.tween(&b, 0.5);
        assert_eq!(m.nodes.len(), a.nodes.len());
        assert_eq!(m.nodes[3].rect[0], 116.);
        assert_eq!(m.nodes[4].rect[0], 146.);
        assert_eq!(a.tween(&b, 1.).nodes[4].rect[0], 196.);
        assert!(m.nodes[3].parent.is_none());
        assert_ne!(m.nodes[3].color, b.nodes[3].color);
        assert_eq!(a.tween(&b, 1.).nodes[3].color, b.nodes[3].color);
        b.nodes.pop();
        let f = a.tween(&b, 0.25);
        assert_eq!(f.nodes.last().unwrap().opacity, 0.75);
    }
    #[test]
    fn shape_hit_testing_and_reverse_arrow() {
        for kind in [
            Kind::Triangle,
            Kind::Diamond,
            Kind::Star,
            Kind::Hexagon,
            Kind::Line,
            Kind::Arrow,
        ] {
            let mut n = Node::new(kind, [0., 0., 100., 100.], RED);
            assert!(n.contains(50., 50.));
            assert!(!n.contains(99., 2.));
            if kind.linear() {
                n.flip[0] = true;
                assert!(n.contains(90., 10.));
                assert!(!n.contains(10., 10.))
            }
        }
    }
    #[test]
    fn flow_rolls_words_without_fading() {
        let a = demo().slides.remove(0);
        let mut b = a.clone();
        b.nodes[0].text = "New title".into();
        let mid = a.tween(&b, 0.5);
        assert!(mid.nodes[0].travel < 0. && mid.nodes[1].travel > 0.);
        assert_eq!(mid.nodes[1].opacity, 1.);
        assert_eq!(a.tween(&b, 1.).nodes[0].travel, 0.);
    }
    #[test]
    fn changed_text_does_not_overlap() {
        let a = demo().slides.remove(0);
        let mut b = a.clone();
        b.nodes[0].motion = 3;
        b.nodes[0].text = "Changed".into();
        b.nodes[0].rect[0] += 400.;
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            let frame = a.tween(&b, t);
            assert_eq!(frame.nodes.len(), a.nodes.len());
            assert_eq!(
                frame.nodes[0].rect[0],
                if t < 0.5 {
                    a.nodes[0].rect[0]
                } else {
                    b.nodes[0].rect[0]
                }
            );
            assert_eq!(frame.nodes[0].opacity, (t * 2. - 1.).abs());
        }
    }
    #[test]
    fn legacy_and_new_decks() {
        let mut d = demo();
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("slides.deck");
        let mut old = serde_json::to_value(&d).unwrap();
        for s in old["slides"].as_array_mut().unwrap() {
            s.as_object_mut().unwrap().remove("inset");
            s.as_object_mut().unwrap().remove("duration");
            for n in s["nodes"].as_array_mut().unwrap() {
                for k in ["origin", "flip", "stroke"] {
                    n.as_object_mut().unwrap().remove(k);
                }
            }
        }
        std::fs::write(&p, serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(Deck::load(&p).unwrap(), d);
        let slide = &mut d.slides[0];
        slide.set_padding(4, 48.);
        slide.duration = 0.8;
        slide.transition = 3;
        let mut arrow = Node::new(Kind::Arrow, [1., 2., 180., 30.], RED);
        arrow.flip = [true, false];
        arrow.origin = Some(Id::new_v4());
        slide.nodes.push(arrow);
        d.save(&p).unwrap();
        assert_eq!(Deck::load(&p).unwrap(), d)
    }
}

impl Slide {
    // Hash only layout inputs, never the embedded media. Record the resulting
    // rectangles because Taffy writes the computed sizes back into the document.
    fn layout_key(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        self.inset.map(f32::to_bits).hash(&mut h);
        for n in &self.nodes {
            (
                n.id,
                n.parent,
                n.kind,
                n.rect.map(f32::to_bits),
                n.hidden,
                n.flow,
                n.anchor,
                n.columns,
                n.modes,
            )
                .hash(&mut h);
            (
                n.gap.to_bits(),
                n.pad.to_bits(),
                n.padding.map(|p| p.map(f32::to_bits)),
            )
                .hash(&mut h);
            if n.kind == Kind::Text {
                (
                    &n.text,
                    &n.family,
                    n.font.to_bits(),
                    n.line_pct,
                    n.bold,
                    n.serif,
                    n.decoration,
                    n.justify,
                    &n.spans,
                )
                    .hash(&mut h);
            }
        }
        h.finish()
    }
    pub fn layout_if_changed(
        &mut self,
        key: &mut Option<u64>,
        measure: impl Fn(&Node) -> [f32; 2],
    ) {
        if *key == Some(self.layout_key()) {
            return;
        }
        self.layout(&measure);
        if self
            .nodes
            .iter()
            .any(|n| n.kind == Kind::Text && n.modes[0] == Mode::Fill)
        {
            self.layout(measure)
        }
        *key = Some(self.layout_key())
    }
}
#[test]
fn layout_cache_tracks_text_and_geometry() {
    let mut slide = demo().slides.remove(0);
    let mut key = None;
    slide.layout_if_changed(&mut key, |_| [120., 80.]);
    slide.nodes[0].rotation = 35.;
    slide.layout_if_changed(&mut key, |_| panic!("unneeded text measurement"));
    slide.nodes[0].text.push('!');
    slide.layout_if_changed(&mut key, |_| [180., 90.]);
    assert_eq!(slide.nodes[0].rect[2], 180.);
    slide.nodes[0].font += 2.;
    slide.layout_if_changed(&mut key, |_| [210., 90.]);
    assert_eq!(slide.nodes[0].rect[2], 210.);
}
#[cfg(test)]
mod stage2_tests {
    use super::{Deck, Kind, Node, demo};
    #[test]
    fn move_slides_preserves_order_and_detects_smart_breaks() {
        let mut d = demo();
        // Add 3 more slides to have 6 slides total.
        for label in ["S3", "S4", "S5"] {
            let mut s = d.slides[0].clone();
            crate::remap(&mut s.nodes);
            s.nodes[0].text = label.into();
            d.slides.push(s);
        }
        // Make slide 5 (index 4) a Smart-linked duplicate of slide 4 (index 3).
        let mut linked = d.slides[3].clone();
        for n in &mut linked.nodes {
            n.origin = Some(n.origin.unwrap_or(n.id));
        }
        crate::remap(&mut linked.nodes);
        linked.transition = 3;
        d.slides[4] = linked;

        // Verify Smart break detection when moving index 4 before index 1.
        let breaks = d.smart_breaks_after_move(&[4], 1);
        assert_eq!(breaks, vec![2]);

        // Move 3 non-contiguous slides [0, 3, 5] before index 2 -> relative order preserved.
        let markers: Vec<String> = d.slides.iter().map(|s| s.nodes[0].text.clone()).collect();
        let (slot, sel) = d.move_slides(&[0, 3, 5], 2);
        assert_eq!(slot, 1);
        assert_eq!(sel, vec![1, 2, 3]);
        let after: Vec<String> = d.slides.iter().map(|s| s.nodes[0].text.clone()).collect();
        assert_eq!(
            after,
            vec![
                markers[1].clone(),
                markers[0].clone(),
                markers[3].clone(),
                markers[5].clone(),
                markers[2].clone(),
                markers[4].clone(),
            ]
        );

        // Legacy JSON without "hidden" deserializes with hidden == false.
        let mut v = serde_json::to_value(&d).unwrap();
        for s in v["slides"].as_array_mut().unwrap() {
            s.as_object_mut().unwrap().remove("hidden");
        }
        let reloaded: Deck = serde_json::from_value(v).unwrap();
        assert!(reloaded.slides.iter().all(|s| !s.hidden));
    }
    #[test]
    fn distribute_spaces_rotated_and_normal_layers_evenly() {
        let mut s = demo().slides.remove(0);
        s.inset = [0.; 4];
        let a = Node::new(Kind::Rectangle, [10., 100., 50., 40.], 0);
        let mut b = Node::new(Kind::Rectangle, [200., 100., 100., 40.], 0);
        b.rotation = 90.; // visible w=40, h=100
        let c = Node::new(Kind::Rectangle, [400., 100., 60., 40.], 0);
        let ids = [a.id, b.id, c.id];
        s.nodes = vec![a, b, c];
        s.distribute(&ids, 0);
        let va = s.visible_bounds(s.get(ids[0]));
        let vb = s.visible_bounds(s.get(ids[1]));
        let vc = s.visible_bounds(s.get(ids[2]));
        let gap1 = vb[0] - (va[0] + va[2]);
        let gap2 = vc[0] - (vb[0] + vb[2]);
        assert!((gap1 - gap2).abs() < 1e-3, "gap1={gap1} gap2={gap2}");

        // Also vertical distribution with rotated middle element
        s.nodes[0].rect = [100., 20., 40., 30.];
        s.nodes[1].rect = [100., 120., 100., 40.]; // visible h=100
        s.nodes[2].rect = [100., 500., 40., 50.];
        s.distribute(&ids, 1);
        let va = s.visible_bounds(s.get(ids[0]));
        let vb = s.visible_bounds(s.get(ids[1]));
        let vc = s.visible_bounds(s.get(ids[2]));
        let vgap1 = vb[1] - (va[1] + va[3]);
        let vgap2 = vc[1] - (vb[1] + vb[3]);
        assert!((vgap1 - vgap2).abs() < 1e-3, "vgap1={vgap1} vgap2={vgap2}");
    }
    #[test]
    fn linked_styles_propagate_across_slides_and_respect_overrides() {
        use super::{StyleRole, TextToken};
        let mut d = demo();
        let h0 = d.slides[0].nodes[0].id;
        let h1 = d.slides[1].nodes[0].id;
        let logo = d.slides[2].nodes[0].id;
        let orig_logo_family = d.slides[2].nodes[0].family.clone();
        let orig_logo_size = d.slides[2].nodes[0].font;

        d.assign_role(0, h0, Some(StyleRole::Heading));
        d.assign_role(1, h1, Some(StyleRole::Heading));
        d.slides[1].nodes[0].color = 0x123456;
        d.slides[1].nodes[0].role_overrides |= 8;

        let next = TextToken {
            family: "Avenir Next".into(),
            size: 64.,
            bold: true,
            color: 0xabcdef,
        };
        d.update_role_style(StyleRole::Heading, next);

        assert_eq!(d.slides[0].get(h0).family, "Avenir Next");
        assert_eq!(d.slides[0].get(h0).font, 64.);
        assert_eq!(d.slides[0].get(h0).color, 0xabcdef);
        assert!(d.slides[0].get(h0).bold);

        assert_eq!(d.slides[1].get(h1).family, "Avenir Next");
        assert_eq!(d.slides[1].get(h1).font, 64.);
        assert_eq!(d.slides[1].get(h1).color, 0x123456);

        assert_eq!(d.slides[2].get(logo).family, orig_logo_family);
        assert_eq!(d.slides[2].get(logo).font, orig_logo_size);

        d.reset_node_overrides(1, h1);
        assert_eq!(d.slides[1].get(h1).color, 0xabcdef);
        assert_eq!(d.slides[1].get(h1).role_overrides, 0);
    }
}
