impl Editor {
    fn icon_panel(&self, cx: &Cx) -> Div {
        use library::{LIB, PAGE};
        let b = self.ui.library.as_ref().unwrap();
        let start = b.index / PAGE * PAGE;
        let mut sets = col()
            .id("icon-sets")
            .overflow_y_scroll()
            .w(px(208.))
            .h_full()
            .p(px(8.))
            .border_r_1()
            .border_color(ink(0.08));
        for i in 0..=LIB.sets.len() {
            let id = i.checked_sub(1);
            let (name, count) = id.map_or(("All libraries", LIB.names.len()), |i| {
                let s = &LIB.sets[i];
                (s.title.as_str(), s.end - s.start)
            });
            let active = id == b.set;
            sets = sets.child(
                plate(active)
                    .id(("icon-set", i))
                    .h(px(32.))
                    .flex_shrink_0()
                    .justify_start()
                    .child(div().flex_1().truncate().child(name.to_owned()))
                    .child(sub(count.to_string()).text_size(px(11.)))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(b) = &mut a.ui.library {
                            b.set = id;
                            b.search();
                            cx.notify()
                        }
                    })),
            )
        }
        let mut grid = col()
            .p(px(12.))
            .w(px(472.))
            .h_full()
            .on_scroll_wheel(cx.listener(|a, e: &ScrollWheelEvent, _, cx| {
                if let Some(b) = &mut a.ui.library {
                    let d = -f32::from(e.delta.pixel_delta(px(32.)).y);
                    if b.scroll.signum() != d.signum() {
                        b.scroll = 0.;
                    }
                    b.scroll += d;
                    if b.scroll.abs() >= 64. {
                        let start = b.index / PAGE * PAGE;
                        let next =
                            start.saturating_add_signed(b.scroll.signum() as isize * PAGE as isize);
                        if next < b.results.len() {
                            b.index = next;
                            cx.notify()
                        }
                        b.scroll = 0.;
                    }
                }
            }));
        for line in b.results[start..(start + PAGE).min(b.results.len())].chunks(8) {
            let mut r = row();
            for &idx in line {
                let key = LIB.names[idx];
                let selected = b.results.get(b.index) == Some(&idx);
                let replace = b.replace;
                r = r.child(
                    div().size(px(56.)).p(px(3.)).child(
                        plate(selected)
                            .size_full()
                            .id(("icon-result", idx))
                            .border_1()
                            .border_color(if selected {
                                rgb(SELECTED).into()
                            } else {
                                ink(0.)
                            })
                            .child(library::glyph(key, 25., TEXT))
                            .tooltip(move |_, cx| cx.new(|_| Hint(key.into())).into())
                            .on_click(cx.listener(move |a, _, w, cx| {
                                a.run(Cmd::ChooseIcon(idx, replace), w, cx)
                            })),
                    ),
                )
            }
            grid = grid.child(r)
        }
        if b.results.is_empty() {
            grid = grid
                .items_center()
                .justify_center()
                .child(sub("No matching icons"))
        }
        let mut footer = row()
            .border_t_1()
            .border_color(ink(0.08))
            .h(px(54.))
            .px(px(16.))
            .gap(px(8.));
        if let Some(&idx) = b.results.get(b.index) {
            let s = &LIB.sets[LIB.sets.partition_point(|s| s.end <= idx)];
            let key = LIB.names[idx];
            footer = footer.child(library::glyph(key, 21., ACCENT)).child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(library::label(key)))
                    .child(sub(format!("{}   ·   {}", s.title, s.license)).truncate()),
            );
            for (dir, id) in [(-1, "chevron-up"), (1, "down")] {
                if dir > 0 {
                    footer = footer.child(sub(format!(
                        "{} / {}",
                        start / PAGE + 1,
                        b.results.len().div_ceil(PAGE)
                    )))
                }
                let enabled = if dir < 0 {
                    start > 0
                } else {
                    start + PAGE < b.results.len()
                };
                footer = footer.child(
                    plate(false)
                        .id(id)
                        .size(px(26.))
                        .child(icon(id))
                        .when(!enabled, |d| d.opacity(0.3))
                        .when(enabled, |d| {
                            d.on_click(cx.listener(move |a, _, _, cx| {
                                if let Some(b) = &mut a.ui.library {
                                    b.index = start.saturating_add_signed(dir * PAGE as isize);
                                    cx.notify()
                                }
                            }))
                        }),
                )
            }
            footer = footer.child(
                button(
                    cx,
                    "",
                    if b.replace { "Replace" } else { "Draw icon" },
                    Cmd::ChooseIcon(idx, b.replace),
                    true,
                )
                .bg(rgb(SELECTED))
                .px(px(14.)),
            )
        }
        let card = col()
            .occlude()
            .bg(rgb(0x222327))
            .border_1()
            .border_color(ink(0.15))
            .rounded(px(14.))
            .shadow_lg()
            .child(
                row()
                    .h(px(50.))
                    .px(px(16.))
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(ink(0.08))
                    .child(icon("search"))
                    .child(
                        row()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .when(b.query.is_empty(), |d| {
                                d.child(sub("Search icons by name or library"))
                            })
                            .when(!b.query.is_empty(), |d| {
                                d.child(div().truncate().child(b.query.clone()))
                                    .child(div().h(px(15.)).w(px(1.)).bg(rgb(ACCENT)))
                            }),
                    )
                    .child(space())
                    .child(keycap("esc").cursor_pointer().id("close-library").on_click(
                        cx.listener(|a, _, _, cx| {
                            a.ui.library = None;
                            cx.notify()
                        }),
                    )),
            )
            .child(row().h(px(360.)).child(sets).child(grid))
            .child(footer);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .size_full()
                    .occlude()
                    .bg(rgba(0x00000066))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|a, _, _, cx| {
                            a.ui.library = None;
                            cx.notify()
                        }),
                    ),
            )
            .child(entrance(card, "icon-panel".into(), self.ui.prefs.reduce))
    }
}
