fn credit_link(c: &photos::Credit) -> Stateful<Div> {
    let url = c.foreign_landing_url.clone();
    let author = c.creator.as_deref().unwrap_or("Openverse");
    row()
        .id("photo-credit")
        .gap(px(5.))
        .cursor_pointer()
        .text_color(rgb(MUTED))
        .text_size(px(11.))
        .hover(|s| s.text_color(rgb(ACCENT)))
        .child(div().truncate().child(format!("CC0   ·   {author}")))
        .child(icon("move-up-right").size(px(12.)))
        .on_click(move |_, _, cx| {
            if url.starts_with("https://") {
                cx.open_url(&url)
            }
        })
}
impl Editor {
    fn photo_panel(&self, cx: &Cx) -> Div {
        let b = self.ui.photos.as_ref().unwrap();
        let mut categories = row().gap(px(4.));
        for (i, t) in [
            "Featured", "Nature", "City", "People", "Office", "Space", "Abstract",
        ]
        .into_iter()
        .enumerate()
        {
            let term = if i == 0 {
                String::new()
            } else {
                t.to_lowercase()
            };
            categories = categories.child(
                plate(term == b.term)
                    .id(("photo-category", i))
                    .child(t)
                    .on_click(cx.listener(move |a, _, _, cx| a.lookup(term.clone(), 1, cx))),
            )
        }
        categories = categories.child(space()).child(sub("Openverse  ·  CC0"));
        let mut grid = col().gap(px(8.)).h(px(252.));
        for (j, chunk) in b.items.chunks(4).enumerate() {
            let mut line = row().gap(px(8.));
            for (k, item) in chunk.iter().enumerate() {
                let i = j * 4 + k;
                line = line.child(
                    div()
                        .id(("photo-result", i))
                        .cursor_pointer()
                        .border_2()
                        .rounded(px(10.))
                        .border_color(if i == b.index {
                            rgb(SELECTED).into()
                        } else {
                            ink(0.)
                        })
                        .hover(|s| s.border_color(rgb(ACCENT)))
                        .p(px(2.))
                        .child(
                            div()
                                .w(px(150.))
                                .h(px(114.))
                                .rounded(px(6.))
                                .overflow_hidden()
                                .bg(rgba(FIELD))
                                .child(
                                    img(item.preview.clone())
                                        .rounded(px(6.))
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                                if let Some(b) = &mut a.ui.photos {
                                    b.index = i;
                                    cx.notify();
                                    if e.click_count >= 2 {
                                        a.choose_photo(cx)
                                    }
                                }
                            }),
                        ),
                )
            }
            grid = grid.child(line)
        }
        if b.items.is_empty() {
            grid = grid.justify_center().items_center().child(sub(if b.busy {
                "Searching Openverse…".to_string()
            } else if b.error.is_empty() {
                "No photos found. Try a different keyword.".to_string()
            } else {
                b.error.clone()
            }))
        }
        let mut foot = row().h(px(46.)).gap(px(6.));
        if let Some(photo) = b.items.get(b.index) {
            foot = foot.child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().truncate().child(photo.title()))
                    .child(credit_link(&photo.credit)),
            )
        } else {
            foot = foot.child(space())
        }
        if b.busy {
            foot = foot.child(sub("Loading…"))
        }
        if b.pages > 1 || b.page > 1 {
            for (id, delta) in [("chevron-up", -1), ("down", 1)] {
                if delta > 0 {
                    foot = foot.child(sub(format!("{} / {}", b.page, b.pages)))
                }
                let page = b.page.saturating_add_signed(delta);
                let enabled = page >= 1 && page <= b.pages && !b.busy;
                foot = foot.child(
                    plate(false)
                        .id(id)
                        .size(px(26.))
                        .child(icon(id))
                        .when(!enabled, |d| d.opacity(0.3))
                        .when(enabled, |d| {
                            d.on_click(cx.listener(move |a, _, _, cx| {
                                if let Some(b) = &a.ui.photos {
                                    a.lookup(b.term.clone(), page, cx)
                                }
                            }))
                        }),
                )
            }
        }
        if !b.items.is_empty() {
            foot = foot.child(
                plate(true)
                    .id("use-photo")
                    .ml(px(6.))
                    .h(px(30.))
                    .px(px(14.))
                    .bg(rgb(SELECTED))
                    .child(if b.fill { "Apply photo" } else { "Place photo" })
                    .on_click(cx.listener(|a, _, _, cx| a.choose_photo(cx))),
            )
        }
        let card = col()
            .occlude()
            .w(px(690.))
            .p(px(16.))
            .gap(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(ink(0.15))
            .bg(rgb(0x222327))
            .shadow_lg()
            .child(
                row()
                    .gap(px(10.))
                    .h(px(34.))
                    .child(icon("search"))
                    .child(
                        row()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .when(b.query.is_empty(), |d| d.child(sub("Search stock photos")))
                            .when(!b.query.is_empty(), |d| {
                                d.child(div().truncate().child(b.query.clone()))
                                    .child(div().w(px(1.)).h(px(15.)).bg(rgb(ACCENT)))
                            }),
                    )
                    .child(
                        plate(true)
                            .id("photo-search")
                            .child("Search")
                            .child(keycap("↵"))
                            .on_click(cx.listener(|a, _, _, cx| {
                                if let Some(b) = &a.ui.photos {
                                    a.lookup(b.query.clone(), 1, cx)
                                }
                            })),
                    )
                    .child(
                        plate(false)
                            .id("close-photo")
                            .size(px(26.))
                            .child(icon("x"))
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.ui.photos = None;
                                cx.notify()
                            })),
                    ),
            )
            .child(categories)
            .child(grid)
            .child(div().h(px(1.)).bg(ink(0.09)))
            .child(foot);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .items_center()
            .child(
                div()
                    .absolute()
                    .size_full()
                    .occlude()
                    .bg(rgba(0x00000066))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|a, _, _, cx| {
                            a.ui.photos = None;
                            cx.notify()
                        }),
                    ),
            )
            .child(entrance(card, "photos".into(), self.ui.prefs.reduce))
    }
}
