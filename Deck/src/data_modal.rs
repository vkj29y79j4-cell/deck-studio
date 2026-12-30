fn grid_button(
    cx: &Cx,
    id: &'static str,
    action: impl Fn(&mut blocks::Draft) + 'static,
) -> Stateful<Div> {
    plate(false)
        .id(id)
        .on_click(cx.listener(move |a, _, _, cx| {
            if let Some(d) = a.ui.draft.as_mut() {
                d.change(&action);
            }
            cx.notify();
        }))
}
impl Editor {
    fn data_modal(&self, cx: &Cx, w: f32, h: f32, d: &blocks::Draft) -> Div {
        let chart = d.node.kind == Kind::Chart;
        let width = (w - 64.).min(920.);
        let height = (h - 64.).min(540.);
        let pane = (width - 64.) / 2.;
        let title = match (d.creating, chart) {
            (true, true) => "Create chart",
            (true, false) => "Create table",
            (false, true) => "Edit chart",
            (false, false) => "Edit table",
        };
        let mut n = d.node.clone();
        n.text = d.encoded();
        let err = d.result(n.kind).err();
        let mut head = row()
            .gap(px(10.))
            .child(
                icon(kind_icon(n.kind))
                    .size(px(18.))
                    .text_color(rgb(ACCENT)),
            )
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(space());
        for redo in [false, true] {
            let enabled = if redo {
                !d.redo.is_empty()
            } else {
                !d.undo.is_empty()
            };
            let name = if redo { "redo" } else { "undo" };
            head = head.child(
                plate(false)
                    .id(("draft-history", usize::from(redo)))
                    .opacity(if enabled { 1. } else { 0.32 })
                    .child(icon(name))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(d) = a.ui.draft.as_mut() {
                            d.history(redo)
                        }
                        cx.notify()
                    })),
            )
        }
        let rows = d.rows.len();
        let cols = d.rows[0].len();
        let data_header = row()
            .h(px(32.))
            .gap(px(6.))
            .child(header("Data"))
            .child(space())
            .child(
                grid_button(cx, "clear-data", |d| {
                    for row in &mut d.rows {
                        row.fill(String::new())
                    }
                    d.select(0, 0)
                })
                .child("Clear"),
            )
            .when(!chart, |d| {
                d.child(
                    plate(true)
                        .id("paste-at-cell")
                        .child("Paste at cell")
                        .child(sub("⌘V"))
                        .on_click(cx.listener(|a, _, _, cx| {
                            let v = cx
                                .read_from_clipboard()
                                .and_then(|c| c.text())
                                .unwrap_or_default();
                            if let Some(d) = a.ui.draft.as_mut() {
                                d.change(|d| d.paste_at_cell(&v))
                            }
                            cx.notify()
                        })),
                )
            })
            .child(
                plate(!chart)
                    .id("paste-range")
                    .child(if chart { "Paste data" } else { "Replace table" })
                    .when(chart, |d| d.child(sub("⌘V")))
                    .on_click(cx.listener(|a, _, _, cx| {
                        let v = cx
                            .read_from_clipboard()
                            .and_then(|c| c.text())
                            .unwrap_or_default();
                        if let Some(d) = a.ui.draft.as_mut() {
                            d.change(|d| d.paste(&v))
                        }
                        cx.notify()
                    })),
            );
        let cw = ((pane - 34.) / cols as f32).max(86.);
        let mut grid = col()
            .flex_1()
            .min_h_0()
            .id("data-grid")
            .track_scroll(&d.scroll)
            .overflow_scroll()
            .rounded(px(9.))
            .bg(rgb(0x171719))
            .border_1()
            .border_color(ink(0.1));
        let invalid = if chart {
            blocks::invalid_chart_cells(&d.rows)
        } else {
            Default::default()
        };
        for (i, r) in d.rows.iter().enumerate() {
            let mut line = row()
                .w(px(32. + cw * cols as f32))
                .h(px(34.))
                .flex_shrink_0()
                .child(
                    sub(format!("{}", i + 1))
                        .w(px(32.))
                        .text_center()
                        .text_color(if d.pos.0 == i {
                            rgb(ACCENT)
                        } else {
                            rgb(MUTED)
                        }),
                );
            for (j, cell) in r.iter().enumerate() {
                let active = d.pos == (i, j);
                let mut text = cell.clone();
                if active && !d.all {
                    text.insert(d.cursor, '│')
                }
                let placeholder = if chart && i == 0 {
                    if j == 0 { "Label" } else { "Series" }
                } else if i == 0 {
                    ""
                } else if chart && j >= 1 {
                    "Value"
                } else {
                    ""
                };
                let bad = chart && invalid.contains(&(i, j));
                line = line.child(
                    row()
                        .id(("data-cell", i * cols + j))
                        .w(px(cw))
                        .h_full()
                        .flex_shrink_0()
                        .px(px(9.))
                        .bg(if active {
                            rgba(0x3479ee28).into()
                        } else {
                            ink(if i == 0 { 0.09 } else { 0.018 })
                        })
                        .border_1()
                        .border_color(if bad {
                            rgb(0xff796d).into()
                        } else if active {
                            rgb(ACCENT).into()
                        } else {
                            ink(0.035)
                        })
                        .when(i == 0, |s| s.font_weight(FontWeight::SEMIBOLD))
                        .cursor_text()
                        .hover(|s| s.bg(ink(0.095)))
                        .child(
                            div()
                                .truncate()
                                .when(text.is_empty(), |s| s.text_color(rgb(MUTED)))
                                .child(if text.is_empty() {
                                    placeholder.into()
                                } else {
                                    text
                                }),
                        )
                        .on_click(cx.listener(move |a, _, _, cx| {
                            if let Some(d) = a.ui.draft.as_mut() {
                                d.select(i, j)
                            }
                            cx.notify()
                        })),
                );
            }
            grid = grid.child(line)
        }
        let mut sizes = row().gap(px(8.)).h(px(32.));
        for (axis, name, count) in [
            (0, "Rows", rows),
            (1, if chart { "Series" } else { "Columns" }, cols),
        ] {
            let shown = if chart && axis == 1 {
                count.saturating_sub(1)
            } else {
                count
            };
            let mut ctl = segment();
            for minus in [true, false] {
                let act = axis * 2 + usize::from(minus);
                if !minus {
                    ctl = ctl.child(div().w(px(24.)).text_center().child(shown.to_string()))
                }
                ctl = ctl.child(
                    grid_button(
                        cx,
                        ["row-add", "row-remove", "col-add", "col-remove"][act],
                        move |d| d.grid_action(act, chart),
                    )
                    .child(icon(if minus { "minus" } else { "add" }))
                    .tooltip(move |_, cx| {
                        cx.new(move |_| {
                            Hint(
                                [
                                    "Insert below selection",
                                    "Remove selected row",
                                    "Insert to the right",
                                    "Remove selected column",
                                ][act]
                                    .into(),
                            )
                        })
                        .into()
                    }),
                )
            }
            sizes = sizes.child(sub(name)).child(ctl);
        }
        if chart && blocks::suspect_header(&n.text) {
            sizes = sizes.child(space()).child(
                grid_button(cx, "fix-header", |d| {
                    d.rows.remove(0);
                    d.select(0, 0);
                })
                .child("Use years"),
            );
        }
        let left = col()
            .w(px(pane))
            .h_full()
            .gap(px(12.))
            .child(data_header)
            .child(
                row()
                    .h(px(26.))
                    .gap(px(5.))
                    .child(sub("Paste"))
                    .child(
                        segment().children(["Auto", "Tab", ",", ";"].into_iter().enumerate().map(
                            |(idx, title)| {
                                plate(d.separator == idx)
                                    .id(("paste-delimiter", idx))
                                    .h(px(22.))
                                    .px(px(6.))
                                    .text_size(px(11.))
                                    .child(title)
                                    .on_click(cx.listener(move |a, _, _, cx| {
                                        if let Some(d) = a.ui.draft.as_mut() {
                                            d.separator = idx;
                                        }
                                        cx.notify()
                                    }))
                                    .tooltip(move |_, cx| {
                                        cx.new(move |_| {
                                            Hint(
                                                [
                                                    "Detect separator",
                                                    "Tab-delimited",
                                                    "Comma-separated",
                                                    "Semicolon-separated",
                                                ][idx]
                                                    .into(),
                                            )
                                        })
                                        .into()
                                    })
                            },
                        )),
                    )
                    .when(chart, |r| {
                        r.child(space())
                            .child(sub("Row 1"))
                            .child(segment().children(
                                ["Auto", "Header", "Data"].into_iter().enumerate().map(
                                    |(idx, title)| {
                                        plate(d.header == idx)
                                            .id(("paste-header", idx))
                                            .h(px(22.))
                                            .px(px(6.))
                                            .text_size(px(11.))
                                            .child(title)
                                            .on_click(cx.listener(move |a, _, _, cx| {
                                                if let Some(d) = a.ui.draft.as_mut() {
                                                    d.header = idx;
                                                }
                                                cx.notify()
                                            }))
                                            .tooltip(move |_, cx| {
                                                cx.new(move |_| {
                                                    Hint(
                                                        [
                                                            "Detect header on paste",
                                                            "Paste with a header row",
                                                            "Paste all rows as values",
                                                        ][idx]
                                                            .into(),
                                                    )
                                                })
                                                .into()
                                            })
                                    },
                                ),
                            ))
                    }),
            )
            .child(grid)
            .child(sizes);
        let mut styles = segment();
        let options = if chart {
            blocks::CHARTS
        } else {
            blocks::TABLES
        };
        for (i, name) in options.into_iter().enumerate() {
            styles = styles.child(
                plate(n.variant == i as u8)
                    .id(("variant", i))
                    .when(chart, |p| {
                        p.child(icon(["chart-column", "chart-line", "chart-bar"][i]))
                    })
                    .child(name)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(d) = a.ui.draft.as_mut() {
                            d.change(|d| d.node.variant = i as u8)
                        }
                        cx.notify()
                    })),
            )
        }
        let preview_header = row()
            .h(px(32.))
            .child(header("Preview"))
            .child(space())
            .child(styles);
        let z = ((pane - 32.) / n.rect[2].max(1.)).min((height - 256.) / n.rect[3].max(1.));
        let (b, t) = (n.rect[2] * z, n.rect[3] * z);
        let frame = div().w(px(b)).h(px(t));
        let preset = self.s.doc.preset;
        let visual = if chart && !self.ui.prefs.reduce {
            let chart = n.clone();
            frame
                .with_animation(
                    ("chart-preview", n.variant as usize),
                    Animation::new(std::time::Duration::from_millis(480)),
                    move |v, time| v.child(block_with_progress(&chart, z, b, t, time, preset)),
                )
                .into_any_element()
        } else {
            frame
                .relative()
                .child(render_block(&n, z, b, t, preset))
                .when(!chart && n.text.trim().is_empty(), |el| {
                    el.children((1..cols).map(|i| {
                        at(b * i as f32 / cols as f32, 0.)
                            .w(px(1.))
                            .h(px(t))
                            .bg(rgba(0x17171924))
                    }))
                    .children((1..rows).map(|i| {
                        at(0., t * i as f32 / rows as f32)
                            .w(px(b))
                            .h(px(1.))
                            .bg(rgba(0x17171916))
                    }))
                })
                .into_any_element()
        };
        let preview = inset()
            .relative()
            .items_center()
            .justify_center()
            .when_some(err.as_ref().filter(|_| chart), |p, msg| {
                p.child(
                    div()
                        .absolute()
                        .top(px(10.))
                        .left(px(10.))
                        .right(px(10.))
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(rgba(0x4a1f24ee))
                        .border_1()
                        .border_color(rgba(0xf38b8088))
                        .text_size(px(11.))
                        .text_color(rgb(0xfcd5d0))
                        .truncate()
                        .child((*msg).clone()),
                )
            })
            .child(visual);
        let mut colors = row().h(px(32.)).gap(px(8.)).child(sub("Deck colors"));
        if chart {
            colors = colors
                .child(space())
                .child(sub("Unit"))
                .child(
                    segment().children(blocks::UNITS.into_iter().enumerate().map(|(ui, unit)| {
                        let lbl = if unit.is_empty() { "—" } else { unit };
                        plate(n.unit == unit)
                            .id(("chart-unit", ui))
                            .px(px(6.))
                            .h(px(24.))
                            .child(lbl)
                            .on_click(cx.listener(move |a, _, _, cx| {
                                if let Some(d) = a.ui.draft.as_mut() {
                                    d.change(|d| d.node.unit = unit.to_string())
                                }
                                cx.notify()
                            }))
                    })),
                );
        }
        for (i, color) in PALETTES[self.s.doc.preset]
            .1
            .into_iter()
            .enumerate()
            .skip(1)
        {
            colors = colors.child(
                div()
                    .id(("data-color", i))
                    .size(px(24.))
                    .rounded(px(8.))
                    .p(px(2.))
                    .border_1()
                    .border_color(if n.color == color { white() } else { ink(0.16) })
                    .cursor_pointer()
                    .hover(|s| s.border_color(ink(0.7)))
                    .child(div().size_full().rounded(px(5.)).bg(rgb(color)))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(d) = a.ui.draft.as_mut() {
                            d.change(|d| d.node.color = color)
                        }
                        cx.notify()
                    })),
            )
        }
        let right = col()
            .w(px(pane))
            .h_full()
            .gap(px(12.))
            .child(preview_header)
            .child(preview)
            .child(colors);
        let msg = if !d.error.is_empty() {
            d.error.clone()
        } else {
            err.clone()
                .or_else(|| {
                    if chart {
                        blocks::suspect_header(&n.text)
                            .then(|| "Years in row 2 · Use years as headers?".to_string())
                    } else {
                        blocks::table_layout(&n)
                            .overflow
                            .as_ref()
                            .map(|cell| format!("{cell} overflows · Resize table or shorten text"))
                    }
                })
                .unwrap_or_default()
        };
        let footer = row()
            .gap(px(8.))
            .pt(px(14.))
            .border_t_1()
            .border_color(ink(0.09))
            .child(
                sub(msg)
                    .flex_1()
                    .min_w_0()
                    .when(err.is_some() || !d.error.is_empty(), |v| {
                        v.text_color(rgb(0xff9789))
                    }),
            )
            .child(
                plate(false)
                    .id("cancel-data")
                    .h(px(32.))
                    .child("Cancel")
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.ui.draft = None;
                        cx.notify()
                    })),
            )
            .child(
                row()
                    .id("commit-data")
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .gap(px(10.))
                    .bg(rgb(SELECTED))
                    .text_color(white())
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x438fff)))
                    .opacity(if err.is_some() { 0.45 } else { 1. })
                    .child(if !d.creating {
                        "Apply changes"
                    } else if chart {
                        "Place chart"
                    } else {
                        "Place table"
                    })
                    .child(sub("⌘↵").text_color(white()))
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.apply_draft();
                        cx.notify()
                    })),
            );
        let card = col()
            .w(px(width))
            .h(px(height))
            .rounded(px(16.))
            .p(px(20.))
            .gap(px(16.))
            .bg(rgb(0x222225))
            .border_1()
            .border_color(ink(0.13))
            .shadow_lg()
            .occlude()
            .child(head)
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .gap(px(22.))
                    .child(left)
                    .child(right),
            )
            .child(footer);
        at(0., 0.)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .bg(rgba(0x00000088))
            .child(entrance(card, "data-sheet".into(), self.ui.prefs.reduce))
    }
}
