//! PowerPoint writer. Only static slides are exported, with a blank layout
//! so theme placeholders never appear behind the author's content.
#[cfg(target_os = "macos")]
use crate::export::mac_pdf::{Part, raster};
use crate::model::{Deck, Kind, Node, Slide};
use std::{fs, path::Path};

const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const GROUP: &str =
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
const FULL: [f32; 4] = [0., 0., 1280., 720.];

fn escape(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            matches!(c, '\n' | '\r' | '\t') || c >= ' ' && c != '\u{ffff}' && c != '\u{fffe}'
        })
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn emu(v: f32) -> i64 {
    (v as f64 * 9525.).round() as i64
}
fn pos([x, y, w, h]: [f32; 4]) -> String {
    format!(
        r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
        emu(x),
        emu(y),
        emu(w).max(1),
        emu(h).max(1)
    )
}
fn fill(color: u32, alpha: f32) -> String {
    format!(
        r#"<a:solidFill><a:srgbClr val="{:06X}"><a:alpha val="{}"/></a:srgbClr></a:solidFill>"#,
        color & 0xffffff,
        (alpha.clamp(0., 1.) * 100000.).round() as u32
    )
}
fn run(text: &str, font: &str, size: f32, flags: u8, color: u32, alpha: f32) -> String {
    let size = (size * 75.).round().clamp(100., 400000.) as u32;
    let bold = flags & 1;
    let italic = (flags >> 1) & 1;
    let strike = if flags & 8 != 0 {
        "sngStrike"
    } else {
        "noStrike"
    };
    let underline = if flags & 4 != 0 { "sng" } else { "none" };
    format!(
        r#"<a:r><a:rPr sz="{size}" b="{bold}" i="{italic}" u="{underline}" strike="{strike}">{}<a:latin typeface="{}"/></a:rPr><a:t>{}</a:t></a:r>"#,
        fill(color, alpha),
        escape(font),
        escape(text)
    )
}
fn text_body(n: &Node, alpha: f32) -> String {
    let align = match n.justify {
        1 => "ctr",
        2 => "r",
        _ => "l",
    };
    let wrap = if n.modes[0] == crate::model::Mode::Hug {
        "none"
    } else {
        "square"
    };
    let mut out = format!(
        r#"<p:txBody><a:bodyPr wrap="{wrap}" lIns="0" rIns="0" tIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/>"#,
    );
    let mut start = 0;
    let mut spans = n.spans.iter().peekable();
    for line in n.text.split('\n') {
        let end = start + line.len();
        out += &format!(
            r#"<a:p><a:pPr algn="{align}"><a:lnSpc><a:spcPts val="{}"/></a:lnSpc><a:buNone/></a:pPr>"#,
            (n.leading() * 75.).round() as u32
        );
        while start < end {
            while spans.peek().is_some_and(|s| s.end <= start) {
                spans.next();
            }
            let (to, flags, color) = match spans.peek() {
                Some(s) if s.start <= start => {
                    (s.end.min(end), s.flags, s.color.unwrap_or(n.color))
                }
                other => (
                    other.map_or(end, |s| s.start.min(end)),
                    n.base_flags(),
                    n.color,
                ),
            };
            out += &run(
                &n.text[start..to],
                n.family_name(),
                n.font,
                flags,
                color,
                alpha,
            );
            start = to;
        }
        out += "</a:p>";
        start = end + 1;
    }
    out + "</p:txBody>"
}
fn table(n: &Node, id: usize, b: [f32; 4], alpha: f32) -> String {
    let layout = crate::blocks::table_layout(n);
    let grid = &layout.cells;
    let cols = grid[0].len();
    let cw = b[2] / cols as f32;
    let rh = b[3] / grid.len() as f32;
    let mut out = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="{}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{}</p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>{}</a:tblGrid>"#,
        escape(&n.name()),
        pos(b),
        format!(r#"<a:gridCol w="{}"/>"#, emu(cw).max(1)).repeat(cols)
    );
    for (i, row) in grid.iter().enumerate() {
        out += &format!(r#"<a:tr h="{}">"#, emu(rh).max(1));
        let bg = if i == 0 {
            n.color
        } else if i % 2 == 1 || n.variant != 0 {
            0xffffff
        } else {
            0xf0f1f4
        };
        let fg = if (bg >> 16 & 255) * 30 + (bg >> 8 & 255) * 59 + (bg & 255) * 11 < 14535 {
            0xffffff
        } else {
            0x222328
        };
        for cell in row {
            let r = cell
                .iter()
                .map(|line| {
                    run(
                        line,
                        "Helvetica Neue",
                        n.font.min(rh * 0.56).min(cw * 0.18),
                        (i == 0) as u8,
                        fg,
                        alpha,
                    )
                })
                .collect::<Vec<_>>()
                .join("<a:br/>");
            out += &format!(
                r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p>{r}</a:p></a:txBody><a:tcPr marT="0" marB="0" marL="76200" marR="76200" anchor="ctr">{}</a:tcPr></a:tc>"#,
                fill(bg, alpha)
            );
        }
        out += "</a:tr>";
    }
    out + "</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"
}
fn vector(n: &Node, id: usize, b: [f32; 4], alpha: f32) -> Option<String> {
    if n.compound.is_some() || n.fill.image.is_some() || n.fill.end.is_some() {
        return None;
    }
    let geometry = match n.kind {
        Kind::Table => return Some(table(n, id, b, alpha)),
        Kind::Text => "rect",
        Kind::Rectangle | Kind::Frame if n.radius > 0. => "roundRect",
        Kind::Rectangle | Kind::Frame => "rect",
        Kind::Ellipse => "ellipse",
        Kind::Diamond => "diamond",
        Kind::Triangle => "triangle",
        Kind::Hexagon => "hexagon",
        Kind::Star => "star5",
        _ => return None,
    };
    let txt = n.kind == Kind::Text;
    let content = if txt {
        text_body(n, alpha)
    } else {
        String::new()
    };
    let paint = if txt || n.kind == Kind::Frame && n.color == 0 {
        "<a:noFill/>".into()
    } else {
        fill(n.color, alpha)
    };
    let adjust = if geometry == "roundRect" {
        format!(
            r#"<a:gd name="adj" fmla="val {}"/>"#,
            (100000. * n.radius / b[2].min(b[3])).clamp(0., 50000.) as u32
        )
    } else {
        String::new()
    };
    let angle = (n.rotation.rem_euclid(360.) * 60000.).round() as i32;
    Some(format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{}"/><p:cNvSpPr txBox="{}"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm rot="{angle}">{}</a:xfrm><a:prstGeom prst="{geometry}"><a:avLst>{adjust}</a:avLst></a:prstGeom>{paint}<a:ln><a:noFill/></a:ln></p:spPr>{content}</p:sp>"#,
        escape(&n.name()),
        txt as u8,
        pos(b)
    ))
}
fn rel(id: usize, kind: &str, target: &str) -> String {
    format!(
        r#"<Relationship Id="rId{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#
    )
}
fn rels(body: &str) -> String {
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}
fn image(
    root: &Path,
    page: usize,
    id: usize,
    name: &str,
    b: [f32; 4],
    png: Vec<u8>,
    links: &mut String,
) -> std::io::Result<String> {
    let file = format!("s{page}p{id}.png");
    fs::write(root.join("ppt/media").join(&file), png)?;
    *links += &rel(id, "image", &format!("../media/{file}"));
    Ok(format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="{}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId{id}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
        escape(name),
        pos(b)
    ))
}
fn skeleton(root: &Path, count: usize) -> std::io::Result<()> {
    for dir in [
        "_rels",
        "ppt/_rels",
        "ppt/slides/_rels",
        "ppt/media",
        "ppt/slideLayouts/_rels",
        "ppt/slideMasters/_rels",
        "ppt/theme",
    ] {
        fs::create_dir_all(root.join(dir))?;
    }
    let write = |name: &str, body: String| fs::write(root.join(name), body);
    write(
        "_rels/.rels",
        rels(&rel(1, "officeDocument", "ppt/presentation.xml")),
    )?;
    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#,
    );
    for (file, kind) in [
        ("presentation", "presentation.main"),
        ("slideMasters/slideMaster1", "slideMaster"),
        ("slideLayouts/slideLayout1", "slideLayout"),
    ] {
        types += &format!(
            r#"<Override PartName="/ppt/{file}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.{kind}+xml"/>"#
        );
    }
    let mut links = rel(1, "slideMaster", "slideMasters/slideMaster1.xml");
    let mut ids = String::new();
    for page in 1..=count {
        types += &format!(
            r#"<Override PartName="/ppt/slides/slide{page}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#
        );
        links += &rel(page + 1, "slide", &format!("slides/slide{page}.xml"));
        ids += &format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 255 + page, page + 1);
    }
    write("[Content_Types].xml", types + "</Types>")?;
    write("ppt/_rels/presentation.xml.rels", rels(&links))?;
    write(
        "ppt/presentation.xml",
        format!(
            r#"<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#
        ),
    )?;
    write(
        "ppt/slideMasters/slideMaster1.xml",
        format!(
            r#"<p:sldMaster {NS}><p:cSld><p:spTree>{GROUP}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#
        ),
    )?;
    write(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        rels(
            &(rel(1, "slideLayout", "../slideLayouts/slideLayout1.xml")
                + &rel(2, "theme", "../theme/theme1.xml")),
        ),
    )?;
    write(
        "ppt/slideLayouts/slideLayout1.xml",
        format!(
            r#"<p:sldLayout {NS} type="blank" preserve="1"><p:cSld name="Blank"><p:spTree>{GROUP}</p:spTree></p:cSld></p:sldLayout>"#
        ),
    )?;
    write(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        rels(&rel(1, "slideMaster", "../slideMasters/slideMaster1.xml")),
    )?;
    let mut colors = String::new();
    for (name, col) in [
        ("dk1", "16161A"),
        ("lt1", "FFFFFF"),
        ("dk2", "282830"),
        ("lt2", "F0F1F4"),
        ("accent1", "7467F7"),
        ("accent2", "ED8768"),
        ("accent3", "32AC85"),
        ("accent4", "E1AD4C"),
        ("accent5", "4784F3"),
        ("accent6", "C467AD"),
        ("hlink", "3467CC"),
        ("folHlink", "7950AF"),
    ] {
        colors += &format!(r#"<a:{name}><a:srgbClr val="{col}"/></a:{name}>"#);
    }
    let font = r#"<a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/>"#;
    let base = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let fills = base.repeat(3);
    let lines = format!(r#"<a:ln w="9525">{base}</a:ln>"#).repeat(3);
    let effects = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    write(
        "ppt/theme/theme1.xml",
        format!(
            r#"<a:theme {NS} name="Deck Studio"><a:themeElements><a:clrScheme name="Studio">{colors}</a:clrScheme><a:fontScheme name="Studio"><a:majorFont>{font}</a:majorFont><a:minorFont>{font}</a:minorFont></a:fontScheme><a:fmtScheme name="Studio"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
        ),
    )
}

#[cfg(target_os = "macos")]
fn page(root: &Path, num: usize, s: &Slide, preset: usize, editable: bool) -> anyhow::Result<()> {
    let mut links = rel(1, "slideLayout", "../slideLayouts/slideLayout1.xml");
    let mut objects = String::new();
    let mut bg = String::new();
    if !editable || s.fill.image.is_some() || s.fill.end.is_some() {
        let part = if editable {
            Part::Background
        } else {
            Part::Slide
        };
        let png = raster(s, preset, part, FULL).map_err(anyhow::Error::msg)?;
        objects += &image(
            root,
            num,
            2,
            if editable { "Background" } else { "Slide" },
            FULL,
            png,
            &mut links,
        )?;
    } else {
        bg = format!("<p:bg><p:bgPr>{}</p:bgPr></p:bg>", fill(s.bg, 1.));
    }
    if editable {
        for (i, n) in s.nodes.iter().enumerate() {
            if s.blocked(n.id, false) || s.alpha(n) <= 0.001 {
                continue;
            }
            let [x, y, w, h] = s.visible_bounds(n);
            let l = x.floor().max(0.);
            let t = y.floor().max(0.);
            let width = (x + w).ceil().min(1280.) - l;
            let height = (y + h).ceil().min(720.) - t;
            if width <= 0. || height <= 0. {
                continue;
            }
            let id = i + 3;
            if let Some(shape) = vector(n, id, s.world(n), s.alpha(n)) {
                objects += &shape;
            } else {
                let b = [l, t, width, height];
                let png = raster(s, preset, Part::Object(i), b).map_err(anyhow::Error::msg)?;
                objects += &image(root, num, id, &n.name(), b, png, &mut links)?;
            }
        }
    }
    fs::write(
        root.join(format!("ppt/slides/slide{num}.xml")),
        format!(
            r#"<p:sld {NS}><p:cSld>{bg}<p:spTree>{GROUP}{objects}</p:spTree></p:cSld></p:sld>"#
        ),
    )?;
    fs::write(
        root.join(format!("ppt/slides/_rels/slide{num}.xml.rels")),
        rels(&links),
    )?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn package(deck: &Deck, path: &Path, editable: bool) -> anyhow::Result<usize> {
    let dir = tempfile::tempdir()?;
    let slides: Vec<_> = deck.slides.iter().filter(|s| !s.hidden).collect();
    skeleton(dir.path(), slides.len())?;
    for (i, s) in slides.iter().enumerate() {
        page(dir.path(), i + 1, s, deck.preset, editable)?;
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = tempfile::NamedTempFile::new_in(parent)?;
    // macOS ships Info-ZIP. No document content or destination name enters argv.
    let result = std::process::Command::new("/usr/bin/zip")
        .env_remove("ZIPOPT")
        .env_remove("ZIP")
        .current_dir(dir.path())
        .args(["-q", "-X", "-r", "-", "."])
        .stdout(tmp.as_file().try_clone()?)
        .status()?;
    anyhow::ensure!(result.success(), "Could not package presentation");
    tmp.as_file().sync_all()?;
    anyhow::ensure!(
        tmp.as_file().metadata()?.len() > 128,
        "Empty PowerPoint file"
    );
    let verified = std::process::Command::new("/usr/bin/unzip")
        .env_remove("UNZIP")
        .env_remove("UNZIPOPT")
        .args(["-tqq"])
        .arg(tmp.path())
        .output()?;
    anyhow::ensure!(
        verified.status.success(),
        "Could not verify PowerPoint archive"
    );
    tmp.persist(path)?;
    Ok(slides.len())
}
pub fn export(deck: &Deck, path: &Path, editable: bool) -> Result<usize, String> {
    crate::export::check(deck, path, "pptx")?;
    #[cfg(target_os = "macos")]
    return package(deck, path, editable).map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    Err("PowerPoint export requires macOS".into())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn editable_price_export_writes_strike_per_text_run() {
        let dir = tempfile::tempdir().unwrap();
        let mut slide = crate::model::demo().slides.remove(0);
        let mut price = Node::new(Kind::Text, [20., 20., 500., 100.], 0);
        let old_price = "1000 ₽";
        price.text = format!("{old_price} 700 ₽");
        price.format_text(0..old_price.len(), 8);
        let mut whole = price.clone();
        whole.id = uuid::Uuid::new_v4();
        whole.rect[1] += 120.;
        whole.text = old_price.into();
        whole.format_text(0..0, 8);
        slide.nodes = vec![price, whole];

        skeleton(dir.path(), 1).unwrap();
        page(dir.path(), 1, &slide, 0, true).unwrap();
        let xml = fs::read_to_string(dir.path().join("ppt/slides/slide1.xml")).unwrap();
        let runs = xml.split("<a:r>").skip(1).collect::<Vec<_>>();
        assert_eq!(runs.len(), 3);
        for (run, strike, text) in [
            (runs[0], "sngStrike", "1000 ₽"),
            (runs[1], "noStrike", " 700 ₽"),
            (runs[2], "sngStrike", "1000 ₽"),
        ] {
            assert!(run.contains(&format!("strike=\"{strike}\"")));
            assert!(run.contains(&format!("<a:t>{text}</a:t>")));
        }
    }

    #[test]
    fn editable_arrow_images_keep_heads_and_strokes_at_double_scale() {
        let dir = tempfile::tempdir().unwrap();
        let mut slide = crate::model::demo().slides.remove(0);
        slide.inset = [0.; 4];
        slide.nodes.clear();
        let mut cases = Vec::new();
        for stroke in [1., 8., 16.] {
            for kind in [Kind::Line, Kind::Arrow] {
                for (w, h, flip, rotation) in [
                    (100., 1., [false, false], 0.),
                    (100., 1., [true, false], 0.),
                    (1., 100., [false, false], 0.),
                    (1., 100., [false, true], 0.),
                    (100., 70., [true, false], 23.),
                ] {
                    let mut line = Node::new(kind, [80., 80., w, h], 0x132344);
                    line.stroke = stroke;
                    line.flip = flip;
                    line.rotation = rotation;
                    slide.nodes.push(line);
                    cases.push((kind, w, h, stroke, flip, rotation));
                }
            }
        }
        skeleton(dir.path(), 1).unwrap();
        page(dir.path(), 1, &slide, 0, true).unwrap();
        for (i, (kind, w, h, stroke, flip, rotation)) in cases.into_iter().enumerate() {
            let png = fs::read(dir.path().join(format!("ppt/media/s1p{}.png", i + 3))).unwrap();
            let crop = image::load_from_memory(&png).unwrap().into_rgba8();
            let [x, y, width, height] = slide.visible_bounds(&slide.nodes[i]);
            assert_eq!(crop.width(), (2. * ((x + width).ceil() - x.floor())) as u32);
            assert_eq!(
                crop.height(),
                (2. * ((y + height).ceil() - y.floor())) as u32
            );
            let reference = raster(&slide, 0, Part::Object(i), [0., 0., 240., 240.]).unwrap();
            let reference = image::load_from_memory(&reference).unwrap().into_rgba8();
            for (px, py, _) in reference
                .enumerate_pixels()
                .filter(|(_, _, rgba)| rgba[3] >= 128)
            {
                let cx = px as i32 - (2. * x.floor()) as i32;
                let cy = py as i32 - (2. * y.floor()) as i32;
                assert!(cx >= 0 && cy >= 0);
                assert!((cx as u32) < crop.width() && (cy as u32) < crop.height());
                assert!(crop.get_pixel(cx as u32, cy as u32)[3] >= 128);
            }

            let length = w.hypot(h);
            let head = (stroke * 3. + 8.).min(length * 0.45);
            let (along, across) = if kind == Kind::Arrow {
                (length - head * 0.94, head * 0.42)
            } else {
                (length * 0.5, 0.)
            };
            let u = (w * along - h * across) / length;
            let v = (h * along + w * across) / length;
            let dx = if flip[0] { w - u } else { u } - w * 0.5;
            let dy = if flip[1] { h - v } else { v } - h * 0.5;
            let (sin, cos) = rotation.to_radians().sin_cos();
            let px = 2. * (80. + w * 0.5 + dx * cos - dy * sin);
            let py = 2. * (80. + h * 0.5 + dx * sin + dy * cos);
            assert!(
                reference.get_pixel(px as u32, py as u32)[3] >= 128,
                "missing {kind:?} ink for stroke {stroke}, flip {flip:?}, rotation {rotation}"
            );
        }
    }

    #[test]
    fn all_hidden_preserves_destination() {
        let dir = tempfile::tempdir().unwrap();
        let mut deck = crate::showcase::build();
        for s in &mut deck.slides {
            s.hidden = true;
        }
        for ext in ["pptx", "pdf"] {
            let path = dir.path().join(format!("test.{ext}"));
            fs::write(&path, b"untouched").unwrap();
            assert!(
                if ext == "pptx" {
                    export(&deck, &path, true)
                } else {
                    crate::export::export_pdf(&deck, &path)
                }
                .is_err()
            );
            assert_eq!(fs::read(path).unwrap(), b"untouched");
        }
    }
    #[test]
    fn export_both_modes() {
        let dir = tempfile::tempdir().unwrap();
        let mut deck = crate::showcase::build();
        for s in &mut deck.slides {
            s.layout_if_changed(&mut None, |n| [n.rect[2], n.rect[3]]);
        }
        for editable in [true, false] {
            let name = if editable {
                "Editable.pptx"
            } else {
                "Visual.pptx"
            };
            let path = dir.path().join(name);
            assert_eq!(export(&deck, &path, editable).unwrap(), 13);
            let unzip = |pattern: &str| {
                let output = std::process::Command::new("/usr/bin/unzip")
                    .arg("-p")
                    .arg(&path)
                    .arg(pattern)
                    .output()
                    .unwrap();
                assert!(output.status.success());
                String::from_utf8(output.stdout).unwrap()
            };
            let xml = unzip("ppt/slides/slide*.xml");
            assert_eq!(xml.matches("<p:sld ").count(), 13);
            assert_eq!(xml.contains("<p:txBody>"), editable);
            assert_eq!(xml.contains("<a:tbl>"), editable);
            if !editable {
                assert_eq!(xml.matches("<p:pic>").count(), 13)
            }
            if let Ok(root) = std::env::var("PPTX_TEST_OUTPUT") {
                fs::copy(path, Path::new(&root).join(name)).unwrap();
            }
        }
    }
}
