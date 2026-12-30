use gpui::CursorStyle;

// All distances are in window points, independent of the slide zoom.
// Keep the middle available for moving even on very small objects.
#[derive(Clone, Copy)]
pub struct Edge {
    pub dir: (i8, i8),
    pub rect: [f32; 4],
}
impl Edge {
    pub fn cursor(self) -> CursorStyle {
        match self.dir {
            (0, _) => CursorStyle::ResizeUpDown,
            (_, 0) => CursorStyle::ResizeLeftRight,
            (i, j) if i == j => CursorStyle::ResizeUpLeftDownRight,
            _ => CursorStyle::ResizeUpRightDownLeft,
        }
    }
}
pub fn zones(w: f32, h: f32) -> [Edge; 8] {
    let x = (w * 0.25).min(5.);
    let y = (h * 0.25).min(5.);
    let a = (w * 0.25).min(8.);
    let b = (h * 0.25).min(8.);
    [
        Edge {
            dir: (-1, 0),
            rect: [-5., 0., 5. + x, h],
        },
        Edge {
            dir: (1, 0),
            rect: [w - x, 0., 5. + x, h],
        },
        Edge {
            dir: (0, -1),
            rect: [0., -5., w, 5. + y],
        },
        Edge {
            dir: (0, 1),
            rect: [0., h - y, w, 5. + y],
        },
        Edge {
            dir: (-1, -1),
            rect: [-8., -8., 8. + a, 8. + b],
        },
        Edge {
            dir: (1, -1),
            rect: [w - a, -8., 8. + a, 8. + b],
        },
        Edge {
            dir: (-1, 1),
            rect: [-8., h - b, 8. + a, 8. + b],
        },
        Edge {
            dir: (1, 1),
            rect: [w - a, h - b, 8. + a, 8. + b],
        },
    ]
}
pub fn hit(w: f32, h: f32, x: f32, y: f32) -> Option<(i8, i8)> {
    zones(w, h)
        .into_iter()
        .rev()
        .find(|edge| {
            let [l, t, width, height] = edge.rect;
            x >= l && x <= l + width && y >= t && y <= t + height
        })
        .map(|edge| edge.dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_edges_and_diagonal_corners() {
        for z in [0.25, 1., 4.] {
            let (w, h) = (400. * z, 240. * z);
            for f in [0.2, 0.36, 0.78] {
                assert_eq!(hit(w, h, -3., h * f), Some((-1, 0)));
                assert_eq!(hit(w, h, w - 3., h * f), Some((1, 0)));
                assert_eq!(hit(w, h, w * f, 3.), Some((0, -1)));
                assert_eq!(hit(w, h, w * f, h + 3.), Some((0, 1)));
            }
            assert_eq!(hit(w, h, w - 4., 3.), Some((1, -1)));
            assert_eq!(hit(w, h, w + 6., h / 2.), None);
        }
    }
    #[test]
    fn small_centers_are_draggable() {
        for size in [1., 4., 12., 200.] {
            assert_eq!(hit(size, size, size / 2., size / 2.), None);
        }
    }
}

use crate::{
    Drag,
    model::{Kind, Node},
};
pub fn angle(v: f32) -> f32 {
    (v + 180.).rem_euclid(360.) - 180.
}
pub fn around([x, y]: [f32; 2], [a, b]: [f32; 2], degrees: f32) -> [f32; 2] {
    if degrees == 0. {
        return [x, y];
    }
    let (s, c) = degrees.to_radians().sin_cos();
    [a + c * (x - a) - s * (y - b), b + s * (x - a) + c * (y - b)]
}
impl Node {
    pub fn rotatable(&self) -> bool {
        self.kind.vector() || matches!(self.kind, Kind::Rectangle | Kind::Ellipse)
    }
    pub fn grip(&self, [x, y, w, h]: [f32; 4], z: f32, pt: [f32; 2]) -> Option<Drag> {
        let [u, v] = around(pt, [(x + w / 2.) * z, (y + h / 2.) * z], -self.rotation);
        let (a, b) = (u - x * z, v - y * z);
        if let Some((i, j)) = hit(w * z, h * z, a, b) {
            return Some(Drag::Size(i, j));
        }
        if self.rotatable()
            && (a < 0. || a > w * z || b < 0. || b > h * z)
            && a.abs()
                .min((w * z - a).abs())
                .hypot(b.abs().min((h * z - b).abs()))
                <= 23.
        {
            return Some(Drag::Rotate);
        }
        None
    }
    pub fn stretch(&mut self, r: [f32; 4], i: i8, j: i8, dx: f32, dy: f32, proportional: bool) {
        self.rect = r;
        let [x, y, w, h] = r;
        let [u, v] = around([dx, dy], [0., 0.], -self.rotation);
        let (a, b) = (i as f32, j as f32);
        if proportional {
            let factor = (1. + (a * w * u + b * h * v) / ((a * w).powi(2) + (b * h).powi(2)))
                .max(1. / w.min(h));
            self.set_value(2, w * factor);
            self.set_value(3, h * factor)
        } else {
            self.resize(r, i, j, u, v)
        }
        let (dw, dh) = (self.rect[2] - w, self.rect[3] - h);
        let [du, dv] = around([a * dw / 2., b * dh / 2.], [0., 0.], self.rotation);
        self.rect[0] = x + du - dw / 2.;
        self.rect[1] = y + dv - dh / 2.;
    }
    pub fn rotated_mask(&self, w: f32, h: f32) -> (crate::boolean::Mask, f32, f32) {
        let mut m = self.mask();
        let (s, c) = self.rotation.to_radians().sin_cos();
        let (a, b) = (w * c.abs() + h * s.abs(), h * c.abs() + w * s.abs());
        m.transform(|[u, v]| {
            let [x, y] = around([(u - 0.5) * w, (v - 0.5) * h], [0., 0.], self.rotation);
            [0.5 + x / a, 0.5 + y / b]
        });
        (m, a, b)
    }
}
pub fn cursor(drag: Drag, rotation: f32) -> CursorStyle {
    if let Drag::Size(i, j) = drag {
        let a = (j as f32).atan2(i as f32).to_degrees() + rotation;
        return [
            CursorStyle::ResizeLeftRight,
            CursorStyle::ResizeUpLeftDownRight,
            CursorStyle::ResizeUpDown,
            CursorStyle::ResizeUpRightDownLeft,
        ][((a / 45.).round() as i32).rem_euclid(4) as usize];
    }
    CursorStyle::Crosshair
}

#[test]
fn proportional_resize_pins_rotated_opposite_corner() {
    let mut n = Node::new(Kind::Star, [0., 0., 200., 100.], 0);
    n.rotation = 45.;
    let start = n.rect;
    let fixed = around([0., 0.], [100., 50.], 45.);
    let [dx, dy] = around([-100., -50.], [0., 0.], 45.);
    n.stretch(start, 1, 1, dx, dy, true);
    let [x, y, w, h] = n.rect;
    assert!((w - 100.).abs() < 0.001 && (h - 50.).abs() < 0.001);
    let pt = around([x, y], [x + w / 2., y + h / 2.], 45.);
    assert!((pt[0] - fixed[0]).hypot(pt[1] - fixed[1]) < 0.001);
    n.stretch(start, 1, 0, dx, dy, false);
    assert_eq!(n.rect[3], 100.);
}
#[test]
fn grip_beyond_corner_and_rotated_hit() {
    let mut n = Node::new(Kind::Rectangle, [100., 100., 200., 40.], 0);
    assert!(matches!(
        n.grip(n.rect, 1., [310., 90.]),
        Some(Drag::Rotate)
    ));
    n.rotation = 90.;
    let mut s = crate::model::demo().slides.remove(0);
    let id = n.id;
    s.nodes = vec![n];
    assert_eq!(s.hit(200., 50.), Some(id));
    assert_eq!(s.hit(120., 120.), None);
}
