use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::ImageDecoder;
use std::{
    io::{Cursor, Read},
    sync::Arc,
};

const MAX_BYTES: usize = 96 * 1024 * 1024;
pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}
struct Picture {
    fill: PaintStyle,
    size: [f32; 2],
    name: String,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Destination {
    New([f32; 2]),
    Layer(Id),
    Background,
}

impl PaintStyle {
    pub fn replace_image(&mut self, mut next: Self) {
        if self.image.is_some() {
            next.placement = self.placement
        }
        *self = next
    }
}
impl Source {
    fn decode(self) -> anyhow::Result<Picture> {
        let (bytes, name) = match self {
            Self::File(path) => {
                let file = std::fs::File::open(&path)?;
                anyhow::ensure!(file.metadata()?.is_file(), "Expected a file");
                let mut bytes = vec![];
                file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
                (
                    bytes,
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                )
            }
            Self::Bytes(data) => (data, "Pasted image".into()),
        };
        anyhow::ensure!(bytes.len() <= MAX_BYTES, "Image exceeds 96 MB");
        let reader = image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
        let format = reader.format();
        if format == Some(image::ImageFormat::Gif) {
            use image::AnimationDecoder;
            let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(&bytes))?;
            let (w, h) = decoder.dimensions();
            let cost = u64::from(w) * u64::from(h) * 4;
            anyhow::ensure!(
                cost > 0 && cost <= 256 << 20 && w.max(h) <= 8192,
                "GIF dimensions exceed limit"
            );
            let mut count = 0;
            for frame in decoder.into_frames() {
                frame?;
                count += 1;
                anyhow::ensure!(
                    count <= 2048 && cost * count <= 256 << 20,
                    "GIF exceeds frame budget"
                );
            }
            anyhow::ensure!(count > 0, "Empty GIF");
            return Ok(Picture {
                size: [w as f32, h as f32],
                name,
                fill: PaintStyle {
                    image: Some(Arc::new(STANDARD.encode(bytes))),
                    ..Default::default()
                },
            });
        }
        anyhow::ensure!(
            matches!(
                format,
                Some(
                    image::ImageFormat::Jpeg
                        | image::ImageFormat::Png
                        | image::ImageFormat::WebP
                        | image::ImageFormat::Tiff
                )
            ),
            "Unsupported image"
        );
        let mut decoder = reader.into_decoder()?;
        let (w, h) = decoder.dimensions();
        anyhow::ensure!(
            w > 0 && h > 0 && w.max(h) <= 32768 && decoder.total_bytes() <= 256 * 1024 * 1024,
            "Image dimensions exceed limit"
        );
        let orientation = decoder.orientation()?;
        let mut im = image::DynamicImage::from_decoder(decoder)?;
        im.apply_orientation(orientation);
        let resize = im.width() > 2560 || im.height() > 1440;
        if resize {
            im = im.resize(2560, 1440, image::imageops::FilterType::Triangle)
        }
        let size = [im.width() as f32, im.height() as f32];
        let data = if !resize
            && orientation == image::metadata::Orientation::NoTransforms
            && matches!(
                format,
                Some(image::ImageFormat::Jpeg | image::ImageFormat::Png)
            ) {
            bytes
        } else {
            let mut out = Cursor::new(Vec::new());
            im.write_to(&mut out, image::ImageFormat::Png)?;
            out.into_inner()
        };
        Ok(Picture {
            size,
            name,
            fill: PaintStyle {
                image: Some(Arc::new(STANDARD.encode(data))),
                ..Default::default()
            },
        })
    }
}
impl State {
    fn replaceable(&self, id: Id) -> bool {
        let s = self.slide();
        (matches!(
            s.get(id).kind,
            Kind::Rectangle | Kind::Frame | Kind::Ellipse
        ) || s.get(id).kind.vector())
            && !s.blocked(id, true)
    }
    pub fn drop_destination(&self, x: f32, y: f32) -> Destination {
        let s = self.slide();
        if let Some(hit) = s.hit(x, y) {
            let chain = s.chain(hit);
            if let Some(id) = chain.iter().rev().copied().find(|&id| self.replaceable(id)) {
                return Destination::Layer(id);
            }
        }
        Destination::New([x, y])
    }
    // Preview a transfer using the original slide. Leaving the target restores
    // the ordinary move, and the entire gesture produces one undo entry.
    pub fn transfer_photo(&mut self, id: Id, start: [f32; 2], end: [f32; 2]) -> bool {
        let s = self.slide();
        let n = s.get(id);
        if n.kind != Kind::Rectangle
            || n.compound.is_some()
            || n.fill.image.is_none()
            || n.parent.is_some()
            || s.nodes.iter().any(|v| v.parent == Some(id))
        {
            return false;
        }
        let mut scene = s.clone();
        scene.nodes.retain(|v| v.id != id);
        let Some(target) = scene.hit(end[0], end[1]) else {
            return false;
        };
        if !self.replaceable(target)
            || scene.get(target).kind == Kind::Frame
            || scene.get(target).fill.image.is_some()
            || scene.hit(start[0], start[1]) == Some(target)
        {
            return false;
        }
        scene
            .nodes
            .iter_mut()
            .find(|v| v.id == target)
            .unwrap()
            .fill = n.fill.clone();
        *self.slide_mut() = scene;
        self.sel = vec![target];
        true
    }
    fn paste_destination(&self) -> Destination {
        if let [id] = self.sel.as_slice()
            && self.replaceable(*id)
        {
            Destination::Layer(*id)
        } else {
            Destination::New([640., 360.])
        }
    }
    fn place(&mut self, pic: Picture, dest: Destination) {
        match dest {
            Destination::Layer(id) => {
                self.sel = vec![id];
                self.node().unwrap().fill.replace_image(pic.fill)
            }
            Destination::Background => {
                self.sel.clear();
                self.slide_mut().fill.replace_image(pic.fill)
            }
            Destination::New([x, y]) => {
                let [l, t, w, h] = self.slide().content();
                let [iw, ih] = pic.size;
                let factor = 1f32.min(w * 0.65 / iw).min(h * 0.75 / ih);
                let (a, b) = (iw * factor, ih * factor);
                let rect = [
                    (x - l - a / 2.).clamp(0., w - a),
                    (y - t - b / 2.).clamp(0., h - b),
                    a,
                    b,
                ];
                let mut n = Node::new(Kind::Rectangle, rect, 0);
                n.radius = 0.;
                n.fill = pic.fill;
                n.label = pic.name;
                self.sel = vec![n.id];
                self.slide_mut().nodes.push(n);
            }
        }
    }
}
impl Editor {
    pub fn picture(&mut self, cx: &mut Cx) {
        self.pick_file(false, cx)
    }
    pub fn pick_file(&mut self, insert: bool, cx: &mut Cx) {
        let target = self.s.clone();
        let doc = self.ui.recovery.id;
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose photo or GIF".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = dialog.await
                && let Some(path) = files.into_iter().next()
            {
                let _ = this.update(cx, |a, cx| {
                    if a.ui.recovery.id == doc
                        && a.s.i == target.i
                        && a.s.sel == target.sel
                        && a.s.doc == target.doc
                    {
                        let dest = if insert {
                            Destination::New([640., 360.])
                        } else {
                            a.s.sel
                                .last()
                                .copied()
                                .map_or(Destination::Background, Destination::Layer)
                        };
                        a.import_images(vec![Source::File(path)], dest, cx)
                    }
                });
            }
        })
        .detach()
    }
    pub fn paste_images(&mut self, cx: &mut Cx) {
        let mut sources = vec![];
        #[cfg(target_os = "macos")]
        sources.extend(mac::read());
        if sources.is_empty()
            && let Some(item) = cx.read_from_clipboard()
        {
            for e in item.entries() {
                if let ClipboardEntry::Image(i) = e {
                    sources.push(Source::Bytes(i.bytes().to_vec()))
                }
            }
        }
        if !sources.is_empty() {
            let dest = if self.ui.crop.is_some() && self.s.sel.is_empty() {
                Destination::Background
            } else {
                self.s.paste_destination()
            };
            self.import_images(sources, dest, cx)
        }
    }
    pub fn import_images(&mut self, sources: Vec<Source>, dest: Destination, cx: &mut Cx) {
        if sources.is_empty() || self.drag.is_some() {
            return;
        }
        if sources.len() > 16 {
            self.status = "Choose up to 16 images".into();
            cx.notify();
            return;
        }
        let target = self.s.clone();
        let doc = self.ui.recovery.id;
        self.status = "Loading image…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    sources
                        .into_iter()
                        .map(Source::decode)
                        .collect::<Result<Vec<_>, _>>()
                })
                .await;
            let _ = this.update(cx, |a, cx| {
                cx.notify();
                if doc != a.ui.recovery.id {
                    return;
                }
                if a.s.i != target.i
                    || a.s.sel != target.sel
                    || a.s.doc != target.doc
                    || a.drag.is_some()
                    || a.editing
                    || a.play
                    || a.ui.home
                {
                    a.status = "Image import cancelled".into();
                    return;
                }
                let Ok(pictures) = result else {
                    a.status = "Could not load image".into();
                    return;
                };
                let mut dest = dest;
                if pictures.len() > 1 && !matches!(dest, Destination::New(_)) {
                    dest = Destination::New([640., 360.])
                }
                let old = a.s.clone();
                if let Some(edit) = a.ui.crop.take() {
                    a.s.paint_mut().1.placement = edit.placement
                }
                let mut ids = vec![];
                for (i, pic) in pictures.into_iter().enumerate() {
                    let at = if let Destination::New([x, y]) = dest {
                        let d = i as f32 * 20.;
                        Destination::New([x + d, y + d])
                    } else {
                        dest
                    };
                    a.s.place(pic, at);
                    ids.extend_from_slice(&a.s.sel);
                }
                a.s.sel = ids;
                a.ui.slide_focus = false;
                a.ui.tool = None;
                a.ui.pending = None;
                a.ui.photo_tool = None;
                a.ui.hand = false;
                a.ui.entry = None;
                a.ui.picker = false;
                a.ui.end = false;
                a.ui.hot_grip = None;
                if old.doc != a.s.doc {
                    a.record(old)
                } else {
                    a.status = "Image unchanged".into()
                }
            });
        })
        .detach()
    }
}

// Finder supplies file URLs alongside plain text. Only consume explicit local file
// representations on Paste, never interpret plain clipboard text as a path.
#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)]
mod mac {
    use super::*;
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    use std::ffi::{CStr, c_char};
    type Obj = *mut Object;
    pub fn read() -> Vec<Source> {
        unsafe {
            let board: Obj = msg_send![class!(NSPasteboard), generalPasteboard];
            read_board(board)
        }
    }
    pub(super) unsafe fn read_board(board: Obj) -> Vec<Source> {
        unsafe {
            let items: Obj = msg_send![board, pasteboardItems];
            if items.is_null() {
                return vec![];
            }
            let count: usize = msg_send![items, count];
            let mut files = vec![];
            for i in 0..count.min(17) {
                let item: Obj = msg_send![items,objectAtIndex:i];
                let key: Obj =
                    msg_send![class!(NSString),stringWithUTF8String:c"public.file-url".as_ptr()];
                let value: Obj = msg_send![item,stringForType:key];
                if value.is_null() {
                    continue;
                }
                let ptr: *const c_char = msg_send![value, UTF8String];
                if !ptr.is_null()
                    && let Ok(text) = CStr::from_ptr(ptr).to_str()
                    && let Ok(url) = url::Url::parse(text)
                    && url.scheme() == "file"
                    && let Ok(path) = url.to_file_path()
                {
                    files.push(Source::File(path))
                }
            }
            if !files.is_empty() {
                return files;
            }
            for name in [
                c"com.compuserve.gif",
                c"public.png",
                c"public.jpeg",
                c"org.webmproject.webp",
                c"public.tiff",
            ] {
                let key: Obj = msg_send![class!(NSString),stringWithUTF8String:name.as_ptr()];
                let data: Obj = msg_send![board,dataForType:key];
                if data.is_null() {
                    continue;
                }
                let len: usize = msg_send![data, length];
                if len == 0 || len > MAX_BYTES {
                    continue;
                }
                let ptr: *const u8 = msg_send![data, bytes];
                if !ptr.is_null() {
                    return vec![Source::Bytes(std::slice::from_raw_parts(ptr, len).to_vec())];
                }
            }
            vec![]
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Destination, Kind, Node, Source, State};
    use crate::{
        framing::{Placement, Sizing},
        model::demo,
    };
    fn fixture() -> State {
        let mut doc = demo();
        doc.slides[0].nodes.clear();
        State {
            doc,
            i: 0,
            sel: vec![],
        }
    }
    #[test]
    fn photo_transfer_and_shape_drop() {
        let mut s = fixture();
        let star = Node::new(Kind::Star, [10., 10., 200., 200.], 0);
        let target = star.id;
        s.slide_mut().nodes.push(star);
        assert_eq!(s.drop_destination(110., 110.), Destination::Layer(target));
        assert!(matches!(s.drop_destination(11., 11.), Destination::New(_)));
        s.place(photo(), Destination::New([900., 360.]));
        assert!(s.transfer_photo(s.sel[0], [900., 360.], [110., 110.]));
        assert_eq!(s.sel, vec![target]);
        assert_eq!(s.slide().nodes.len(), 1);
        assert!(s.paint().1.image.is_some());
    }
    #[test]
    fn gif_preserves_both_frames() {
        use base64::Engine;
        use image::{Frame, RgbaImage, codecs::gif::GifEncoder};
        let mut bytes = Vec::new();
        let mut encoder = GifEncoder::new(&mut bytes);
        for c in [0, 255] {
            encoder
                .encode_frame(Frame::new(RgbaImage::from_pixel(
                    12,
                    8,
                    image::Rgba([c, 20, 30, 255]),
                )))
                .unwrap()
        }
        drop(encoder);
        let pic = Source::Bytes(bytes.clone()).decode().unwrap();
        assert_eq!(pic.size, [12., 8.]);
        assert_eq!(
            super::STANDARD
                .decode(pic.fill.image.unwrap().as_bytes())
                .unwrap(),
            bytes
        );
    }
    fn photo() -> super::Picture {
        Source::Bytes(include_bytes!("../assets/photos/0.jpg").to_vec())
            .decode()
            .unwrap()
    }
    #[test]
    fn insert_and_replace_preserves_crop() {
        let mut s = fixture();
        let dest = s.paste_destination();
        assert_eq!(dest, Destination::New([640., 360.]));
        s.place(photo(), dest);
        let n = s.node().unwrap();
        let id = n.id;
        let rect = n.rect;
        let p = Placement {
            mode: Sizing::Crop,
            scale: 1.43,
            offset: [0.12, -0.13],
        };
        n.fill.placement = p;
        let dest = s.drop_destination(640., 360.);
        assert_eq!(dest, Destination::Layer(id));
        s.place(
            Source::Bytes(include_bytes!("../assets/photos/1.jpg").to_vec())
                .decode()
                .unwrap(),
            dest,
        );
        assert_eq!(s.slide().nodes.len(), 1);
        assert_eq!(s.selected().unwrap().rect, rect);
        assert_eq!(s.paint().1.placement, p);
        s.doc.validate().unwrap();
    }
    #[test]
    fn drop_targets_frame_and_respects_lock() {
        let mut s = fixture();
        let f = Node::new(Kind::Frame, [20., 20., 500., 300.], 0);
        let id = f.id;
        s.slide_mut().nodes.push(f);
        assert_eq!(s.drop_destination(50., 50.), Destination::Layer(id));
        s.sel = vec![id];
        s.node().unwrap().locked = true;
        assert_eq!(s.drop_destination(50., 50.), Destination::New([50., 50.]));
        assert!(matches!(s.paste_destination(), Destination::New(_)));
    }
    #[test]
    fn unsupported_input_never_becomes_a_layer() {
        assert!(Source::Bytes(b"not an image".to_vec()).decode().is_err())
    }
    #[test]
    fn transparent_clipboard_png_and_tiff() {
        for format in [image::ImageFormat::Png, image::ImageFormat::Tiff] {
            let mut data = std::io::Cursor::new(vec![]);
            image::DynamicImage::new_rgba8(20, 10)
                .write_to(&mut data, format)
                .unwrap();
            let p = Source::Bytes(data.into_inner()).decode().unwrap();
            assert_eq!(p.size, [20., 10.]);
        }
    }
}
