impl Editor {
    fn pro_grid(&self, cx: &Cx) -> Div {
        use Cmd::*;
        let grid = self.s.doc.grid;
        let visible = self.ui.columns;
        let mut block = section().child(
            header("Layout grid")
                .gap(px(6.))
                .child(space())
                .child(sub("Deck"))
                .child(button(
                    cx,
                    if visible { "eye" } else { "eye-off" },
                    "",
                    Columns,
                    visible,
                )),
        );
        if visible {
            for (key, name, values, current) in [
                ("deck-columns", "Columns", &[4u8, 6, 8, 12][..], grid.count),
                (
                    "deck-gutter",
                    "Gutter",
                    &[0u8, 8, 16, 24, 32][..],
                    grid.gutter,
                ),
            ] {
                let active = values
                    .iter()
                    .position(|v| *v == current)
                    .unwrap_or_default();
                block =
                    block
                        .child(sub(name))
                        .child(self.sliding(key, active, values.len()).children(
                            values.iter().map(|&v| {
                                let cmd = if name == "Columns" {
                                    SetColumns(v)
                                } else {
                                    SetGutter(v)
                                };
                                button(cx, "", "", cmd, false)
                                    .flex_1()
                                    .px_0()
                                    .child(v.to_string())
                            }),
                        ));
            }
        }
        block
    }
    fn finder_overlay(&self, cx: &Cx, h: f32) -> Div {
        let f = self.ui.finder.as_ref().unwrap();
        let checking = f.audit.is_some();
        let rows = (((h - 260.) / 48.).floor() as usize).clamp(2, 8);
        let start = f.active.saturating_sub(rows - 1);
        let field = |index: usize, value: &str, hint: &str| {
            let focus = f.field == index;
            let shown = if value.is_empty() {
                hint.to_string()
            } else if focus && !f.select_all {
                format!("{value}│")
            } else {
                value.to_string()
            };
            row()
                .id(("find-field", index))
                .h(px(34.))
                .px(px(10.))
                .flex_1()
                .min_w_0()
                .bg(if focus && f.select_all {
                    rgba(0x3277cf66).into()
                } else {
                    ink(0.045)
                })
                .rounded(px(8.))
                .border_1()
                .border_color(if focus { rgb(ACCENT).into() } else { ink(0.08) })
                .cursor_text()
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_color(ink(if value.is_empty() { 0.55 } else { 1. }))
                        .child(shown),
                )
                .on_click(cx.listener(move |a, _, _, cx| {
                    if let Some(f) = a.ui.finder.as_mut() {
                        f.field = index;
                        f.select_all = false;
                        f.confirm = false;
                        cx.notify();
                    }
                }))
        };
        let mut body = col()
            .occlude()
            .w(px(534.))
            .rounded(px(15.))
            .bg(rgb(0x222225))
            .shadow_lg()
            .border_1()
            .border_color(ink(0.15))
            .child(
                row()
                    .px(px(16.))
                    .h(px(46.))
                    .gap(px(9.))
                    .child(icon(if checking { "check" } else { "search" }))
                    .child(div().font_weight(FontWeight::MEDIUM).child(if checking {
                        "Slide check"
                    } else {
                        "Find in deck"
                    }))
                    .child(sub(if checking {
                        format!("{} slides  ·  {} to review", f.pages, f.hits.len())
                    } else {
                        format!("{} results", f.hits.len())
                    }))
                    .child(space())
                    .when(checking, |d| {
                        d.child(plate(false).id("back-to-export").child("Export…").on_click(
                            cx.listener(|a, _, w, cx| {
                                let selection =
                                    a.ui.finder.as_ref().and_then(|f| f.audit).unwrap_or(false);
                                a.run(Cmd::ExportMenu, w, cx);
                                if let Some(p) = a.ui.palette.as_mut() {
                                    p.selection = selection;
                                }
                            }),
                        ))
                    })
                    .when(!checking, |d| {
                        d.child(
                            plate(f.replace)
                                .id("find-replace")
                                .child("Replace")
                                .on_click(cx.listener(|a, _, _, cx| {
                                    if let Some(f) = a.ui.finder.as_mut() {
                                        f.replace = !f.replace;
                                        f.field = 0;
                                        f.confirm = false;
                                        f.select_all = false;
                                        cx.notify()
                                    }
                                })),
                        )
                    })
                    .child(keycap("Esc")),
            )
            .when(!checking, |d| {
                d.child(
                    row()
                        .px(px(14.))
                        .gap(px(8.))
                        .child(field(0, &f.query, "Text, layer name or #slide"))
                        .when(f.replace, |d| {
                            d.child(field(1, &f.replacement, "Replace with…"))
                        }),
                )
            });
        let mut list = col().p(px(8.)).gap(px(2.));
        let pattern = if !checking && !f.query.is_empty() {
            regex::RegexBuilder::new(&regex::escape(&f.query))
                .case_insensitive(true)
                .build()
                .ok()
        } else {
            None
        };
        for (i, hit) in f.hits.iter().enumerate().skip(start).take(rows) {
            let slide = &self.s.doc.slides[hit.page];
            let meta = if checking {
                hit.kind.to_string()
            } else if slide.hidden {
                "Hidden".to_string()
            } else if hit.locked {
                "Locked".to_string()
            } else if f.replace && !hit.ranges.is_empty() {
                format!("{} ×", hit.ranges.len())
            } else {
                hit.kind.into()
            };
            let highlights = pattern
                .iter()
                .flat_map(|re| re.find_iter(&hit.label))
                .map(|m| {
                    (
                        m.range(),
                        HighlightStyle {
                            color: Some(rgb(0x91bfff).into()),
                            ..Default::default()
                        },
                    )
                })
                .collect::<Vec<_>>();
            list =
                list.child(
                    row()
                        .id(("find-result", i))
                        .h(px(46.))
                        .px(px(8.))
                        .gap(px(10.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .when(i == f.active, |d| d.bg(ink(0.105)))
                        .hover(|s| s.bg(ink(0.075)))
                        .child(sub(format!("{:02}", hit.page + 1)).w(px(26.)))
                        .child(
                            div()
                                .overflow_hidden()
                                .rounded(px(4.))
                                .flex_shrink_0()
                                .child(self.paint_slide(slide, 0.045, false, true)),
                        )
                        .child(
                            div().flex_1().min_w_0().truncate().child(
                                StyledText::new(hit.label.clone()).with_highlights(highlights),
                            ),
                        )
                        .child(sub(meta))
                        .on_click(cx.listener(move |a, _, w, cx| a.go_hit(i, w, cx))),
                );
        }
        if f.hits.is_empty() {
            list = list.child(row().h(px(65.)).justify_center().child(sub(
                if checking && f.pages == 0 {
                    "No visible slides in this selection"
                } else if checking {
                    "No layout or data issues found"
                } else {
                    "No matching layers or slides"
                },
            )));
        }
        body = body.child(list);
        if f.replace {
            let total = f.total();
            let selected = f
                .hits
                .get(f.active)
                .is_some_and(|hit| !hit.ranges.is_empty());
            body = body.child(
                row()
                    .border_t_1()
                    .border_color(ink(0.09))
                    .h(px(48.))
                    .px(px(14.))
                    .gap(px(6.))
                    .child(
                        sub(if !f.note.is_empty() {
                            f.note.clone()
                        } else if f.confirm {
                            format!(
                                "{} {total} matches?",
                                if f.replacement.is_empty() {
                                    "Delete"
                                } else {
                                    "Replace"
                                }
                            )
                        } else {
                            "Visible, unlocked text only".into()
                        })
                        .min_w_0()
                        .truncate(),
                    )
                    .child(space())
                    .child(
                        plate(false)
                            .id("replace-one")
                            .child("This layer")
                            .when(!selected, |d| d.opacity(0.35).cursor_default())
                            .when(selected, |d| {
                                d.on_click(cx.listener(|a, _, w, cx| a.replace_hits(false, w, cx)))
                            }),
                    )
                    .child(
                        plate(true)
                            .id("replace-all")
                            .bg(rgb(SELECTED))
                            .text_color(white())
                            .child(if f.confirm {
                                "Confirm".into()
                            } else {
                                format!("Replace all · {total}")
                            })
                            .when(total == 0, |d| d.opacity(0.35).cursor_default())
                            .when(total > 0, |d| {
                                d.on_click(cx.listener(|a, _, w, cx| a.replace_hits(true, w, cx)))
                            }),
                    ),
            );
        }
        body = body.child(
            row()
                .border_t_1()
                .border_color(ink(0.08))
                .h(px(36.))
                .px(px(16.))
                .gap(px(16.))
                .child(sub("↑ ↓  Navigate"))
                .child(sub(if f.field == 0 {
                    "↵  Open"
                } else {
                    "↵  Replace in layer"
                }))
                .child(space())
                .child(sub(if checking {
                    "Review only · No changes"
                } else if f.replace {
                    "⌘↵  Replace all"
                } else {
                    "Tab  Replace"
                })),
        );
        div()
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                at(0., 0.)
                    .size_full()
                    .occlude()
                    .bg(rgba(0x00000066))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|a, _, _, cx| {
                            a.ui.finder = None;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    ),
            )
            .child(entrance(
                body.on_scroll_wheel(cx.listener(|a, e: &ScrollWheelEvent, _, cx| {
                    if let Some(f) = a.ui.finder.as_mut() {
                        let delta = f32::from(e.delta.pixel_delta(px(14.)).y);
                        if delta.abs() > 0.5 {
                            f.step(-delta.signum() as isize);
                            cx.notify();
                        }
                    }
                })),
                "command-box".into(),
                self.ui.prefs.reduce,
            ))
    }
}
