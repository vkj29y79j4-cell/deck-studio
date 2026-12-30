// The home screen and command palette always open a fresh editable tour.
// Add a working example here when introducing a new presentation feature.
use crate::{boolean::Op, framing::Sizing, library, model::*, photos};
const LILAC: u32 = 0xc3b9fa;
const LIME: u32 = 0xd7e886;
fn label(x: f32, y: f32, size: f32, color: u32, text: &str) -> Node {
    let mut n = Node::new(Kind::Text, [x, y, 100., 60.], color);
    n.text = text.into();
    n.font = size;
    n.serif = size >= 64.;
    n.motion = 1;
    n
}
fn page(title: &str, caption: &str, bg: u32) -> Slide {
    let c = if bg == INK { PAPER } else { INK };
    Slide {
        hidden: false,
        bg,
        inset: [32.; 4],
        transition: 1,
        duration: 0.58,
        fill: Default::default(),
        nodes: vec![
            label(32., 20., 78., c, title),
            label(34., 581., 23., c, caption),
        ],
    }
}
fn next(s: &mut Slide) -> Slide {
    for n in &mut s.nodes {
        n.origin = Some(n.origin.unwrap_or(n.id))
    }
    let mut copy = s.clone();
    crate::remap(&mut copy.nodes);
    copy.transition = 3;
    copy.duration = 1.;
    copy
}
fn pulse() -> PaintStyle {
    use base64::Engine;
    use image::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};
    let mut data = vec![];
    let mut encoder = GifEncoder::new(&mut data);
    for i in 0..24 {
        let phase = std::f32::consts::TAU * i as f32 / 24.;
        let im = RgbaImage::from_fn(144, 144, |x, y| {
            let r = (x as f32 - 72.).hypot(y as f32 - 72.);
            let c = if (r / 14. + phase.sin()).rem_euclid(2.) < 1. {
                INK
            } else {
                LIME
            };
            Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
        });
        encoder
            .encode_frame(Frame::from_parts(
                im,
                0,
                0,
                Delay::from_numer_denom_ms(75, 1),
            ))
            .unwrap();
    }
    drop(encoder);
    PaintStyle {
        image: Some(std::sync::Arc::new(
            base64::engine::general_purpose::STANDARD.encode(data),
        )),
        ..Default::default()
    }
}
pub fn build() -> Deck {
    use Kind::*;
    let mut deck = demo();
    let mut end = deck.slides.pop().unwrap();
    end.nodes[2].text =
        "⌘F    /    Find in deck        ·        Export    /    Selection    →    Check slides"
            .into();
    deck.slides[0].nodes[3].rect[0] = 965.;
    deck.slides[0].nodes[3].text = format!("{}  /  {}", env!("CARGO_PKG_VERSION"), crate::RELEASE);
    deck.slides[1].transition = 2;
    let cards = &mut deck.slides[1];
    cards.inset = [66., 0., 66., 0.];
    for n in cards.nodes.iter_mut().filter(|n| n.parent.is_none()) {
        n.rect[0] -= 66.;
    }
    cards.nodes[1].text = "⇧⌘G    /    Twelve columns, three cards, one grid.".into();
    // Named ancestors make the selection path easy to try on the second slide.
    for (n, title) in deck.slides[1]
        .nodes
        .iter_mut()
        .filter(|n| matches!(n.kind, Kind::Frame | Kind::Rectangle))
        .zip(["Cards", "Shape", "Scale", "Color"])
    {
        n.label = title.into();
    }
    let slides = &mut deck.slides;
    let mut grid = page(
        "A change of rhythm",
        "Auto layout    /    Grid, columns, padding and alignment",
        PAPER,
    );
    let mut f = Node::new(Frame, [32., 141., 1152., 398.], INK);
    f.flow = Flow::Grid;
    f.columns = 4;
    f.padding = Some([24., 20., 24., 20.]);
    f.anchor = 4;
    f.radius = 24.;
    let parent = f.id;
    grid.nodes.push(f);
    for (i, name) in [
        "sun", "moon", "cloud", "wind", "mountain", "waves", "trees", "flower",
    ]
    .iter()
    .enumerate()
    {
        let mut cell = Node::new(
            Frame,
            [0., 0., 250., 168.],
            [LIME, LILAC, PAPER, RED][i % 4],
        );
        cell.flow = Flow::Column;
        cell.parent = Some(parent);
        cell.anchor = 4;
        cell.pad = 8.;
        cell.gap = 6.;
        cell.radius = 12.;
        cell.modes = [Mode::Fill; 2];
        let mut icon = Node::new(Icon, [0., 0., 70., 70.], INK);
        icon.parent = Some(cell.id);
        library::assign(
            &mut icon,
            library::LIB
                .names
                .iter()
                .position(|k| k.ends_with(&format!("/{name}")))
                .unwrap_or(i),
        );
        let mut caption = label(0., 0., 20., INK, name);
        caption.parent = Some(cell.id);
        grid.nodes.extend([cell, icon, caption]);
    }
    grid.transition = 4;
    grid.duration = 0.72;
    slides.push(grid);
    let mut shapes = page(
        "One shape, four cuts",
        "Union                              Subtract                           Intersect                         Exclude",
        PAPER,
    );
    for (i, op) in [Op::Union, Op::Subtract, Op::Intersect, Op::Exclude]
        .into_iter()
        .enumerate()
    {
        let x = 42. + i as f32 * 292.;
        let a = Node::new(Ellipse, [x, 200., 196., 240.], [RED, INK, RED, INK][i]);
        let b = Node::new(Star, [x + 60., 230., 188., 240.], INK);
        let ids = [a.id, b.id];
        shapes.nodes.extend([a, b]);
        shapes.combine(&ids, op).unwrap();
        shapes
            .nodes
            .push(label(x, 515., 24., INK, &format!("{op:?}")));
    }
    shapes.nodes[1].text =
        "Boolean operations    /    Four ways to combine an ellipse and a star".into();
    shapes.transition = 7;
    shapes.duration = 1.;
    slides.push(shapes);
    let mut turn = page(
        "A quarter turn",
        "Drag beyond a corner    /    Hold Shift for 15° steps or proportional resizing",
        INK,
    );
    for (i, k) in [Triangle, Rectangle, Hexagon, Diamond, Arrow]
        .into_iter()
        .enumerate()
    {
        let mut n = Node::new(
            k,
            [52. + 230. * i as f32, 225., 175., 190.],
            [LIME, RED, LILAC, PAPER, LIME][i],
        );
        n.stroke = 16.;
        n.rotation = -15.;
        n.opacity = 0.85;
        if i == 1 {
            n.fill.end = Some(LILAC);
            n.fill.angle = 45.
        }
        turn.nodes.push(n);
    }
    let mut spun = next(&mut turn);
    for n in &mut spun.nodes[2..] {
        n.rotation += 90.;
        n.opacity = 1.;
    }
    spun.nodes[1].text = "Smart transition    /    Same objects, new angles".into();
    slides.extend([turn, spun]);
    let photos = photos::Browser::new(false);
    let mut gallery = page(
        "Through the viewfinder",
        "Photo masks    /    Double-click a shape to move the image inside it",
        PAPER,
    );
    for (i, k) in [Star, Ellipse, Hexagon].into_iter().enumerate() {
        let mut n = Node::new(k, [32. + 390. * i as f32, 160., 370., 370.], INK);
        n.fill = photos.items[[1, 0, 2][i]].paint();
        gallery.nodes.push(n);
    }
    gallery.transition = 5;
    gallery.duration = 0.83;
    slides.push(gallery);
    let mut modes = page(
        "Four ways to frame",
        "Fill, fit, crop and tile    /    One embedded photograph",
        INK,
    );
    modes.transition = 6;
    modes.duration = 0.76;
    let photo = photos.items[1].paint();
    for (i, mode) in [Sizing::Fill, Sizing::Fit, Sizing::Crop, Sizing::Tile]
        .into_iter()
        .enumerate()
    {
        let x = 32. + 292. * i as f32;
        let mut n = Node::new(Rectangle, [x, 142., 276., 350.], INK);
        n.fill = photo.clone();
        n.fill.placement.mode = mode;
        n.fill.placement.scale = [1., 1., 1.8, 0.52][i];
        modes
            .nodes
            .extend([n, label(x, 509., 23., PAPER, &format!("{mode:?}"))]);
    }
    slides.push(modes);
    let mut data = page(
        "Attendance by month",
        "Annual comparison    /    Visitors by month",
        PAPER,
    );
    for (i, k) in [Table, Chart].into_iter().enumerate() {
        let mut n = Node::new(k, [32. + i as f32 * 520., 157., [476., 632.][i], 370.], RED);
        n.init_block();
        n.text = "Month\t2024\t2025\nApril\t240\t330\nMay\t360\t400\nJune\t475\t410\nJuly\t410\t520\nAugust\t560\t610".into();
        data.nodes.push(n)
    }
    let mut graph = next(&mut data);
    graph.nodes[3].variant = 1;
    graph.nodes[1].text = "Smart transition    /    Columns become a line".into();
    slides.extend([data, graph]);
    let mut code = page(
        "A loop in Rust",
        "Agentic Core    /    Connect via Settings → Agentic Core, then ask for a slide review",
        LILAC,
    );
    let mut n = Node::new(Code, [32., 166., 694., 352.], INK);
    n.init_block();
    n.font = 24.;
    n.highlight = 3;
    n.text="fn main() {\n    for frame in 0..24 {\n        let phase = frame as f32 / 24.0;\n        let t = phase * std::f32::consts::TAU;\n        println!(\"{}\", t.sin());\n    }\n}".into();
    let mut gif = Node::new(Ellipse, [792., 154., 376., 376.], INK);
    gif.fill = pulse();
    code.nodes.extend([n, gif]);
    let mut step = next(&mut code);
    step.nodes[2].highlight = 5;
    slides.extend([code, step, end]);
    // Let the font picker restyle the tour without losing local contrast and sizing.
    for slide in slides {
        for node in &mut slide.nodes {
            if node.kind == Text && node.parent.is_none() {
                node.role = Some(if node.serif {
                    StyleRole::Heading
                } else if node.bold {
                    StyleRole::Accent
                } else {
                    StyleRole::Body
                });
                node.role_overrides = 2 | 4 | 8;
            }
        }
    }
    deck
}
#[test]
fn tour_survives_save() {
    let d = build();
    d.validate().unwrap();
    for role in StyleRole::ALL {
        assert!(
            d.slides
                .iter()
                .flat_map(|s| &s.nodes)
                .any(|n| n.role == Some(role))
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("Demo.deck");
    d.save(&path).unwrap();
    assert_eq!(Deck::load(&path).unwrap(), d);
    if let Ok(path) = std::env::var("DECK_DEMO_OUTPUT") {
        d.save(std::path::Path::new(&path)).unwrap()
    }
}
