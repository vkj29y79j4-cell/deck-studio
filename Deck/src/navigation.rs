use super::*;

// Anchor is measured from the centre of the usable canvas, in window pixels.
fn anchored(zoom: f32, pan: [f32; 2], anchor: [f32; 2], ratio: f32, fit: f32) -> (f32, [f32; 2]) {
    let next = (zoom * ratio).clamp(zoom.min(0.25), zoom.max((4. / fit).max(5.)));
    let delta = next / zoom;
    (
        next,
        std::array::from_fn(|i| anchor[i] + (pan[i] - anchor[i]) * delta),
    )
}

impl Editor {
    pub fn zoom_at(&mut self, ratio: f32, anchor: [f32; 2], fit: f32) {
        (self.zoom, self.pan) = anchored(self.zoom, self.pan, anchor, ratio, fit);
    }
    pub fn viewport(&mut self, cmd: Cmd, w: &Window, cx: &mut Cx) {
        if self.drag.is_some() || self.ui.slide_grid || self.play {
            return;
        }
        let size = w.viewport_size();
        let cw = f32::from(size.width) - if self.hide { 0. } else { LEFT + RIGHT };
        let ch = f32::from(size.height) - self.canvas_top();
        let fit = slide_geometry(cw, ch, 1., [0.; 2]).0;
        self.ui.zoom_menu = false;
        self.ui.palette = None;
        self.ui.menu = None;
        self.ui.slide_menu = None;
        self.ui.hot_grip = None;
        self.ui.edge_cursor = None;
        let from = (self.zoom, self.pan);
        if let Some(c) = self.ui.camera.take() {
            (self.zoom, self.pan) = c.goal;
        }
        match cmd {
            Cmd::Fit => {
                self.zoom = 1.;
                self.pan = [0.; 2];
            }
            Cmd::Zoom(factor) => self.zoom_at(factor, [0.; 2], fit),
            Cmd::Scale(percent) => {
                self.zoom_at(percent as f32 / (100. * fit * self.zoom), [0.; 2], fit)
            }
            Cmd::FocusSelection => {
                if let Some([xs, ys]) = snap::bounds(self.s.slide(), &self.s.sel) {
                    let z = ((cw - 80.) / (xs[2] - xs[0]).max(1.))
                        .min((ch - TOOL_AREA - 80.) / (ys[2] - ys[0]).max(1.))
                        .min(2.);
                    self.zoom = (z / fit).max(0.01);
                    self.pan = [(640. - xs[1]) * z, (360. - ys[1]) * z];
                }
            }
            _ => unreachable!(),
        }
        let goal = (self.zoom, self.pan);
        if !self.ui.prefs.reduce && goal != from {
            self.ui.camera = Some(motion::Camera {
                from,
                goal,
                start: std::time::Instant::now(),
            });
            (self.zoom, self.pan) = from;
        }
        cx.notify();
    }
}
impl Slide {
    pub fn movable_roots(&self, selected: &[Id]) -> Vec<Id> {
        selected
            .iter()
            .copied()
            .filter(|&id| {
                let node = self.get(id);
                if node.parent.is_some_and(|p| self.get(p).flow != Flow::Free) {
                    return false;
                }
                let mut current = Some(id);
                while let Some(p) = current {
                    let n = self.get(p);
                    if n.locked || n.hidden || (p != id && selected.contains(&p)) {
                        return false;
                    }
                    current = n.parent;
                }
                true
            })
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::anchored;
    use crate::model::{Flow, Kind, Node, demo};
    #[test]
    fn pointer_does_not_drift_when_zoom_hits_limit() {
        let cursor = [-241., 180.];
        let pan = [40., -50.];
        for f in [0.001, 0.8, 1.25, 500.] {
            let (z, p) = anchored(1., pan, cursor, f, 0.5);
            for i in 0..2 {
                assert!(((cursor[i] - p[i]) / z - (cursor[i] - pan[i])).abs() < 0.001);
            }
            assert!((0.25..=8.).contains(&z));
        }
    }
    #[test]
    fn movement_respects_ancestry_and_auto_layout() {
        let mut s = demo().slides.remove(0);
        let a = Node::new(Kind::Frame, [0., 0., 300., 300.], 0);
        let mut b = a.clone();
        b.id = uuid::Uuid::new_v4();
        b.parent = Some(a.id);
        let mut c = Node::new(Kind::Rectangle, [0., 0., 20., 20.], 0);
        c.parent = Some(b.id);
        let mut d = c.clone();
        d.id = uuid::Uuid::new_v4();
        d.parent = None;
        let ids = [a.id, c.id, d.id];
        s.nodes = vec![a, b, c, d];
        assert_eq!(s.movable_roots(&ids), vec![ids[0], ids[2]]);
        s.nodes[1].flow = Flow::Row;
        assert_eq!(s.movable_roots(&ids[1..]), vec![ids[2]]);
    }
}

impl Slide {
    pub fn align_selection(&mut self, ids: &[Id], direction: usize) {
        let roots = self.movable_roots(ids);
        if roots.len() < 2 {
            return;
        }
        let Some(bounds) = snap::bounds(self, &roots) else {
            return;
        };
        let axis = direction / 3;
        let index = direction % 3;
        let target = bounds[axis][index];
        for id in roots {
            let b = self.visible_bounds(self.get(id));
            let delta = target - b[axis] - index as f32 * 0.5 * b[axis + 2];
            if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                n.rect[axis] += delta;
            }
        }
    }

    pub fn nudge_layout(&mut self, id: Id, axis: usize, forward: bool) {
        let Some(p) = self.get(id).parent else {
            return;
        };
        let parent = self.get(p);
        let step = match (parent.flow, axis) {
            (Flow::Row, 0) | (Flow::Column, 1) | (Flow::Grid, 0) => 1,
            (Flow::Grid, 1) => parent.columns.max(1) as usize,
            _ => return,
        };
        let siblings: Vec<_> = self
            .nodes
            .iter()
            .filter(|n| n.parent == Some(p) && !n.hidden)
            .map(|n| n.id)
            .collect();
        let Some(i) = siblings.iter().position(|&s| s == id) else {
            return;
        };
        let j = if forward {
            i + step
        } else {
            let Some(j) = i.checked_sub(step) else {
                return;
            };
            j
        };
        if j >= siblings.len() || self.blocked(siblings[j], true) {
            return;
        }
        if parent.flow == Flow::Grid
            && axis == 0
            && i / parent.columns.max(1) as usize != j / parent.columns.max(1) as usize
        {
            return;
        }
        // Tree order is front-to-back; its "above" drop inserts after the sibling.
        self.drop_layer_with_notice(id, (siblings[j], if forward { -1 } else { 1 }));
    }
}

#[cfg(test)]
mod selection_tests {
    use crate::model::{Kind, Node, demo};
    #[test]
    fn stack_respects_visibility_and_shape() {
        let mut s = demo().slides.remove(0);
        let a = Node::new(Kind::Rectangle, [0., 0., 200., 200.], 0);
        let b = Node::new(Kind::Ellipse, [0., 0., 200., 200.], 0);
        let ids = [b.id, a.id];
        s.nodes = vec![a, b];
        assert_eq!(s.hits(100., 100.).collect::<Vec<_>>(), ids);
        assert_eq!(s.hit(1., 1.), Some(ids[1]));
        s.nodes[1].locked = true;
        assert_eq!(s.hit(100., 100.), Some(ids[1]));
        s.nodes[0].hidden = true;
        assert_eq!(s.hit(100., 100.), None);
    }
    #[test]
    fn align_to_bounds_preserves_size() {
        let mut s = demo().slides.remove(0);
        let a = Node::new(Kind::Rectangle, [100., 40., 120., 40.], 0);
        let b = Node::new(Kind::Rectangle, [400., 80., 60., 60.], 0);
        let ids = [a.id, b.id];
        s.nodes = vec![a, b];
        s.align_selection(&ids, 1);
        assert_eq!(s.nodes[0].rect, [220., 40., 120., 40.]);
        assert_eq!(s.nodes[1].rect, [250., 80., 60., 60.]);
    }
}
