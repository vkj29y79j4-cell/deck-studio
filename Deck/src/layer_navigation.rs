// The path lives in the footer, so it never covers the artwork.
impl Editor {
    fn layer_path(&self, cx: &Cx, cw: f32) -> Div {
        let mut path = row().min_w_0().gap(px(1.)).overflow_hidden();
        if self.s.sel.len() > 1 {
            return path.child(
                plate(false)
                    .id("reveal-many")
                    .gap(px(5.))
                    .px(px(4.))
                    .child(icon("layers").size(px(13.)).text_color(rgb(ACCENT)))
                    .child(format!("{} layers", self.s.sel.len()))
                    .tooltip(|_, cx| cx.new(|_| Hint("Show selection in Layers".into())).into())
                    .on_click(cx.listener(|a, _, w, cx| a.run(Cmd::Layers(true), w, cx))),
            );
        }
        let Some(n) = self.s.selected() else {
            return path;
        };
        let chain = self.s.slide().chain(n.id);
        let budget = (cw - if cw > 490. { 298. } else { 236. }).max(92.);
        let limit = ((budget / 106.).floor() as usize).clamp(1, 4);
        let start = chain.len().saturating_sub(limit);
        let label_w = ((budget - if start > 0 { 30. } else { 0. }) / (chain.len() - start) as f32
            - 44.)
            .clamp(28., 144.);
        if start > 0 {
            path = path.child(tool(cx, "up", Cmd::Parent));
        }
        for (i, &id) in chain.iter().enumerate().skip(start) {
            let node = self.s.slide().get(id);
            let leaf = id == n.id;
            let name = node.name().replace(['\n', '\r'], " ");
            let hint = if leaf {
                format!("Reveal {name} in Layers")
            } else {
                format!("Select {name}")
            };
            let text = cx
                .text_system()
                .line_wrapper(font(".SystemUIFont"), px(11.))
                .truncate_line(name.into(), px(label_w), "…", &mut vec![]);
            if i > start {
                path = path.child(icon("right").size(px(11.)).text_color(ink(0.36)))
            }
            path = path.child(
                plate(false)
                    .id(("path", i))
                    .px(px(4.))
                    .gap(px(4.))
                    .min_w_0()
                    .child(
                        icon(kind_icon(node.kind))
                            .size(px(12.))
                            .text_color(if leaf { rgb(ACCENT).into() } else { ink(0.6) }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(ink(if leaf { 0.96 } else { 0.7 }))
                            .child(text),
                    )
                    .tooltip(move |_, cx| cx.new(|_| Hint(hint.clone())).into())
                    .on_click(cx.listener(move |a, _, w, cx| {
                        a.run(
                            if leaf {
                                Cmd::Layers(true)
                            } else {
                                Cmd::Pick(id)
                            },
                            w,
                            cx,
                        )
                    })),
            );
        }
        path
    }
    fn layer_picker(
        &self,
        cx: &Cx,
        [mx, my]: [f32; 2],
        [width, height]: [f32; 2],
        world: [f32; 2],
    ) -> Div {
        let slide = self.s.slide();
        let layers: Vec<_> = slide.hits(world[0], world[1]).collect();
        let h = (layers.len() as f32 * 32. + 46.).min(334.);
        let x = if mx + 262. < width {
            mx + 10.
        } else {
            mx - 258.
        };
        let dismiss = || {
            cx.listener(|a, _: &MouseDownEvent, _, cx| {
                a.ui.menu = None;
                a.ui.tree.picking = false;
                a.ui.tree.hovered = None;
                cx.stop_propagation();
                cx.notify();
            })
        };
        at(0., 0.)
            .size_full()
            .occlude()
            .on_mouse_down(MouseButton::Left, dismiss())
            .on_mouse_down(MouseButton::Right, dismiss())
            .child(
                at(x.max(8.), my.clamp(8., height - h - 8.))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        col()
                            .p(px(6.))
                            .w(px(248.))
                            .h(px(h))
                            .rounded(px(12.))
                            .shadow_lg()
                            .bg(rgba(FLOAT))
                            .border_1()
                            .border_color(ink(0.14))
                            .child(
                                row()
                                    .h(px(32.))
                                    .px(px(8.))
                                    .gap(px(8.))
                                    .flex_shrink_0()
                                    .child(icon("layers"))
                                    .child(header("Select layer"))
                                    .child(space())
                                    .child(keycap("Esc")),
                            )
                            .child(
                                col()
                                    .id("under-cursor")
                                    .overflow_y_scroll()
                                    .min_h_0()
                                    .children(layers.into_iter().enumerate().map(|(i, id)| {
                                        let n = slide.get(id);
                                        let selected = self.s.sel.contains(&id);
                                        let parent = n.parent.map(|p| slide.get(p).name());
                                        plate(selected)
                                            .id(("candidate", i))
                                            .h(px(32.))
                                            .flex_shrink_0()
                                            .justify_start()
                                            .gap(px(8.))
                                            .text_size(px(12.))
                                            .child(icon(kind_icon(n.kind)))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .flex_1()
                                                    .child(n.name().replace(['\n', '\r'], " ")),
                                            )
                                            .when_some(parent, |d, p| {
                                                d.child(
                                                    sub(p)
                                                        .text_size(px(11.))
                                                        .max_w(px(70.))
                                                        .truncate(),
                                                )
                                            })
                                            .when(selected, |d| {
                                                d.child(icon("check").text_color(rgb(ACCENT)))
                                            })
                                            .on_hover(cx.listener(move |a, over: &bool, _, cx| {
                                                if *over {
                                                    a.ui.tree.hovered = Some(id);
                                                } else if a.ui.tree.hovered == Some(id) {
                                                    a.ui.tree.hovered = None;
                                                }
                                                cx.notify();
                                            }))
                                            .on_click(cx.listener(move |a, _, w, cx| {
                                                a.run(Cmd::Pick(id), w, cx)
                                            }))
                                    })),
                            ),
                    ),
            )
    }
}
