use framing::{Action as ImageAction, Placement, Sizing};
use std::sync::Arc;
struct PictureAsset;
impl Asset for PictureAsset {
    type Source = Arc<Image>;
    type Output = Option<Arc<RenderImage>>;
    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move { source.to_image_data(renderer).ok() }
    }
}
// Only static sidebar previews use this asset. Keep original bytes and
// full-resolution rendering for the canvas, transitions and crop controls.
struct PreviewAsset;
impl Asset for PreviewAsset {
    type Source = Arc<Image>;
    type Output = Option<Arc<RenderImage>>;
    fn load(
        source: Self::Source,
        _: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move { make_preview(source.bytes()) }
    }
}
fn make_preview(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory(bytes)
        .ok()?
        .thumbnail(768, 768)
        .into_rgba8();
    for p in rgba.pixels_mut() {
        p.0.swap(0, 2)
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(rgba)])))
}
// Clip the entire texture pattern to the frame, including its corners, instead
// of rounding each tile or the off-screen bounds of the source image.
fn mask_rows(
    mask: &boolean::Mask,
    bounds: Bounds<Pixels>,
    scale: f32,
    inverse: bool,
    mut draw: impl FnMut(f32, f32, f32, f32),
) {
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    let origin = f32::from(bounds.origin.y);
    let first = (origin * scale).floor();
    let rows = ((origin + h) * scale - first).ceil();
    let count = rows.clamp(1., 4096.) as usize;
    let edge = |i: usize| {
        ((first + (rows * i as f32 / count as f32).round()) / scale - origin).clamp(0., h)
    };
    for i in 0..count {
        let (top, bottom) = (edge(i), edge(i + 1));
        if bottom <= top {
            continue;
        }
        let mut last = 0.;
        for (l, r) in mask.spans((top + bottom) * 0.5 / h) {
            if inverse {
                if l > last {
                    draw(last * w, l * w, top, bottom)
                }
                last = r;
            } else {
                draw(l * w, r * w, top, bottom)
            }
        }
        if inverse && last < 1. {
            draw(last * w, w, top, bottom)
        }
    }
}

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};
pub(crate) struct Picture {
    source: Arc<Image>,
    pub(crate) ratio: f32,
    texture: RefCell<Option<Arc<RenderImage>>>,
    preview: RefCell<Option<Arc<RenderImage>>>,
    large: bool,
    full: Cell<bool>,
    used: Cell<bool>,
    wake: Rc<Cell<Option<Instant>>>,
}
#[derive(Default)]
pub(crate) struct Pictures {
    // Weak keys avoid pinning deleted layers and prevent pointer reuse.
    sources: RefCell<HashMap<usize, (std::sync::Weak<String>, u64)>>,
    entries: RefCell<HashMap<u64, Rc<Picture>>>,
    wake: Rc<Cell<Option<Instant>>>,
}
impl Pictures {
    pub(crate) fn get(&self, data: &Arc<String>) -> Rc<Picture> {
        use base64::Engine;
        let key = Arc::as_ptr(data) as usize;
        if let Some((_, id)) = self.sources.borrow().get(&key)
            && let Some(pic) = self.entries.borrow().get(id)
        {
            pic.used.set(true);
            return pic.clone();
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data.as_bytes())
            .unwrap_or_default();
        let format = if bytes.starts_with(b"GIF8") {
            ImageFormat::Gif
        } else if bytes.starts_with(&[255, 216]) {
            ImageFormat::Jpeg
        } else {
            ImageFormat::Png
        };
        let source = Arc::new(Image::from_bytes(format, bytes));
        self.sources
            .borrow_mut()
            .insert(key, (Arc::downgrade(data), source.id()));
        let mut entries = self.entries.borrow_mut();
        let pic = entries.entry(source.id()).or_insert_with(|| {
            let (width, height) = image::ImageReader::new(std::io::Cursor::new(source.bytes()))
                .with_guessed_format()
                .ok()
                .and_then(|r| r.into_dimensions().ok())
                .filter(|&(w, h)| w > 0 && h > 0)
                .unwrap_or((1, 1));
            Rc::new(Picture {
                source,
                ratio: width as f32 / height as f32,
                large: width.max(height) > 1024,
                preview: Default::default(),
                full: Cell::new(false),
                texture: Default::default(),
                used: Cell::new(true),
                wake: self.wake.clone(),
            })
        });
        pic.used.set(true);
        pic.clone()
    }
    fn begin_frame(&mut self, w: &mut Window, cx: &mut App) {
        let entries = self.entries.get_mut();
        entries.retain(|_, pic| {
            let visible = pic.used.replace(false);
            if pic.full.replace(false) && visible {
                return true;
            }
            cx.remove_asset::<PictureAsset>(&pic.source);
            if let Some(texture) = pic.texture.take() {
                cx.drop_image(texture, Some(w))
            }
            if visible {
                return true;
            }
            cx.remove_asset::<PreviewAsset>(&pic.source);
            if let Some(preview) = pic.preview.take() {
                cx.drop_image(preview, Some(w))
            }
            false
        });
        self.sources
            .get_mut()
            .retain(|_, (data, id)| data.strong_count() > 0 && entries.contains_key(id));
    }
}
impl Picture {
    fn small(&self, window: &mut Window, cx: &mut App) -> Option<(Arc<RenderImage>, usize)> {
        let mut slot = self.preview.borrow_mut();
        if slot.is_none() {
            match window.use_asset::<PreviewAsset>(&self.source, cx) {
                Some(Some(preview)) => *slot = Some(preview),
                Some(None) => {
                    drop(slot);
                    return self.ready(window, cx);
                }
                None => {
                    self.full.set(true);
                    return Some((self.texture.borrow().as_ref()?.clone(), 0));
                }
            }
        }
        Some((slot.as_ref()?.clone(), 0))
    }
    fn ready(&self, window: &mut Window, cx: &mut App) -> Option<(Arc<RenderImage>, usize)> {
        self.full.set(true);
        let mut slot = self.texture.borrow_mut();
        if slot.is_none() {
            let Some(texture) = window.use_asset::<PictureAsset>(&self.source, cx) else {
                return Some((self.preview.borrow().as_ref()?.clone(), 0));
            };
            let texture = texture?;
            if texture.frame_count() == 0 {
                return None;
            }
            *slot = Some(texture);
        }
        let texture = slot.as_ref()?.clone();
        if texture.frame_count() == 1 {
            return Some((texture, 0));
        }
        static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
        let start = *START;
        let elapsed = start.elapsed().as_millis() as u64;
        let delay = |i| Duration::from(texture.delay(i)).as_millis().max(10) as u64;
        let total = (0..texture.frame_count()).map(delay).sum::<u64>();
        let mut time = elapsed % total;
        let mut index = 0;
        while time >= delay(index) {
            time -= delay(index);
            index += 1
        }
        // One pending wake-up for all visible GIFs in this editor.
        let next = start + Duration::from_millis(elapsed + delay(index) - time);
        if self.wake.get().is_none_or(|old| next < old) {
            let wake = self.wake.clone();
            wake.set(Some(next));
            let view = window.current_view();
            window
                .spawn(cx, async move |cx| {
                    Timer::after(next.saturating_duration_since(Instant::now())).await;
                    if wake.get() == Some(next) {
                        wake.set(None);
                        let _ = cx.update(|_, cx| cx.notify(view));
                    }
                })
                .detach();
        }
        Some((texture, index))
    }
}
fn paint_picture(
    pic: Rc<Picture>,
    p: Placement,
    radius: f32,
    shape: Option<boolean::Mask>,
    thumbnail: bool,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            if !bounds.intersects(&window.content_mask().bounds) {
                return;
            }
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 0. || h <= 0. {
                return;
            }
            let ratio = pic.ratio;
            let frame = framing::Frame {
                rect: [0., 0., w, h],
                ratio,
            };
            let [mut x, mut y, a, b] = frame.extent(p);
            let small = thumbnail
                && pic.large
                && pic.source.format() != ImageFormat::Gif
                && a.max(b) * window.scale_factor() <= 512.;
            let Some((texture, index)) = (if small {
                pic.small(window, cx)
            } else {
                pic.ready(window, cx)
            }) else {
                return;
            };
            let tiled = p.mode == Sizing::Tile;
            if tiled {
                if x > 0. {
                    x -= a
                }
                if y > 0. {
                    y -= b
                }
            }
            let nx = if tiled {
                ((w - x) / a).ceil().clamp(1., 14.) as usize
            } else {
                1
            };
            let ny = if tiled {
                ((h - y) / b).ceil().clamp(1., 14.) as usize
            } else {
                1
            };
            let scale = window.scale_factor();
            let snap = |v: f32| (v * scale).round() / scale;
            let r = radius.max(0.).min(w.min(h) * 0.5);
            let mut draw = |left: f32, limit: f32, top: f32, bottom: f32| {
                if top >= bottom {
                    return;
                }
                let mask = ContentMask {
                    bounds: Bounds::new(
                        bounds.origin + point(px(left), px(top)),
                        size(px(limit - left), px(bottom - top)),
                    ),
                };
                window.with_content_mask(Some(mask), |window| {
                    for j in 0..ny {
                        let t = snap(y + j as f32 * b);
                        let end = snap(y + (j + 1) as f32 * b);
                        if end <= top || t >= bottom || end <= t {
                            continue;
                        }
                        for i in 0..nx {
                            let l = snap(x + i as f32 * a);
                            let right = snap(x + (i + 1) as f32 * a);
                            if right <= l || right <= left || l >= limit {
                                continue;
                            }
                            let rect = Bounds::new(
                                bounds.origin + point(px(l), px(t)),
                                size(px(right - l), px(end - t)),
                            );
                            let _ = window.paint_image(
                                rect,
                                Default::default(),
                                texture.clone(),
                                index,
                                false,
                            );
                        }
                    }
                })
            };
            if let Some(shape) = &shape {
                mask_rows(shape, bounds, scale, false, draw);
                return;
            }
            draw(0., w, r, h - r);
            let steps = (r * scale).ceil().min(64.) as usize;
            for i in 0..steps {
                let start = i as f32 * r / steps as f32;
                let end = (i + 1) as f32 * r / steps as f32;
                let dy = r - (start + end) / 2.;
                let left = r - (r * r - dy * dy).max(0.).sqrt();
                draw(left, w - left, start, end);
                draw(left, w - left, h - end, h - start)
            }
        },
    )
    .size_full()
}
impl Editor {
    fn picture_layer(&self, fill: &PaintStyle, active: bool, radius: f32) -> Div {
        self.masked_picture(fill, active, radius, None, false)
    }
    fn masked_picture(
        &self,
        fill: &PaintStyle,
        active: bool,
        radius: f32,
        shape: Option<boolean::Mask>,
        thumbnail: bool,
    ) -> Div {
        let mut layer = at(0., 0.).size_full().overflow_hidden();
        if let Some(data) = &fill.image {
            let pic = self.ui.pictures.get(data);
            let p = self
                .ui
                .crop
                .filter(|_| active)
                .map_or(fill.placement, |edit| edit.placement);
            layer = layer.child(paint_picture(pic, p, radius, shape, thumbnail));
        }
        layer
    }
    fn image_modes(&self, cx: &Cx, mode: Sizing) -> Div {
        self.sliding(
            "picture-mode",
            match mode {
                Sizing::Fill => 0,
                Sizing::Fit => 1,
                Sizing::Crop => 2,
                Sizing::Tile => 3,
            },
            4,
        )
        .children(
            [
                (Sizing::Fill, "Fill"),
                (Sizing::Fit, "Fit"),
                (Sizing::Crop, "Crop"),
                (Sizing::Tile, "Tile"),
            ]
            .into_iter()
            .map(|(m, label)| {
                btn(cx, label, Cmd::Framing(ImageAction::Set(m)), false)
                    .px_0()
                    .flex_1()
                    .h(px(26.))
            }),
        )
    }
    fn crop_dock(&self, cx: &Cx, dock: Div, p: Placement) -> Div {
        let zoom = self.image_frame().map_or(1., |f| f.manual(p).scale);
        dock.child(tool(
            cx,
            "minus",
            Cmd::Framing(ImageAction::Scale(1. / 1.1)),
        ))
        .child(
            div()
                .w(px(50.))
                .text_center()
                .text_size(px(12.))
                .child(format!("{:.0}%", 100. * zoom)),
        )
        .child(tool(cx, "add", Cmd::Framing(ImageAction::Scale(1.1))))
        .child(sep())
        .child(tool(cx, "reset-image", Cmd::Framing(ImageAction::Reset)))
        .child(sep())
        .child(btn(cx, "Cancel", Cmd::Framing(ImageAction::Cancel), false))
        .child(primary(
            cx,
            "check",
            "Done",
            Cmd::Framing(ImageAction::Done),
        ))
    }
    fn crop_inspector(&self, cx: &Cx, p: Placement) -> Stateful<Div> {
        let mut panel =
            col()
                .id("edit-picture")
                .w(px(RIGHT))
                .h_full()
                .overflow_y_scroll()
                .text_size(px(12.))
                .child(
                    row()
                        .px(px(GUTTER))
                        .h(px(PANEL))
                        .gap(px(8.))
                        .child(icon("crop"))
                        .child(header("Edit image"))
                        .child(space())
                        .child(keycap("Esc").cursor_pointer().id("escape-crop").on_click(
                            cx.listener(|a, _, _, cx| {
                                a.end_crop(false);
                                cx.notify()
                            }),
                        )),
                );
        let Some(frame) = self.image_frame() else {
            return panel;
        };
        let [_, _, w, h] = frame.rect;
        let f = self.s.paint().1;
        let zoom = frame.manual(p).scale;
        let min = framing::slider_scale(p, 0.);
        let value = ((zoom / min).ln() / (8. / min).ln()).clamp(0., 1.);
        let mut preview = section();
        if let Some(data) = &f.image {
            let pic = self.ui.pictures.get(data);
            let a = (216. / frame.ratio).min(146.);
            let b = a * frame.ratio;
            let [x, y, iw, ih] = frame.extent(p);
            let sx = b / iw;
            let sy = a / ih;
            let mut source = div()
                .relative()
                .w(px(b))
                .h(px(a))
                .overflow_hidden()
                .child(paint_picture(pic, Placement::default(), 7., None, false));
            if p.mode != Sizing::Tile {
                source = source
                    .cursor(CursorStyle::OpenHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                            if let Some(edit) = &mut a.ui.crop {
                                edit.gesture = Some((
                                    framing::Gesture::Navigator(sx, sy),
                                    [e.position.x.into(), e.position.y.into()],
                                    p,
                                ));
                                cx.notify()
                            }
                        }),
                    )
                    .child(
                        at(-x * sx, -y * sy)
                            .w(px(w * sx))
                            .h(px(h * sy))
                            .border_2()
                            .border_color(rgb(ACCENT))
                            .bg(rgba(0x489aff20)),
                    )
            }
            preview = preview.child(
                row()
                    .justify_center()
                    .bg(rgb(CANVAS))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .child(source),
            );
        }
        preview = preview.child(self.image_modes(cx, p.mode));
        if let Some(c) = &f.credit {
            preview = preview.child(credit_link(c))
        }
        panel = panel.child(preview).child(
            section()
                .child(
                    row()
                        .child(header(if p.mode == Sizing::Tile {
                            "Tile scale"
                        } else {
                            "Scale"
                        }))
                        .child(space())
                        .child(sub(format!("{:.0}%", zoom * 100.)))
                        .child(tool(cx, "reset-image", Cmd::Framing(ImageAction::Reset))),
                )
                .child(
                    row()
                        .relative()
                        .w_full()
                        .h(px(24.))
                        .cursor(CursorStyle::ResizeLeftRight)
                        .child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded(px(2.))
                                .bg(ink(0.13))
                                .child(
                                    div()
                                        .w(px(6. + 204. * value))
                                        .h_full()
                                        .rounded(px(2.))
                                        .bg(rgb(SELECTED)),
                                ),
                        )
                        .child(
                            at(204. * value, 6.)
                                .size(px(12.))
                                .rounded(px(6.))
                                .bg(white())
                                .shadow_sm(),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |a, e: &MouseDownEvent, w, cx| {
                                let left = f32::from(w.viewport_size().width) - RIGHT + GUTTER + 6.;
                                if let Some(edit) = &mut a.ui.crop {
                                    edit.gesture = Some((framing::Gesture::Slider, [left, 0.], p));
                                    edit.placement = frame.zoom(
                                        p,
                                        framing::slider_scale(
                                            p,
                                            (f32::from(e.position.x) - left) / 204.,
                                        ) / zoom,
                                        frame.center(),
                                    );
                                    cx.notify()
                                }
                            }),
                        ),
                ),
        );
        panel.child(
            section()
                .child(
                    row()
                        .child(sub("Pan image"))
                        .child(space())
                        .child(keycap("Drag")),
                )
                .child(
                    row()
                        .child(sub("Zoom"))
                        .child(space())
                        .child(keycap("Scroll")),
                )
                .child(
                    row()
                        .child(sub("Apply"))
                        .child(space())
                        .child(keycap("Return")),
                ),
        )
    }
    fn crop_overlay(&self, z: f32) -> Div {
        let mut overlay = div().relative().w(px(1280. * z)).h(px(720. * z));
        let Some(frame) = self.image_frame() else {
            return overlay;
        };
        let [x, y, w, h] = frame.rect.map(|v| v * z);
        let p = self.ui.crop.unwrap().placement;
        if p.mode != Sizing::Tile
            && let Some(data) = &self.s.paint().1.image
        {
            let pic = self.ui.pictures.get(data);
            // Show only the discarded regions. Never duplicate pixels inside the frame.
            let [l, t, iw, ih] = frame.extent(p).map(|v| v * z);
            let source = Bounds::new(point(px(l), px(t)), size(px(iw), px(ih)));
            let photo = pic;
            let shape = self
                .s
                .selected()
                .filter(|n| {
                    n.rotation != 0.
                        || n.compound.is_some()
                        || n.kind.vector()
                        || n.kind == Kind::Ellipse
                })
                .map(|n| n.rotated_mask(n.rect[2], n.rect[3]).0);
            let ghost = canvas(
                |_, _, _| (),
                move |bounds, _, win, cx| {
                    let Some((texture, index)) = photo.ready(win, cx) else {
                        return;
                    };
                    let full = Bounds::new(bounds.origin + source.origin, source.size);

                    let scale = win.scale_factor();
                    let mut paint = |left: f32, right: f32, top: f32, bottom: f32| {
                        if right <= left || bottom <= top {
                            return;
                        }
                        let region = Bounds::new(
                            bounds.origin + point(px(left), px(top)),
                            size(px(right - left), px(bottom - top)),
                        );
                        win.with_content_mask(Some(ContentMask { bounds: region }), |win| {
                            let _ = win.paint_image(
                                full,
                                Default::default(),
                                texture.clone(),
                                index,
                                false,
                            );
                        });
                    };
                    paint(l, l + iw, t, 0.);
                    paint(l, l + iw, h, t + ih);
                    paint(l, 0., 0., h);
                    paint(w, l + iw, 0., h);
                    if let Some(mask) = &shape {
                        mask_rows(mask, bounds, scale, true, paint)
                    }
                },
            )
            .size_full();
            overlay = overlay.child(at(x, y).w(px(w)).h(px(h)).opacity(0.26).child(ghost));
        }
        let mut outline = at(x, y)
            .w(px(w))
            .h(px(h))
            .border_1()
            .border_color(rgb(ACCENT));
        for i in [1., 2.] {
            if p.mode == Sizing::Tile {
                break;
            }
            outline = outline
                .child(at(0., h * i / 3.).w_full().h(px(1.)).bg(ink(0.48)))
                .child(at(w * i / 3., 0.).w(px(1.)).h_full().bg(ink(0.48)))
        }
        overlay = overlay.child(outline);
        let half = frame.grip_radius(z).min(4.5);
        for left in [x, x + w] {
            for top in [y, y + h] {
                overlay = overlay.child(
                    at(left - half, top - half)
                        .size(px(2. * half))
                        .rounded(px(2.))
                        .bg(white())
                        .border_1()
                        .border_color(rgb(SELECTED)),
                )
            }
        }
        overlay
    }
}

#[cfg(test)]
mod picture_tests {
    use super::{Arc, DevicePixels, Pictures, Rc, make_preview};
    #[test]
    fn previews_preserve_dimensions_and_duplicate_sources_share_decoding() {
        use base64::Engine;
        let data = include_bytes!("../assets/photos/1.jpg");
        let p = make_preview(data).unwrap();
        assert_eq!(p.frame_count(), 1);
        assert_eq!(p.size(0).width, DevicePixels(768));
        let cache = Pictures::default();
        let a = Arc::new(base64::engine::general_purpose::STANDARD.encode(data));
        let b = Arc::new((*a).clone());
        assert!(Rc::ptr_eq(&cache.get(&a), &cache.get(&b)));
        assert_eq!(cache.get(&a).source.bytes(), data);
    }
}
