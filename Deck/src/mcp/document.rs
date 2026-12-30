use crate::blocks;
use crate::model::*;
use anyhow::{Result, bail, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(
    tag = "tool",
    content = "args",
    deny_unknown_fields,
    rename_all = "snake_case"
)]
pub(super) enum Call {
    DeckInspect {},
    DeckSlide {
        slide: usize,
    },
    DeckPreview {
        slide: usize,
    },
    DeckCheck {},
    DeckCompose {
        revision: Id,
        slides: Vec<Page>,
        theme: Option<String>,
    },
    DeckUpdate {
        revision: Id,
        changes: Vec<Edit>,
    },
    DeckExport {
        revision: Id,
        format: Format,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Format {
    Deck,
    Pdf,
    PptxVisual,
    PptxEditable,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Page {
    title: Option<String>,
    body: Option<String>,
    background: Option<String>,
    transition: Option<String>,
    #[serde(default)]
    elements: Vec<Element>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Element {
    kind: String,
    rect: [f32; 4],
    text: Option<String>,
    color: Option<String>,
    font: Option<f32>,
    bold: Option<bool>,
    radius: Option<f32>,
    flow: Option<String>,
    gap: Option<f32>,
    padding: Option<f32>,
    parent: Option<usize>,
    rows: Option<Vec<Vec<String>>>,
    chart: Option<String>,
    unit: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    slide: usize,
    id: Id,
    text: Option<String>,
    color: Option<String>,
    font: Option<f32>,
    bold: Option<bool>,
    rect: Option<[f32; 4]>,
    rows: Option<Vec<Vec<String>>>,
    unit: Option<String>,
    gap: Option<f32>,
    padding: Option<f32>,
}

fn paint(value: Option<&str>, default: u32) -> Result<u32> {
    let Some(hex) = value else { return Ok(default) };
    ensure!(
        hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|c| c.is_ascii_hexdigit()),
        "Expected #RRGGBB"
    );
    Ok(u32::from_str_radix(&hex[1..], 16)?)
}
fn geometry(r: [f32; 4]) -> Result<[f32; 4]> {
    ensure!(
        r.iter().all(|x| x.abs() <= 8192.) && r[2] >= 1. && r[3] >= 1.,
        "Expected [x,y,width,height], positive dimensions, maximum 8192"
    );
    Ok(r)
}
fn content(s: String) -> Result<String> {
    ensure!(
        s.len() <= 16384
            && !s
                .chars()
                .any(|v| v.is_control() && !matches!(v, '\n' | '\t')),
        "Invalid text or over 16 KiB"
    );
    Ok(s)
}
fn style(n: &mut Node, font: Option<f32>, bold: Option<bool>) -> Result<()> {
    if let Some(v) = font {
        ensure!((8.0..=160.).contains(&v), "Font must be 8–160");
        n.font = v;
    }
    if let Some(v) = bold {
        n.bold = v;
    }
    Ok(())
}
fn set_rows(n: &mut Node, rows: Vec<Vec<String>>) -> Result<()> {
    let kind = n.kind;
    ensure!(
        matches!(kind, Kind::Chart | Kind::Table),
        "Rows require a table or chart"
    );
    ensure!(
        (1..=64).contains(&rows.len()) && (1..=16).contains(&rows[0].len()),
        "Use 1–64 rows and 1–16 columns"
    );
    ensure!(
        rows.iter().all(|r| r.len() == rows[0].len()
            && r.iter()
                .all(|v| v.len() <= 2048 && !v.chars().any(char::is_control))),
        "Use a rectangular grid of single-line cells"
    );
    let mut draft = blocks::Draft::new(n);
    draft.rows = rows;
    n.text = draft.result(kind).map_err(anyhow::Error::msg)?;
    Ok(())
}
impl Element {
    fn build(self, prior: &[Node], colors: [u32; 5]) -> Result<Node> {
        let kind = match self.kind.as_str() {
            "text" => Kind::Text,
            "rectangle" => Kind::Rectangle,
            "ellipse" => Kind::Ellipse,
            "star" => Kind::Star,
            "frame" => Kind::Frame,
            "code" => Kind::Code,
            "chart" => Kind::Chart,
            "table" => Kind::Table,
            _ => bail!("Unsupported kind"),
        };
        let mut n = Node::new(
            kind,
            geometry(self.rect)?,
            if kind == Kind::Text {
                colors[1]
            } else if kind == Kind::Frame {
                0
            } else {
                colors[2]
            },
        );
        if kind.block() {
            n.init_block()
        }
        n.color = paint(self.color.as_deref(), n.color)?;
        style(&mut n, self.font, self.bold)?;
        if let Some(index) = self.parent {
            let parent = prior
                .get(index)
                .filter(|v| v.kind == Kind::Frame)
                .ok_or_else(|| anyhow::anyhow!("Parent must be an earlier frame index"))?;
            n.parent = Some(parent.id);
        }
        if let Some(v) = self.radius {
            ensure!((0.0..=360.).contains(&v), "Invalid radius");
            n.radius = v;
        }
        ensure!(
            kind == Kind::Frame
                || self.flow.is_none() && self.padding.is_none() && self.gap.is_none(),
            "Only frames support auto layout"
        );
        ensure!(
            kind == Kind::Chart || self.unit.is_none() && self.chart.is_none(),
            "Unit and chart type require a chart"
        );
        ensure!(
            matches!(kind, Kind::Chart | Kind::Table) || self.rows.is_none(),
            "Rows require a table or chart"
        );
        ensure!(
            matches!(kind, Kind::Text | Kind::Code) || self.text.is_none(),
            "Text requires a text or code layer"
        );
        match kind {
            Kind::Frame => {
                n.flow = match self.flow.as_deref().unwrap_or("free") {
                    "free" => Flow::Free,
                    "row" => Flow::Row,
                    "column" => Flow::Column,
                    "grid" => Flow::Grid,
                    _ => bail!("Invalid frame flow"),
                };
                n.pad = self.padding.unwrap_or(0.);
                n.gap = self.gap.unwrap_or(16.);
                ensure!(
                    [n.pad, n.gap].iter().all(|v| (0.0..=256.).contains(v)),
                    "Invalid gap or padding"
                );
            }
            Kind::Text | Kind::Code => {
                n.text = content(self.text.ok_or_else(|| anyhow::anyhow!("Missing text"))?)?;
                n.modes = [Mode::Fixed; 2];
            }
            Kind::Chart | Kind::Table => {
                let rows = self.rows.ok_or_else(|| anyhow::anyhow!("Missing rows"))?;
                set_rows(&mut n, rows)?;
                if kind == Kind::Chart {
                    n.variant = match self.chart.as_deref().unwrap_or("columns") {
                        "columns" => 0,
                        "line" => 1,
                        "bars" => 2,
                        _ => bail!("Unknown chart type"),
                    };
                    n.unit = self.unit.unwrap_or_default();
                    ensure!(blocks::UNITS.contains(&n.unit.as_str()), "Invalid unit");
                }
            }
            _ => {}
        }
        Ok(n)
    }
}
impl Page {
    fn build(self, colors: [u32; 5]) -> Result<Slide> {
        ensure!(self.elements.len() <= 100, "Limit 100 elements per slide");
        let mut slide = Slide {
            bg: paint(self.background.as_deref(), colors[0])?,
            hidden: false,
            inset: [0.; 4],
            duration: 0.56,
            fill: Default::default(),
            nodes: vec![],
            transition: [
                "none", "fade", "push", "smart", "rise", "zoom", "wipe", "build",
            ]
            .iter()
            .position(|v| *v == self.transition.as_deref().unwrap_or("fade"))
            .ok_or_else(|| anyhow::anyhow!("Invalid transition"))? as u8,
        };
        let has_title = self.title.is_some();
        let cover = self.elements.is_empty();
        for (value, size, y) in [
            (
                self.title,
                if cover { 76. } else { 58. },
                if cover { 138. } else { 48. },
            ),
            (
                self.body,
                32.,
                if !has_title {
                    80.
                } else if cover {
                    368.
                } else {
                    148.
                },
            ),
        ] {
            if let Some(text) = value {
                let mut n = Node::new(Kind::Text, [72., y, 1136., 100.], colors[1]);
                n.text = content(text)?;
                n.font = size;
                n.serif = size >= 64.;
                n.modes = [Mode::Fixed, Mode::Hug];
                n.motion = 1;
                slide.nodes.push(n);
            }
        }
        if cover && has_title {
            slide.nodes.insert(
                0,
                Node::new(Kind::Rectangle, [72., 90., 82., 8.], colors[2]),
            )
        }
        let base = slide.nodes.len();
        for el in self.elements {
            let node = el.build(&slide.nodes[base..], colors)?;
            slide.nodes.push(node)
        }
        ensure!(!slide.nodes.is_empty(), "Add a title, body or elements");
        Ok(slide)
    }
}
pub(super) fn compose(d: &mut Deck, slides: Vec<Page>, theme: Option<String>) -> Result<usize> {
    ensure!(
        (1..=20).contains(&slides.len()),
        "Use 1–20 slides per batch"
    );
    if let Some(name) = theme {
        d.recolor(
            PALETTES
                .iter()
                .position(|p| p.0 == name)
                .ok_or_else(|| anyhow::anyhow!("Unknown theme"))?,
        )
    }
    let pages = slides
        .into_iter()
        .map(|v| v.build(PALETTES[d.preset].1))
        .collect::<Result<Vec<_>>>()?;
    if d.slides.len() == 1
        && d.slides[0].nodes.is_empty()
        && d.slides[0].inset == [0.; 4]
        && d.slides[0].bg == PALETTES[d.preset].1[0]
        && !d.slides[0].hidden
        && d.slides[0].fill.image.is_none()
        && d.slides[0].fill.end.is_none()
    {
        d.slides.clear();
    }
    let first = d.slides.len();
    d.slides.extend(pages);
    Ok(first)
}
pub(super) fn edit(d: &mut Deck, changes: Vec<Edit>) -> Result<usize> {
    ensure!((1..=100).contains(&changes.len()), "Use 1–100 changes");
    let first = changes[0].slide;
    for change in changes {
        let s = d
            .slides
            .get_mut(change.slide.wrapping_sub(1))
            .ok_or_else(|| anyhow::anyhow!("Invalid slide number"))?;
        let i = s
            .nodes
            .iter()
            .position(|n| n.id == change.id)
            .ok_or_else(|| anyhow::anyhow!("Layer not found"))?;
        ensure!(
            !s.hidden && !s.blocked(change.id, true),
            "Layer is locked or hidden"
        );
        let n = &mut s.nodes[i];
        if let Some(rows) = change.rows {
            set_rows(n, rows)?;
        }
        if let Some(unit) = change.unit {
            ensure!(
                n.kind == Kind::Chart && blocks::UNITS.contains(&unit.as_str()),
                "Expected chart with supported unit"
            );
            n.unit = unit;
        }
        if change.gap.is_some() || change.padding.is_some() {
            ensure!(n.kind == Kind::Frame, "Spacing requires a frame");
            if let Some(v) = change.gap {
                ensure!((0.0..=256.).contains(&v), "Invalid gap");
                n.gap = v;
            }
            if let Some(v) = change.padding {
                ensure!((0.0..=256.).contains(&v), "Invalid padding");
                n.pad = v;
                n.padding = None;
            }
        }
        if let Some(text) = change.text {
            ensure!(
                matches!(n.kind, Kind::Text | Kind::Code),
                "Expect text or code layer"
            );
            n.text = content(text)?;
            n.spans.clear();
            n.highlight = 0;
        }
        if let Some(rect) = change.rect {
            let mut rect = geometry(rect)?;
            if n.parent.is_none() {
                rect[0] -= s.inset[0];
                rect[1] -= s.inset[1];
            }
            n.rect = rect;
            n.modes = [Mode::Fixed; 2];
        }
        if n.role.is_some() {
            if change.font.is_some() {
                n.role_overrides |= 2;
            }
            if change.color.is_some() {
                n.role_overrides |= 8;
            }
            if change.bold.is_some() {
                n.role_overrides |= 4;
            }
        }
        n.color = paint(change.color.as_deref(), n.color)?;
        style(n, change.font, change.bold)?;
    }
    Ok(first - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn native_frames_and_chart_updates() {
        let mut d = demo();
        d.slides.truncate(1);
        d.slides[0].nodes.clear();
        let pages = from_value(json!([{"title":"Новый проект","elements":[
 {"kind":"frame","rect":[72,185,1000,360],"flow":"row","gap":24},
 {"kind":"chart","rect":[0,0,450,340],"parent":0,"rows":[["Q","2024","2025"],["Q1","1,5","2,5"]]},
 {"kind":"text","rect":[0,0,450,340],"parent":0,"text":"Результаты"}]}]))
        .unwrap();
        assert_eq!(compose(&mut d, pages, Some("Nordic".into())).unwrap(), 0);
        assert_eq!(d.slides[0].nodes[2].parent, Some(d.slides[0].nodes[1].id));
        let id = d.slides[0].nodes[2].id;
        edit(
            &mut d,
            from_value(
                json!([{"id":id,"slide":1,"unit":"%","rows":[["Quarter","Target"],["Q2","42"]]}]),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(d.slides[0].nodes[2].text, "Quarter\tTarget\nQ2\t42");
        d.slides[0].nodes[1].locked = true;
        assert!(
            edit(
                &mut d,
                from_value(json!([{"id":id,"slide":1,"color":"#aa0000"}])).unwrap()
            )
            .is_err()
        );
        d.validate().unwrap();
    }
    #[test]
    fn invalid_arguments_are_rejected() {
        let id = Id::new_v4();
        assert!(from_value::<Call>(json!({"tool":"deck_export","args":{"revision":id,"format":"pdf","path":"/tmp/override"}})).is_err());
        assert!(
            from_value::<Call>(json!({"tool":"deck_inspect","args":{"file":"other.deck"}}))
                .is_err()
        );
        for slide in [
            json!({"elements":[{"kind":"text","rect":[0,0,12,12],"text":"x","parent":0}]}),
            json!({"elements":[{"kind":"chart","rect":[0,0,100,100],"rows":[["x","A"],["Q1","bad"]]}]}),
            json!({"elements":[{"kind":"table","rect":[0,0,100,100],"rows":[["x","a"],["Q1"]]}]}),
        ] {
            assert!(
                from_value::<Page>(slide)
                    .unwrap()
                    .build(PALETTES[0].1)
                    .is_err()
            );
        }
    }
}
