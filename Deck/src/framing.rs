use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sizing {
    #[default]
    Fill,
    Fit,
    Crop,
    Tile,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub mode: Sizing,
    pub scale: f32,
    // Relative to the image, so the same focal point survives canvas zoom and resize.
    pub offset: [f32; 2],
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            mode: Sizing::Fill,
            scale: 1.,
            offset: [0.; 2],
        }
    }
}
impl Placement {
    pub fn valid(self) -> bool {
        self.scale.is_finite()
            && self.scale > 0.
            && self.scale <= 8.
            && self.offset.iter().all(|v| {
                v.is_finite()
                    && match self.mode {
                        Sizing::Crop => v.abs() <= 1. + 1. / self.scale,
                        _ => v.abs() <= 1.,
                    }
            })
    }
    pub fn blend(self, other: Self, t: f32) -> Self {
        if self.mode != other.mode
            && !matches!(
                (self.mode, other.mode),
                (Sizing::Fill, Sizing::Crop) | (Sizing::Crop, Sizing::Fill)
            )
        {
            return if t < 0.5 { self } else { other };
        }
        if t >= 1. {
            return other;
        }
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            mode: if self.mode == other.mode {
                self.mode
            } else {
                Sizing::Crop
            },
            scale: mix(self.scale, other.scale),
            offset: std::array::from_fn(|i| mix(self.offset[i], other.offset[i])),
        }
    }
}
#[derive(Clone, Copy)]
pub struct Frame {
    pub rect: [f32; 4],
    pub ratio: f32,
}
impl Frame {
    pub fn fit(self) -> f32 {
        let [_, _, w, h] = self.rect;
        let q = w / (h * self.ratio);
        q.min(1. / q)
    }
    fn dimensions(self, p: Placement) -> [f32; 2] {
        let [_, _, w, h] = self.rect;
        let scale = match p.mode {
            Sizing::Fill => 1.,
            Sizing::Fit => self.fit(),
            Sizing::Crop => p.scale,
            Sizing::Tile => p.scale / 3.,
        };
        let a = w.max(h * self.ratio) * scale;
        let b = a / self.ratio;
        [a, b]
    }
    pub fn extent(self, p: Placement) -> [f32; 4] {
        let [_, _, w, h] = self.rect;
        let [a, b] = self.dimensions(p);
        let p = self.limited(p);
        if p.mode == Sizing::Tile {
            return [p.offset[0] * a, p.offset[1] * b, a, b];
        }
        [
            (w - a) * 0.5 + p.offset[0] * a,
            (h - b) * 0.5 + p.offset[1] * b,
            a,
            b,
        ]
    }
    pub fn manual(self, mut p: Placement) -> Placement {
        if p.mode == Sizing::Fit {
            p.scale = self.fit()
        }
        if p.mode != Sizing::Tile {
            p.mode = Sizing::Crop
        }
        p
    }
    fn limited(self, mut p: Placement) -> Placement {
        let size = self.dimensions(p);
        for i in 0..2 {
            if p.mode == Sizing::Tile {
                p.offset[i] %= 1.;
            } else {
                // Keep some of the image in view even with a deliberately loose crop.
                let span = self.rect[i + 2];
                let visible = span.min(size[i]) * 0.1;
                let max = ((span + size[i]) * 0.5 - visible) / size[i];
                p.offset[i] = p.offset[i].clamp(-max, max)
            }
        }
        p
    }
    pub fn pan(self, p: Placement, delta: [f32; 2]) -> Placement {
        let mut p = self.limited(self.manual(p));
        let r = self.extent(p);
        for i in 0..2 {
            p.offset[i] += delta[i] / r[i + 2]
        }
        self.limited(p)
    }
    pub fn zoom(self, p: Placement, factor: f32, anchor: [f32; 2]) -> Placement {
        let mut p = self.manual(p);
        let old = self.extent(p);
        let min = if p.mode == Sizing::Tile {
            0.25
        } else {
            0.1_f32.min(self.fit())
        };
        p.scale = (p.scale * factor).clamp(min, 8.);
        p.offset = [0.; 2];
        let new = self.extent(p);
        for i in 0..2 {
            p.offset[i] = (anchor[i] - new[i]) / new[i + 2] - (anchor[i] - old[i]) / old[i + 2]
        }
        self.limited(p)
    }
    pub fn center(self) -> [f32; 2] {
        [self.rect[2] * 0.5, self.rect[3] * 0.5]
    }
    pub fn local(self, x: f32, y: f32) -> [f32; 2] {
        [x - self.rect[0], y - self.rect[1]]
    }
    pub fn contains(self, pt: [f32; 2]) -> bool {
        (0..2).all(|i| pt[i] >= 0. && pt[i] <= self.rect[i + 2])
    }
    pub fn grip_radius(self, z: f32) -> f32 {
        (self.rect[2].min(self.rect[3]) * z * 0.25).min(9.)
    }
    pub fn handle(self, pt: [f32; 2], z: f32) -> Option<[f32; 2]> {
        let [_, _, w, h] = self.rect;
        let (i, j) = crate::edges::hit(w * z, h * z, pt[0] * z, pt[1] * z)?;
        Some([w * (i + 1) as f32 * 0.5, h * (j + 1) as f32 * 0.5])
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Start,
    Set(Sizing),
    Reset,
    Done,
    Cancel,
    Scale(f32),
}
#[derive(Clone, Copy)]
pub enum Gesture {
    Pan,
    Scale([f32; 2]),
    Slider,
    Navigator(f32, f32),
}
#[derive(Clone, Copy)]
pub struct Session {
    pub placement: Placement,
    pub gesture: Option<(Gesture, [f32; 2], Placement)>,
}
impl Editor {
    pub fn image_frame(&self) -> Option<Frame> {
        let f = self.s.paint().1;
        let ratio = self.ui.pictures.get(f.image.as_ref()?).ratio;
        let rect = self.s.selected().map_or([0., 0., 1280., 720.], |n| {
            let [x, y, w, h] = self.s.slide().world(n);
            let (s, c) = n.rotation.to_radians().sin_cos();
            let (a, b) = (w * c.abs() + h * s.abs(), h * c.abs() + w * s.abs());
            [x + (w - a) / 2., y + (h - b) / 2., a, b]
        });
        Some(Frame { rect, ratio })
    }
    pub fn end_crop(&mut self, apply: bool) {
        if let Some(edit) = self.ui.crop.take()
            && apply
            && self.s.paint().1.placement != edit.placement
        {
            let old = self.s.clone();
            self.s.paint_mut().1.placement = edit.placement;
            self.record(old)
        }
    }
    pub fn image_action(&mut self, action: Action, cx: &mut Cx) {
        let Some(frame) = self.image_frame() else {
            return;
        };
        cx.notify();
        if matches!(action, Action::Done | Action::Cancel) {
            self.end_crop(matches!(action, Action::Done));
            return;
        }
        self.ui.picker = false;
        self.ui.entry = None;
        self.ui.slide_focus = false;
        self.ui.hot_grip = None;
        self.ui.tool = None;
        self.ui.photo_tool = None;
        self.ui.hand = false;
        self.ui.preview = None;
        self.ui.words = None;
        self.ui.tree.rename = None;
        self.editing = false;
        let active = self.ui.crop.is_some();
        let previous = self.s.paint().1.placement;
        let edit = self.ui.crop.get_or_insert(Session {
            placement: previous,
            gesture: None,
        });
        let p = &mut edit.placement;
        match action {
            Action::Set(mode) if mode != p.mode => {
                *p = if mode == Sizing::Crop && p.mode != Sizing::Tile {
                    frame.manual(*p)
                } else {
                    Placement {
                        mode,
                        ..Default::default()
                    }
                }
            }
            Action::Reset => {
                *p = Placement {
                    mode: p.mode,
                    ..Default::default()
                }
            }
            Action::Scale(f) => *p = frame.zoom(*p, f, frame.center()),
            _ => {}
        }
        if !active && !matches!(action, Action::Start | Action::Set(Sizing::Crop)) {
            self.end_crop(true)
        }
    }
    pub fn crop_key(&mut self, k: &Keystroke, w: &mut Window, cx: &mut Cx) {
        use self::Action::*;
        let cmd = match k.key.as_str() {
            "escape" => Cancel,
            "enter" => Done,
            "=" | "+" => Scale(1.1),
            "-" => Scale(1. / 1.1),
            "s" | "z" if k.modifiers.platform => {
                let command = if k.key == "s" {
                    Cmd::Save(k.modifiers.shift)
                } else if k.modifiers.shift {
                    // Redo must not commit a pending crop and invalidate its own history.
                    if self.redo.is_empty()
                        || self
                            .ui
                            .crop
                            .is_some_and(|e| e.placement != self.s.paint().1.placement)
                    {
                        return;
                    }
                    Cmd::Redo
                } else {
                    Cmd::Undo
                };
                self.run(command, w, cx);
                return;
            }
            "left" | "right" | "up" | "down" => {
                let d = if k.modifiers.shift { 10. } else { 1. };
                let delta = match k.key.as_str() {
                    "left" => [-d, 0.],
                    "right" => [d, 0.],
                    "up" => [0., -d],
                    _ => [0., d],
                };
                if let Some(frame) = self.image_frame()
                    && let Some(edit) = &mut self.ui.crop
                {
                    edit.placement = frame.pan(edit.placement, delta);
                    cx.notify()
                }
                return;
            }
            _ => return,
        };
        self.image_action(cmd, cx)
    }
    pub fn crop_down(&mut self, e: &MouseDownEvent, x: f32, y: f32, z: f32, cx: &mut Cx) -> bool {
        if self.ui.crop.is_some() {
            if let Some(frame) = self.image_frame() {
                let point = frame.local(x, y);
                let gesture = if let Some(c) = frame.handle(point, z) {
                    Some(Gesture::Scale(c))
                } else if frame.contains(point) {
                    Some(Gesture::Pan)
                } else {
                    None
                };
                if e.button == MouseButton::Left
                    && let Some(g) = gesture
                {
                    let edit = self.ui.crop.as_mut().unwrap();
                    edit.gesture = Some((
                        g,
                        [e.position.x.into(), e.position.y.into()],
                        edit.placement,
                    ));
                    return true;
                }
            }
            self.end_crop(true);
            return true;
        }
        if e.button != MouseButton::Left
            || e.click_count != 2
            || self.ui.tool.is_some()
            || self.ui.hand
        {
            return false;
        }
        let slide = self.s.slide();
        if let Some(id) = slide.hit(x, y) {
            if slide.get(id).fill.image.is_none() {
                return false;
            }
            self.s.sel = vec![id];
        } else if slide.fill.image.is_some()
            && (0. ..=1280.).contains(&x)
            && (0. ..=720.).contains(&y)
        {
            self.s.sel.clear()
        } else {
            return false;
        }
        self.image_action(Action::Start, cx);
        true
    }
    pub fn crop_motion(&mut self, e: &MouseMoveEvent, z: f32, cx: &mut Cx) {
        let Some(frame) = self.image_frame() else {
            return;
        };
        let Some(edit) = &mut self.ui.crop else {
            return;
        };
        let Some((g, start, p)) = edit.gesture else {
            return;
        };
        let dx = f32::from(e.position.x) - start[0];
        let dy = f32::from(e.position.y) - start[1];
        if dx == 0. && dy == 0. && !matches!(g, Gesture::Slider) {
            edit.placement = p;
            cx.notify();
            return;
        }
        edit.placement = match g {
            Gesture::Pan => frame.pan(p, [dx / z, dy / z]),
            Gesture::Navigator(sx, sy) => frame.pan(p, [-dx / sx, -dy / sy]),
            Gesture::Scale(c) => {
                let [_, _, w, h] = frame.rect;
                let anchor = [w - c[0], h - c[1]];
                let (vx, vy) = (c[0] - anchor[0], c[1] - anchor[1]);
                let factor = 1. + (dx * vx + dy * vy) / (z * (vx * vx + vy * vy).max(0.0001));
                frame.zoom(p, factor, anchor)
            }
            Gesture::Slider => frame.zoom(
                p,
                slider_scale(p, dx / 204.) / frame.manual(p).scale,
                frame.center(),
            ),
        };
        cx.notify()
    }
}
pub fn slider_scale(p: Placement, t: f32) -> f32 {
    let min = if p.mode == Sizing::Tile {
        0.25_f32
    } else {
        0.1
    };
    min * (8. / min).powf(t.clamp(0., 1.))
}

#[cfg(test)]
mod tests {
    use super::{Frame, Placement, Sizing};
    fn frame() -> Frame {
        Frame {
            rect: [30., 80., 600., 600.],
            ratio: 2.,
        }
    }
    #[test]
    fn resized_crop_stays_visible_and_drags_immediately() {
        let f = Frame {
            rect: [0., 0., 400., 400.],
            ratio: 1.,
        };
        let p = f.pan(Placement::default(), [300., 0.]);
        let tall = Frame {
            rect: [0., 0., 400., 1000.],
            ..f
        };
        let x = tall.extent(p)[0];
        assert!(x <= 360.);
        assert!((tall.extent(tall.pan(p, [-5., 0.]))[0] - x + 5.).abs() < 0.001);
        assert_eq!(f.extent(p)[0], 300.);
    }
    #[test]
    fn small_photo_can_reach_every_corner() {
        let f = Frame {
            rect: [0., 0., 600., 600.],
            ratio: 1.,
        };
        let p = f.zoom(Placement::default(), 0.1, f.center());
        for x in [0., 540.] {
            for y in [0., 540.] {
                let q = f.pan(p, [x - 270., y - 270.]);
                assert!(q.valid());
                assert_eq!(f.extent(q), [x, y, 60., 60.]);
                let mut doc = crate::model::demo();
                doc.slides[0].fill.placement = q;
                doc.validate().unwrap();
            }
        }
    }
    #[test]
    fn tiny_frame_has_distinct_corner_and_center() {
        let f = Frame {
            rect: [0., 0., 64., 64.],
            ratio: 1.,
        };
        assert_eq!(f.handle(f.center(), 0.25), None);
        assert_eq!(f.handle([4., 4.], 0.25), Some([0., 0.]));
    }
    #[test]
    fn fill_fit_and_original_size() {
        let f = frame();
        let p = Placement::default();
        let fit = Placement {
            mode: Sizing::Fit,
            ..p
        };
        assert_eq!(f.extent(p), [-300., 0., 1200., 600.]);
        assert_eq!(f.extent(fit), [0., 150., 600., 300.]);
        assert_eq!(f.extent(f.manual(fit)), f.extent(fit));
        let mut portrait = f;
        portrait.ratio = 0.5;
        assert_eq!(portrait.extent(fit), [150., 0., 300., 600.]);
        assert_eq!(portrait.extent(p), [0., -300., 600., 1200.]);
    }
    #[test]
    fn zoom_preserves_pointer_and_pan_scales_with_canvas() {
        let f = frame();
        let initial = f.pan(Placement::default(), [32., -44.]);
        let focus = [456., 207.];
        let p = f.zoom(initial, 1.8, focus);
        let a = f.extent(initial);
        let b = f.extent(p);
        let small = Frame {
            rect: [0., 0., 150., 150.],
            ..f
        }
        .extent(p);
        for i in 0..2 {
            assert!(((focus[i] - a[i]) / a[i + 2] - (focus[i] - b[i]) / b[i + 2]).abs() < 0.00001);
            assert_eq!(small[i], b[i] / 4.);
        }
        assert_eq!(f.zoom(p, 100., focus).scale, 8.);
        assert_eq!(f.zoom(p, 0., focus).scale, 0.1);
    }
    #[test]
    fn repeat_wraps_and_keeps_proportions() {
        let f = frame();
        let p = Placement {
            mode: Sizing::Tile,
            ..Default::default()
        };
        let [_, _, a, b] = f.extent(p);
        assert_eq!([a, b], [400., 200.]);
        assert_eq!(f.pan(p, [a * 4., -b * 6.]).offset, [0., 0.]);
        let q = f.zoom(p, 0.01, [0., 0.]);
        assert_eq!(q.scale, 0.25);
        assert_eq!(f.extent(q), [0., 0., 100., 50.]);
    }
    #[test]
    fn crop_round_trip_and_old_files() {
        let legacy: crate::PaintStyle =
            serde_json::from_str(r#"{"angle":0,"image":"abc"}"#).unwrap();
        assert_eq!(legacy.placement, Placement::default());
        let mut doc = crate::model::demo();
        let p = frame().pan(Placement::default(), [50., 100.]);
        doc.slides[1].fill.placement = p;
        doc.slides[1].nodes[2].fill.placement = p;
        let data = serde_json::to_vec(&doc).unwrap();
        assert_eq!(doc, serde_json::from_slice(&data).unwrap());
        doc.slides[1].fill.placement.scale = 0.;
        assert!(doc.validate().is_err());
    }
    #[test]
    fn smart_crop_blends_in_normalized_coordinates() {
        let a = Placement::default();
        let b = Placement {
            mode: Sizing::Crop,
            scale: 3.,
            offset: [0.3, -0.5],
        };
        let mid = a.blend(b, 0.5);
        assert_eq!(mid.scale, 2.);
        assert_eq!(mid.offset, [0.15, -0.25]);
        assert_eq!(mid.mode, Sizing::Crop);
    }
}
