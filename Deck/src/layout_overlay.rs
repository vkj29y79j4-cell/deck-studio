impl Editor {
    fn active_grip(&self) -> Option<spacing::Grip> {
        match self.drag {
            Some((Drag::Spacing(g), ..)) => Some(g),
            None => self.ui.hot_grip,
            _ => None,
        }
    }
    fn spacing_overlay(&self, mut sheet: Div, z: f32) -> Div {
        if self.editing
            || self.ui.space_pan
            || self.ui.hand
            || self.ui.tool.is_some()
            || !matches!(self.drag, None | Some((Drag::Spacing(_), ..)))
        {
            return sheet;
        }
        let active = self.active_grip();
        let mut badge = None;
        for g in self.s.grips(z) {
            let [x, y] = g.center;
            let on = active.is_some_and(|a| {
                a.side == g.side
                    || a.side >= 4 && g.side >= 4
                    || a.side < 4 && g.side < 4 && self.s.selected().unwrap().padding.is_none()
            });
            if on {
                let [l, t, w, h] = g.band;
                sheet = sheet.child(
                    at(l, t)
                        .w(px(w.max(1.)))
                        .h(px(h.max(1.)))
                        .bg(rgba((SPACING << 8) | 46)),
                );
                if let Some(a) = active.filter(|a| a.side == g.side) {
                    let dist = (a.center[0] - x).hypot(a.center[1] - y);
                    if badge.is_none_or(|(d, _, _, _)| dist < d) {
                        badge = Some((dist, x, y, g))
                    }
                }
            }
            let (w, h) = if g.side % 2 == 0 {
                (5., 18.)
            } else {
                (18., 5.)
            };
            sheet = sheet.child(
                at(x - w / 2., y - h / 2.)
                    .w(px(w))
                    .h(px(h))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(white())
                    .bg(rgb(SPACING))
                    .opacity(if on { 1. } else { 0.85 }),
            );
        }
        if let Some((_, x, y, g)) = badge {
            let name = if g.side >= 4 {
                "Gap"
            } else if self.s.selected().unwrap().padding.is_none() {
                "Padding"
            } else {
                ["Left", "Top", "Right", "Bottom"][g.side]
            };
            sheet = sheet.child(
                at(
                    if g.side == 2 { x - 82. } else { x + 12. },
                    if g.side == 1 { y + 12. } else { y - 32. },
                )
                .rounded(px(6.))
                .bg(rgb(0x282930))
                .text_color(white())
                .text_size(px(11.))
                .px(px(8.))
                .py(px(4.))
                .shadow_md()
                .child(format!("{name}  {:.0}", g.value)),
            );
        }
        sheet
    }
    fn drop_marker(&self, mut sheet: Div, z: f32) -> Div {
        let s = self.s.slide();
        if let Some(n) = self.s.selected()
            && let Some(p) = n.parent
        {
            let f = s.get(p);
            let [x, y, w, h] = s.world(n).map(|v| v * z);
            let [a, b, c, d] = s.world(f).map(|v| v * z);
            let kids: Vec<_> = s
                .nodes
                .iter()
                .filter(|v| v.parent == Some(p) && !v.hidden)
                .collect();
            let pos = kids.iter().position(|k| k.id == n.id).unwrap_or(0) + 1;
            let line = if f.flow == Flow::Column {
                at(x, y - 2.).w(px(w)).h(px(4.))
            } else {
                at(x - 2., y).w(px(4.)).h(px(h))
            };
            sheet = sheet
                .child(
                    at(a, b)
                        .w(px(c))
                        .h(px(d))
                        .border_1()
                        .border_color(rgb(ACCENT)),
                )
                .child(
                    at(x, y)
                        .w(px(w))
                        .h(px(h))
                        .bg(rgba((SELECTED << 8) | 44))
                        .border_2()
                        .border_color(rgb(SELECTED)),
                )
                .child(line.rounded(px(2.)).bg(rgb(SELECTED)))
                .child(
                    at(x, y - 26.)
                        .rounded(px(5.))
                        .bg(rgb(if self.ui.drop_notice.is_some() {
                            0xd97706
                        } else {
                            SELECTED
                        }))
                        .text_color(white())
                        .text_size(px(11.))
                        .px(px(7.))
                        .py(px(3.))
                        .child(if let Some(note) = &self.ui.drop_notice {
                            format!("{pos} / {}  ·  {note}", kids.len())
                        } else {
                            format!("{pos} / {}", kids.len())
                        }),
                );
        }
        sheet
    }
}
