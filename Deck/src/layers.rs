use super::*;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
#[derive(Default)]
pub struct Tree {
    pub scroll: ScrollHandle,
    pub revealed: Option<Id>,
    pub picking: bool,
    pub hovered: Option<Id>,
    pub rename: Option<(Id, String, bool)>,
    pub target: Option<(Id, i8)>,
    pub bounds: Rc<RefCell<HashMap<Id, Bounds<Pixels>>>>,
}
impl Tree {
    pub fn locate(&self, s: &Slide, source: Id, x: f32, y: f32) -> Option<(Id, i8)> {
        if !(0. ..LEFT).contains(&x) || y < TITLE + PANEL {
            return None;
        }
        let rows = self.bounds.borrow();
        let (&id, b) = rows
            .iter()
            .find(|(_, b)| y >= f32::from(b.top()) && y < f32::from(b.bottom()) + 2.)?;
        if id == Id::nil() {
            return Some((id, 0));
        }
        if s.chain(id).contains(&source) {
            return None;
        }
        let f = (y - f32::from(b.top())) / f32::from(b.size.height);
        let zone = if s.get(id).kind == Kind::Frame && (0.23..0.77).contains(&f) {
            0
        } else if f < 0.5 {
            -1
        } else {
            1
        };
        let dest = if zone == 0 {
            Some(id)
        } else {
            s.get(id).parent
        };
        if dest.is_some_and(|p| s.blocked(p, true)) {
            None
        } else {
            Some((id, zone))
        }
    }
}
impl Slide {
    pub fn ungroup_frame(&mut self, id: Id) -> Vec<Id> {
        if !self.nodes.iter().any(|n| n.parent == Some(id)) {
            return Vec::new();
        }
        let frame = self.get(id);
        let [x, y, ..] = frame.rect;
        let (parent, opacity) = (frame.parent, frame.opacity);
        let free_parent = parent.filter(|&p| self.get(p).flow != Flow::Free);
        let mut children = Vec::new();
        for node in &mut self.nodes {
            if free_parent == Some(node.id) {
                // Keep the laid-out positions when removing a slot from an auto layout.
                node.flow = Flow::Free;
                for mode in &mut node.modes {
                    if *mode == Mode::Hug {
                        *mode = Mode::Fixed;
                    }
                }
            }
            let promoted = node.parent == Some(id);
            if promoted || free_parent.is_some_and(|p| node.parent == Some(p)) {
                for mode in &mut node.modes {
                    if *mode == Mode::Fill {
                        *mode = Mode::Fixed;
                    }
                }
            }
            if promoted {
                node.parent = parent;
                node.rect[0] += x;
                node.rect[1] += y;
                node.opacity *= opacity;
                children.push(node.id);
            }
        }
        self.nodes.retain(|node| node.id != id);
        children
    }

    // The layer panel shows the frontmost sibling first. A central drop nests
    // into a frame, while the top/bottom edges set the sibling draw order.
    pub fn drop_layer(&mut self, source: Id, target: (Id, i8)) -> bool {
        self.drop_layer_with_notice(source, target).is_some()
    }
    pub fn drop_layer_with_notice(
        &mut self,
        source: Id,
        (id, zone): (Id, i8),
    ) -> Option<Option<String>> {
        if id == source || self.blocked(source, true) {
            return None;
        }
        let parent = if id == Id::nil() {
            None
        } else if zone == 0 {
            if self.get(id).kind != Kind::Frame {
                return None;
            }
            Some(id)
        } else {
            self.get(id).parent
        };
        if parent.is_some_and(|p| self.chain(p).contains(&source) || self.blocked(p, true)) {
            return None;
        }
        let n = self.get(source);
        let world = self.world(n);
        let changed = n.parent != parent;
        let origin = parent
            .map(|p| self.world(self.get(p)))
            .unwrap_or(self.content());
        let dest_meta = parent.map(|p| {
            let pf = self.get(p);
            (pf.flow, pf.modes)
        });
        let branch = self.descendants(&[source]);
        let anchor = if id != Id::nil() {
            self.descendants(&[id])
        } else {
            vec![]
        };
        let mut moving = Vec::new();
        self.nodes.retain(|n| {
            if branch.contains(&n.id) {
                moving.push(n.clone());
                false
            } else {
                true
            }
        });
        let at = if id == Id::nil() {
            self.nodes.len()
        } else if zone > 0 {
            self.nodes.iter().position(|v| v.id == id).unwrap()
        } else {
            self.nodes
                .iter()
                .rposition(|v| anchor.contains(&v.id))
                .unwrap()
                + 1
        };
        let mut converted = vec![];
        let root = &mut moving[0];
        root.parent = parent;
        if changed {
            root.rect[0] = world[0] - origin[0];
            root.rect[1] = world[1] - origin[1];
            for axis in 0..2 {
                if root.modes[axis] == Mode::Fill
                    && dest_meta
                        .is_some_and(|(flow, modes)| flow != Flow::Free && modes[axis] == Mode::Hug)
                {
                    root.modes[axis] = Mode::Fixed;
                    converted.push(["Width", "Height"][axis]);
                }
            }
        }
        self.nodes.splice(at..at, moving);
        let notice = (!converted.is_empty())
            .then(|| format!("{} → Fixed (Hug parent)", converted.join(" & ")));
        Some(notice)
    }
}
impl Editor {
    pub fn rename_key(&mut self, k: &Keystroke, cx: &mut Cx) {
        let (id, mut name, mut all) = self.ui.tree.rename.take().unwrap();
        cx.notify();
        match k.key.as_str() {
            "escape" => return,
            "enter" | "tab" => {
                let old = self.s.clone();
                if let Some(n) = self.s.node()
                    && n.id == id
                {
                    n.label = name.trim().to_owned()
                }
                if old.doc != self.s.doc {
                    self.record(old)
                }
                return;
            }
            "a" if k.modifiers.platform => all = true,
            "backspace" | "delete" => {
                if all {
                    name.clear()
                } else {
                    name.pop();
                }
                all = false
            }
            _ => {
                if let Some(t) = crate::blocks::typed(k, cx) {
                    if all {
                        name.clear()
                    }
                    all = false;
                    name.push_str(&t);
                    name = name.chars().filter(|c| !c.is_control()).take(96).collect()
                }
            }
        }
        self.ui.tree.rename = Some((id, name, all))
    }
}
#[cfg(test)]
mod tests {
    use super::model::*;

    #[test]
    fn ungroup_preserves_world_geometry_and_draw_order() {
        for parent_flow in [None, Some(Flow::Free), Some(Flow::Column), Some(Flow::Grid)] {
            let mut d = demo();
            let s = &mut d.slides[0];
            s.inset = [12.; 4];
            s.nodes.clear();
            let parent = parent_flow.map(|flow| {
                let mut n = Node::new(Kind::Frame, [50., 70., 700., 500.], INK);
                n.flow = flow;
                let id = n.id;
                s.nodes.push(n);
                id
            });
            let mut behind = Node::new(Kind::Rectangle, [10., 10., 36., 36.], RED);
            behind.parent = parent;
            let mut frame = Node::new(Kind::Frame, [80., 60., 250., 120.], 0);
            frame.parent = parent;
            frame.opacity = 0.5;
            frame.flow = Flow::Row;
            let mut branch = Node::new(Kind::Frame, [20., 50., 60., 60.], 0);
            branch.parent = Some(frame.id);
            branch.modes[0] = Mode::Fill;
            let mut leaf = Node::new(Kind::Rectangle, [12., 15., 20., 20.], RED);
            leaf.parent = Some(branch.id);
            let mut child = Node::new(Kind::Rectangle, [20., 50., 60., 60.], RED);
            child.parent = Some(frame.id);
            let mut front = Node::new(Kind::Rectangle, [10., 10., 36., 36.], RED);
            front.parent = parent;
            let (frame_id, branch_id, leaf_id, child_id) = (frame.id, branch.id, leaf.id, child.id);
            s.nodes.extend([behind, frame, branch, leaf, child, front]);
            s.layout(|_| [10., 10.]);
            let before: Vec<_> = s
                .nodes
                .iter()
                .filter(|n| n.id != frame_id)
                .map(|n| (n.id, s.world(n), s.alpha(n)))
                .collect();
            assert_eq!(s.ungroup_frame(frame_id), vec![branch_id, child_id]);
            s.layout(|_| [10., 10.]);
            let after: Vec<_> = s
                .nodes
                .iter()
                .map(|n| (n.id, s.world(n), s.alpha(n)))
                .collect();
            assert_eq!(before, after, "parent flow: {parent_flow:?}");
            assert_eq!(s.get(branch_id).parent, parent);
            assert_eq!(s.get(child_id).parent, parent);
            assert_eq!(s.get(leaf_id).parent, Some(branch_id));
            d.validate().unwrap();
        }
    }

    #[test]
    fn reparent_preserves_position_and_order() {
        let mut s = demo().slides.remove(0);
        s.inset = [20.; 4];
        let f = Node::new(Kind::Frame, [140., 80., 420., 340.], 0);
        let frame = f.id;
        let e = Node::new(Kind::Ellipse, [200., 130., 80., 80.], RED);
        let id = e.id;
        s.nodes.extend([f, e]);
        let r = s.world(s.get(id));
        assert!(s.drop_layer(id, (frame, 0)));
        assert_eq!(s.get(id).parent, Some(frame));
        assert_eq!(s.world(s.get(id)), r);
        assert!(!s.drop_layer(frame, (id, 1)));
        assert!(s.drop_layer(id, (frame, 1)));
        assert_eq!(s.world(s.get(id)), r);
        assert_eq!(s.nodes.last().unwrap().id, frame);
        assert!(s.drop_layer(id, (frame, -1)));
        assert_eq!(s.nodes.last().unwrap().id, id);
    }
    #[test]
    fn cycle_lock_and_auto() {
        let mut s = demo().slides.remove(1);
        let id = s.nodes[2].id;
        let first = s.nodes[3].id;
        let last = s.nodes[7].id;
        assert!(!s.drop_layer(id, (first, -1)));
        s.nodes[2].locked = true;
        assert!(!s.drop_layer(first, (last, -1)));
        s.nodes[2].locked = false;
        assert!(s.drop_layer(first, (last, -1)));
        s.layout(|_| [60., 20.]);
        assert!(s.get(first).rect[0] > s.get(last).rect[0]);
    }
    #[test]
    fn reparent_keeps_fill_in_fixed_row_and_grid_and_warns_for_hug() {
        let mut s = demo().slides.remove(1);
        s.layout(|_| [60., 20.]);
        let card = s.nodes[3].id;
        assert_eq!(s.get(card).modes, [Mode::Fill, Mode::Fill]);

        // Compatible Fixed Row B
        let mut row_b = Node::new(Kind::Frame, [50., 400., 600., 200.], 0);
        row_b.flow = Flow::Row;
        row_b.modes = [Mode::Fixed, Mode::Fixed];
        let row_b_id = row_b.id;
        let sibling = Node::new(Kind::Rectangle, [0., 0., 120., 100.], RED);
        let mut sib = sibling;
        sib.parent = Some(row_b_id);
        let sib_id = sib.id;
        s.nodes.extend([row_b, sib]);

        let notice = s.drop_layer_with_notice(card, (row_b_id, 0)).unwrap();
        assert!(notice.is_none(), "expected Fill preserved, got {notice:?}");
        assert_eq!(s.get(card).modes, [Mode::Fill, Mode::Fill]);
        s.layout(|_| [60., 20.]);
        // Row B width 600 - pad 48 - gap 16 - sibling 120 = 416
        assert!((s.get(card).rect[2] - 416.).abs() < 0.01);
        assert!(s.world(s.get(card))[0] >= s.world(s.get(sib_id))[0] + 120.);

        // Compatible Grid C (Fixed)
        let mut grid_c = Node::new(Kind::Frame, [700., 400., 400., 200.], 0);
        grid_c.flow = Flow::Grid;
        grid_c.modes = [Mode::Fixed, Mode::Fixed];
        let grid_c_id = grid_c.id;
        s.nodes.push(grid_c);
        let notice = s.drop_layer_with_notice(card, (grid_c_id, 0)).unwrap();
        assert!(notice.is_none());
        assert_eq!(s.get(card).modes, [Mode::Fill, Mode::Fill]);

        // Incompatible Hug Row D -> converts to Fixed with notice
        let mut hug_d = Node::new(Kind::Frame, [50., 50., 300., 100.], 0);
        hug_d.flow = Flow::Row;
        hug_d.modes = [Mode::Hug, Mode::Fixed];
        let hug_d_id = hug_d.id;
        s.nodes.push(hug_d);
        let notice = s.drop_layer_with_notice(card, (hug_d_id, 0)).unwrap();
        assert_eq!(s.get(card).modes, [Mode::Fixed, Mode::Fill]);
        assert!(notice.unwrap().contains("Hug parent"));
    }
}
