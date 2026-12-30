use super::*;
// Geometry in screen points, relative to the slide. Handles stay usable at low zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub side: usize, // L, T, R, B, horizontal gap, vertical gap
    pub band: [f32; 4],
    pub center: [f32; 2],
    pub value: f32,
}
impl Grip {
    pub fn hit(&self, x: f32, y: f32) -> bool {
        let d = [(x - self.center[0]).abs(), (y - self.center[1]).abs()];
        d[self.side % 2] <= 7. && d[1 - self.side % 2] <= 13.
    }
    pub fn apply(&self, n: &mut Node, delta: [f32; 2], shift: bool, alt: bool) {
        let axis = self.side % 2;
        let dir = if matches!(self.side, 2 | 3) { -1. } else { 1. };
        let step = if shift { 10. } else { 1. };
        let v = (((self.value + delta[axis] * dir) / step).round() * step).clamp(0., 4096.);
        if self.side >= 4 {
            n.gap = v
        } else if alt || n.padding.is_some() {
            n.set_value(8 + self.side, v)
        } else {
            n.set_value(5, v)
        }
    }
}
impl State {
    pub fn grips(&self, z: f32) -> Vec<Grip> {
        let mut out = vec![];
        let Some(n) = self.selected() else { return out };
        let s = self.slide();
        if self.sel.len() != 1
            || n.kind != Kind::Frame
            || n.flow == Flow::Free
            || s.blocked(n.id, true)
        {
            return out;
        }
        let [x, y, w, h] = s.world(n).map(|v| v * z);
        let p = n.padding.unwrap_or([n.pad; 4]);
        let [l, t, r, b] = p.map(|v| v * z);
        let mut add = |side: usize, band: [f32; 4], value: f32| {
            let [a, b, c, d] = band;
            let mut center = [a + c / 2., b + d / 2.];
            if side < 4 {
                let axis = side % 2;
                let len = [w, h][axis];
                let inset = (value * z * 0.5).clamp(9., (len * 0.45).max(9.));
                center[axis] = [x, y][axis] + if side < 2 { inset } else { len - inset };
                center[1 - axis] = [y, x][axis] + [h, w][axis] * 0.36;
            }
            out.push(Grip {
                side,
                band,
                center,
                value,
            })
        };
        if w >= 40. && h >= 40. {
            add(0, [x, y, l, h], p[0]);
            add(1, [x + l, y, (w - l - r).max(0.), t], p[1]);
            add(2, [x + w - r, y, r, h], p[2]);
            add(3, [x + l, y + h - b, (w - l - r).max(0.), b], p[3]);
        }
        let children: Vec<_> = s
            .nodes
            .iter()
            .filter(|v| v.parent == Some(n.id) && !v.hidden)
            .collect();
        let gap = n.gap * z;
        for axis in 0..2 {
            let count = match (n.flow, axis) {
                (Flow::Row, 0) | (Flow::Column, 1) => children.len(),
                (Flow::Grid, 0) => n.columns as usize,
                (Flow::Grid, 1) => children.len().div_ceil(n.columns as usize),
                _ => 0,
            };
            if count < 2 {
                continue;
            }
            let span = [(w - l - r).max(0.), (h - t - b).max(0.)];
            let origin = [x + l, y + t];
            let track = (span[axis] - gap * (count - 1) as f32).max(0.) / count as f32;
            let mut edge = origin[axis];
            for j in 1..count {
                if n.flow != Flow::Grid {
                    let c = children[j - 1];
                    edge = [x, y][axis] + (c.rect[axis] + c.rect[axis + 2]) * z;
                } else if n.modes[axis] == Mode::Hug {
                    let cols = n.columns as usize;
                    edge += children
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| {
                            if axis == 0 {
                                i % cols == j - 1
                            } else {
                                i / cols == j - 1
                            }
                        })
                        .map(|(_, c)| c.rect[2 + axis] * z)
                        .fold(0., f32::max);
                } else {
                    edge += track
                }
                let band = if axis == 0 {
                    [edge, origin[1], gap, span[1]]
                } else {
                    [origin[0], edge, span[0], gap]
                };
                add(4 + axis, band, n.gap);
                edge += gap;
            }
        }
        // Separate intersecting grid controls.
        if n.flow == Flow::Grid {
            for g in &mut out {
                if g.side == 4 {
                    g.center[1] = y + t + (h - t - b) * 0.28
                }
                if g.side == 5 {
                    g.center[0] = x + l + (w - l - r) * 0.28
                }
            }
        }
        out
    }
}
impl Slide {
    #[cfg(test)]
    pub fn move_in_layout(&mut self, source: Id, x: f32, y: f32) -> bool {
        self.move_in_layout_with_notice(source, x, y).0
    }
    pub fn move_in_layout_with_notice(
        &mut self,
        source: Id,
        x: f32,
        y: f32,
    ) -> (bool, Option<String>) {
        if self.blocked(source, true) {
            return (false, None);
        }
        let n = self.get(source);
        let current = n.parent.filter(|p| self.get(*p).flow != Flow::Free);
        let parent = self
            .nodes
            .iter()
            .rev()
            .find(|f| {
                if f.kind != Kind::Frame
                    || f.flow == Flow::Free
                    || self.blocked(f.id, true)
                    || self.chain(f.id).contains(&source)
                {
                    return false;
                }
                let [a, b, w, h] = self.world(f);
                x >= a && x <= a + w && y >= b && y <= b + h
            })
            .map(|n| n.id)
            .or(current);
        let Some(p) = parent else {
            return (false, None);
        };
        let changed = n.parent != Some(p);
        let mut notice = None;
        if changed {
            let Some(res) = self.drop_layer_with_notice(source, (p, 0)) else {
                return (false, None);
            };
            notice = res;
        }
        let f = self.get(p);
        if f.flow != Flow::Grid {
            let axis = usize::from(f.flow == Flow::Column);
            self.reorder(source, p, axis, [x, y][axis]);
        } else {
            let [a, b, w, h] = self.world(f);
            let [l, t, r, bottom] = f.padding.unwrap_or([f.pad; 4]);
            let mut cells = vec![];
            for child in self
                .nodes
                .iter()
                .filter(|a| a.parent == Some(p) && !a.hidden)
            {
                let r = self.world(child);
                cells.push((child.id, (x - r[0] - r[2] / 2.).hypot(y - r[1] - r[3] / 2.)))
            }
            let Some(from) = cells.iter().position(|v| v.0 == source) else {
                return (false, None);
            };
            let cols = f.columns as usize;
            let rows = cells.len().div_ceil(cols);
            let to = if !f.modes.contains(&Mode::Hug) {
                let cell = |v: f32, span: f32, count: usize| {
                    ((v + f.gap * 0.5) / ((span + f.gap) / count as f32).max(1.))
                        .floor()
                        .clamp(0., (count - 1) as f32) as usize
                };
                let col = cell(x - a - l, w - l - r, cols);
                let row = cell(y - b - t, h - t - bottom, rows);
                (row * cols + col).min(cells.len() - 1)
            } else {
                cells
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| !changed || c.0 != source)
                    .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
                    .map_or(from, |(i, _)| i)
            };
            if to != from {
                self.drop_layer(source, (cells[to].0, if from < to { -1 } else { 1 }));
            }
        }
        (true, notice)
    }
}
#[cfg(test)]
mod tests {
    use super::{Flow, Kind, Node, State};
    fn sample() -> State {
        let mut doc = crate::model::demo();
        let slide = &mut doc.slides[1];
        slide.layout(|_| [50., 30.]);
        let sel = vec![slide.nodes[2].id];
        State { doc, i: 1, sel }
    }
    #[test]
    fn zero_padding_and_gap_at_half_scale() {
        let mut state = sample();
        let controls = state.grips(0.5);
        assert_eq!(controls.len(), 6);
        for g in &controls {
            assert!(g.hit(g.center[0], g.center[1]))
        }
        let n = state.node().unwrap();
        controls[2].apply(n, [-18., 0.], true, false);
        assert_eq!(n.pad, 20.);
        controls[0].apply(n, [13., 0.], false, true);
        assert_eq!(n.padding, Some([13., 20., 20., 20.]));
        controls[4].apply(n, [-100., 0.], false, false);
        assert_eq!(n.gap, 0.);
    }
    #[test]
    fn insertion_into_grid_keeps_subtree_and_accepts_empty_cell() {
        let mut state = sample();
        let n = state.node().unwrap();
        n.flow = Flow::Grid;
        n.columns = 2;
        let id = n.id;
        let s = state.slide_mut();
        s.layout(|_| [50., 30.]);
        let new = Node::new(Kind::Rectangle, [0., 0., 42., 50.], 0);
        let source = new.id;
        s.nodes.push(new);
        assert!(s.move_in_layout(source, 1100., 520.));
        assert_eq!(s.get(source).parent, Some(id));
        assert_eq!(s.nodes.last().unwrap().id, source);
        let first = s.nodes[3].id;
        assert!(s.move_in_layout(first, 900., 550.));
        assert_eq!(
            s.nodes
                .iter()
                .filter(|v| v.parent == Some(id))
                .last()
                .unwrap()
                .id,
            first
        );
        assert!(!s.move_in_layout(id, 900., 550.));
        state.doc.validate().unwrap();
    }
    #[test]
    fn row_to_column_reorder() {
        let mut state = sample();
        for flow in [Flow::Row, Flow::Column] {
            state.node().unwrap().flow = flow;
            let id = state.sel[0];
            let s = state.slide_mut();
            s.layout(|_| [50., 30.]);
            let first = s.nodes.iter().find(|n| n.parent == Some(id)).unwrap().id;
            assert!(s.move_in_layout(first, 1210., 560.));
            assert_eq!(
                s.nodes
                    .iter()
                    .filter(|n| n.parent == Some(id))
                    .last()
                    .unwrap()
                    .id,
                first
            );
            state.doc.validate().unwrap()
        }
    }
}
