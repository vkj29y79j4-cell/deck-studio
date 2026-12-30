use crate::model::{Id, Kind, Mode, Node, Slide};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Union,
    Subtract,
    Intersect,
    Exclude,
}

type Point = [f32; 2];
type Span = (f32, f32);

// A flat expression avoids nesting limits when combining existing results.
// Vertices are relative to the resulting layer. Subtracted operands can extend
// outside its bounds, so clip only the final evaluated spans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Step {
    Polygon(Vec<Point>),
    Apply(Op),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mask(Vec<Step>);

fn edges(poly: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}
fn polygon_spans(poly: &[Point], y: f32) -> Vec<Span> {
    let mut crossings: Vec<_> = edges(poly)
        .filter_map(|([x0, y0], [x1, y1])| {
            if (y0 > y) == (y1 > y) {
                return None;
            }
            Some(x0 + (x1 - x0) * ((y - y0) / (y1 - y0)))
        })
        .collect();
    crossings.sort_unstable_by(f32::total_cmp);
    crossings
        .chunks_exact(2)
        .filter(|c| c[0] < c[1])
        .map(|c| (c[0], c[1]))
        .collect()
}

fn merge(a: Vec<Span>, b: Vec<Span>, op: Op) -> Vec<Span> {
    let mut events = Vec::with_capacity(2 * (a.len() + b.len()));
    for (list, bit) in [(a, 1), (b, 2)] {
        for (l, r) in list {
            events.extend([(l, bit), (r, bit)]);
        }
    }
    events.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![];
    let mut bits = 0;
    let mut start = None;
    let mut it = events.into_iter().peekable();
    while let Some((x, bit)) = it.next() {
        bits ^= bit;
        if it.peek().is_some_and(|next| next.0 == x) {
            continue;
        }
        let filled = match op {
            Op::Union => bits != 0,
            Op::Intersect => bits == 3,
            Op::Subtract => bits == 1,
            Op::Exclude => bits == 1 || bits == 2,
        };
        if filled {
            start.get_or_insert(x);
        } else if let Some(l) = start.take() {
            out.push((l, x))
        }
    }
    out
}

impl Node {
    pub fn mask(&self) -> Mask {
        if let Some(m) = &self.compound {
            return m.clone();
        }
        let [_, _, w, h] = self.rect;
        let poly = if self.kind.vector() {
            self.outline()
                .into_iter()
                .map(|[x, y]| [x / w, y / h])
                .collect()
        } else {
            let (rx, ry) = if self.kind == Kind::Ellipse {
                (0.5, 0.5)
            } else {
                let r = self.radius.max(0.).min(w.min(h) / 2.);
                (r / w, r / h)
            };
            if rx == 0. || ry == 0. {
                vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
            } else {
                let mut points = Vec::new();
                for (quadrant, [cx, cy]) in
                    [[1. - rx, 1. - ry], [rx, 1. - ry], [rx, ry], [1. - rx, ry]]
                        .into_iter()
                        .enumerate()
                {
                    for i in 0..=32 {
                        let a = (quadrant as f32 + i as f32 / 32.) * std::f32::consts::FRAC_PI_2;
                        let (s, c) = if i % 32 == 0 {
                            [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)][(quadrant + i / 32) % 4]
                        } else {
                            a.sin_cos()
                        };
                        points.push([cx + rx * c, cy + ry * s]);
                    }
                }
                points
            }
        };
        Mask(vec![Step::Polygon(poly)])
    }
}
impl Mask {
    pub fn valid(&self) -> bool {
        let mut depth = 0;
        let mut vertices = 0;
        if self.0.len() > 255 {
            return false;
        }
        for step in &self.0 {
            match step {
                Step::Polygon(p) => {
                    vertices += p.len();
                    if p.len() < 3
                        || vertices > 4096
                        || p.iter().flatten().any(|x| !x.is_finite() || x.abs() > 1e6)
                    {
                        return false;
                    }
                    depth += 1;
                }
                Step::Apply(_) => {
                    if depth < 2 {
                        return false;
                    }
                    depth -= 1
                }
            }
        }
        depth == 1
    }
    fn evaluate(&self, y: f32) -> Vec<Span> {
        if let [Step::Polygon(p)] = self.0.as_slice() {
            return polygon_spans(p, y);
        }
        let mut stack = Vec::new();
        for step in &self.0 {
            match step {
                Step::Polygon(p) => stack.push(polygon_spans(p, y)),
                Step::Apply(op) => {
                    let (Some(b), Some(a)) = (stack.pop(), stack.pop()) else {
                        return vec![];
                    };
                    stack.push(merge(a, b, *op));
                }
            }
        }
        stack.pop().unwrap_or_default()
    }
    pub fn spans(&self, y: f32) -> Vec<Span> {
        if !(0. ..=1.).contains(&y) {
            return vec![];
        }
        let mut spans = self.evaluate(y.min(1. - f32::EPSILON));
        spans.retain_mut(|(l, r)| {
            *l = l.max(0.);
            *r = r.min(1.);
            *l < *r
        });
        spans
    }
    pub(crate) fn transform(&mut self, f: impl Fn(Point) -> Point) {
        for step in &mut self.0 {
            if let Step::Polygon(poly) = step {
                for p in poly {
                    *p = f(*p)
                }
            }
        }
    }
    // Within each band between polygon vertices and edge crossings, both
    // endpoints of every span are affine in y. Extrapolate to the two boundaries.
    fn bounds(&self) -> Option<[f32; 4]> {
        let mut ys = vec![];
        let mut lines = vec![];
        for step in &self.0 {
            if let Step::Polygon(p) = step {
                ys.extend(p.iter().map(|p| p[1]));
                for (a, b) in edges(p) {
                    let (a, b) = if a[1] < b[1] { (a, b) } else { (b, a) };
                    if b[1] > a[1] {
                        lines.push((a, b))
                    }
                }
            }
        }
        lines.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
        let slope = |a: Point, b: Point| (b[0] - a[0]) / (b[1] - a[1]);
        for (i, &(a, b)) in lines.iter().enumerate() {
            let m = slope(a, b);
            for &(c, d) in &lines[i + 1..] {
                if c[1] >= b[1] {
                    break;
                }
                let n = slope(c, d);
                if m == n {
                    continue;
                }
                let y = c[1] + (c[0] - a[0] - m * (c[1] - a[1])) / (m - n);
                if y > c[1] && y < b[1].min(d[1]) {
                    ys.push(y)
                }
                if ys.len() > 16384 {
                    return None;
                }
            }
        }
        ys.sort_unstable_by(f32::total_cmp);
        ys.dedup();
        let mut left = f32::INFINITY;
        let mut top = left;
        let mut right = -left;
        let mut bottom = right;
        for band in ys.windows(2) {
            let (a, b) = (band[0], band[1]);
            let d = (b - a) * 0.25;
            let p = self.evaluate(a + d);
            let q = self.evaluate(b - d);
            if let (Some(&(l, _)), Some(&(_, r)), Some(&(u, _)), Some(&(_, v))) =
                (p.first(), p.last(), q.first(), q.last())
            {
                left = left.min(l.min(u) - (l - u).abs() * 0.5);
                right = right.max(r.max(v) + (r - v).abs() * 0.5);
                top = top.min(a);
                bottom = bottom.max(b);
            }
        }
        (right - left > 0.0001 && bottom - top > 0.0001).then_some([
            left,
            top,
            right - left,
            bottom - top,
        ])
    }
}
impl Slide {
    pub fn combine(&mut self, ids: &[Id], op: Op) -> Result<Id, &'static str> {
        let selected: HashSet<_> = ids.iter().copied().collect();
        let layers: Vec<_> = self
            .nodes
            .iter()
            .filter(|n| selected.contains(&n.id))
            .collect();
        if layers.len() < 2 || layers.len() != ids.len() {
            return Err("Select two or more shapes");
        }
        let base = layers[0];
        if layers.iter().any(|n| {
            n.parent != base.parent
                || self.blocked(n.id, true)
                || !(n.kind.vector() || matches!(n.kind, Kind::Rectangle | Kind::Ellipse))
        }) {
            return Err("Select unlocked shapes in the same frame");
        }
        if self
            .nodes
            .iter()
            .any(|n| n.parent.is_some_and(|p| selected.contains(&p)))
        {
            return Err("Move child layers out first");
        }
        let mut result = Mask(vec![]);
        for (index, n) in layers.iter().enumerate() {
            let mut m = n.mask();
            let [x, y, w, h] = n.rect;
            m.transform(|[a, b]| {
                crate::edges::around([x + a * w, y + b * h], [x + w / 2., y + h / 2.], n.rotation)
            });
            result.0.append(&mut m.0);
            if index > 0 {
                result.0.push(Step::Apply(op))
            }
        }
        if !result.valid() {
            return Err("Too many points");
        }
        let rect = result.bounds().ok_or("No visible result")?;
        let [l, t, w, h] = rect;
        result.transform(|[x, y]| [(x - l) / w, (y - t) / h]);
        if !result.valid() || rect.iter().any(|x| !x.is_finite() || x.abs() >= 1e6) {
            return Err("Result outside canvas limits");
        }
        let id = base.id;
        let n = self.nodes.iter_mut().find(|n| n.id == id).unwrap();
        n.rect = rect;
        n.modes = [Mode::Fixed; 2];
        n.kind = Kind::Rectangle;
        n.radius = 0.;
        n.rotation = 0.;
        n.compound = Some(result);
        n.label = format!("{op:?}");
        self.nodes
            .retain(|n| n.id == id || !selected.contains(&n.id));
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: f32, y: f32, size: f32) -> Node {
        let mut n = Node::new(Kind::Rectangle, [x, y, size, size], 0x123456);
        n.radius = 0.;
        n
    }
    fn slide() -> Slide {
        let mut s = crate::model::demo().slides.remove(0);
        s.nodes = vec![rect(10., 20., 100.), rect(60., 20., 100.)];
        s.nodes[1].color = 0xabcdef;
        s
    }
    #[test]
    fn operations_keep_bottom_style_and_trim_bounds() {
        for (op, x, w, hits) in [
            (Op::Union, 10., 150., [true, true, true]),
            (Op::Intersect, 60., 50., [false, true, false]),
            (Op::Subtract, 10., 50., [true, false, false]),
            (Op::Exclude, 10., 150., [true, false, true]),
        ] {
            let mut s = slide();
            let base = s.nodes[0].id;
            assert_eq!(s.combine(&[s.nodes[1].id, base], op), Ok(base));
            assert_eq!(s.nodes.len(), 1);
            assert_eq!(s.nodes[0].color, 0x123456);
            assert_eq!(s.nodes[0].rect, [x, 20., w, 100.]);
            assert_eq!([35., 85., 135.].map(|x| s.hit(x, 60.) == Some(base)), hits);
        }
    }
    #[test]
    fn nested_hole_survives_round_trip_and_resize() {
        let mut s = slide();
        let base = s.nodes[0].id;
        s.nodes[1] = rect(35., 45., 50.);
        s.nodes[1].kind = Kind::Ellipse;
        s.combine(&[base, s.nodes[1].id], Op::Subtract).unwrap();
        s.nodes.push(rect(55., 65., 10.));
        s.combine(&[base, s.nodes[1].id], Op::Union).unwrap();
        let mut s: Slide = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        s.nodes[0].rect[2] = 200.;
        assert_eq!(s.hit(110., 70.), Some(base));
        assert_eq!(s.hit(90., 70.), None);
        assert_eq!(s.hit(62., 46.), Some(base));
    }
    #[test]
    fn reject_empty_locked_or_parent_without_edits() {
        let mut s = slide();
        let ids = [s.nodes[0].id, s.nodes[1].id];
        s.nodes[1].rect = s.nodes[0].rect;
        assert!(s.combine(&ids, Op::Exclude).is_err());
        s.nodes[1].locked = true;
        assert!(s.combine(&ids, Op::Union).is_err());
        s.nodes[1].locked = false;
        let mut child = rect(0., 0., 10.);
        child.parent = Some(ids[0]);
        s.nodes.push(child);
        assert!(s.combine(&ids, Op::Union).is_err());
        assert_eq!(s.nodes.len(), 3);
        assert!(s.nodes[0].compound.is_none());
        assert!(!Mask(vec![Step::Apply(Op::Union)]).valid());
    }
    #[test]
    fn curved_and_concave_masks() {
        let mut n = rect(0., 0., 100.);
        n.radius = 15.;
        assert!(n.mask().spans(0.01)[0].0 > 0.);
        n.kind = Kind::Star;
        assert!(n.mask().spans(0.9).len() == 2);
        assert!(n.mask().spans(1.1).is_empty());
    }
}
