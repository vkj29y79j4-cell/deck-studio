pub(crate) fn measure(n: &Node, w: &Window) -> [f32; 2] {
    let lines = n.lines(w.text_system());
    let width = lines
        .iter()
        .map(|l| f32::from(l.layout.width))
        .fold(1., f32::max);
    [width.ceil() + 2., n.leading() * lines.len() as f32]
}
impl Editor {
    fn text_body(&self, n: &Node, z: f32, live: bool) -> Div {
        let lines = n.lines(self.ui.typing.sys.as_ref().unwrap());
        let edit = live && self.editing && self.s.sel.last() == Some(&n.id);
        let range = self.range();
        let cursor_line = typekit::line_at(&lines, self.cursor);
        let h = n.leading() * z;
        let mut body = div()
            .size_full()
            .relative()
            .whitespace_nowrap()
            .text_size(px(n.font * z))
            .line_height(px(h));
        let count = n.text.split_whitespace().count().max(1);
        let mut index = 0;
        for (i, line) in lines.iter().enumerate() {
            let y = i as f32 * h;
            if edit {
                let start = line.range.start.max(range.start);
                let end = line.range.end.min(range.end);
                if start < end || (end == line.range.end && range.end > end && range.start <= end) {
                    let width = (line.x(end) - line.x(start)) * z;
                    body = body.child(
                        at(line.x(start) * z, y)
                            .w(px(width.max(3.)))
                            .h(px(h))
                            .bg(rgba(0x418cff62)),
                    );
                }
                if i == cursor_line && range.is_empty() && self.ui.typing.blink {
                    body = body.child(
                        at(line.x(self.cursor) * z, y + 1.)
                            .w(px(1.7))
                            .h(px((h - 2.).max(1.)))
                            .bg(rgb(0x2684ff)),
                    )
                }
                if let Some(mark) = &self.ui.typing.mark {
                    let left = line.x(mark.start);
                    let right = line.x(mark.end);
                    if right > left {
                        body = body.child(
                            at(left * z, y + h - 1.)
                                .h(px(1.))
                                .w(px((right - left) * z))
                                .bg(rgb(ACCENT)),
                        )
                    }
                }
            }
            if line.range.is_empty() {
                continue;
            }
            let text = &n.text[line.range.clone()];
            if n.travel == 0. {
                body = body.child(at(line.left * z, y).child(
                    StyledText::new(text.to_owned()).with_runs(n.runs(line.range.clone(), z)),
                ))
            } else {
                let mut row = at(0., y).h(px(h)).w_full().overflow_hidden();
                let mut pos = line.range.start;
                for word in text.split_inclusive(char::is_whitespace) {
                    let end = pos + word.len();
                    if !word.trim().is_empty() {
                        let shift = motion::word(n.travel, index, count, n.motion == 1);
                        row = row.child(
                            at(line.x(pos) * z, shift * h)
                                .opacity(1. - shift.abs().powi(2))
                                .child(
                                    StyledText::new(word.to_owned()).with_runs(n.runs(pos..end, z)),
                                ),
                        );
                        index += 1;
                    }
                    pos = end;
                }
                body = body.child(row)
            }
        }
        body
    }
    fn type_controls(&self, cx: &Cx, n: &Node, compact: bool) -> Div {
        let range = self.range();
        let flags = if self.editing && range.is_empty() {
            self.ui
                .typing
                .next_flags
                .unwrap_or_else(|| n.flags_at(self.cursor.saturating_sub(1)))
        } else if self.editing {
            n.flags_at(range.start)
        } else {
            n.base_flags()
        };
        let mut tools = row().gap(px(2.));
        for (i, (id, name)) in [
            ("bold", "Bold   ⌘B"),
            ("italic", "Italic   ⌘I"),
            ("underline", "Underline   ⌘U"),
            ("strikethrough", "Strikethrough"),
        ]
        .into_iter()
        .enumerate()
        {
            let bit = 1 << i;
            let on = flags & bit != 0;
            tools = tools.child(
                plate(on)
                    .id(("emphasis", i))
                    .w(px(if compact { 29. } else { 27. }))
                    .px_0()
                    .child(icon(id).text_color(if on { rgb(ACCENT).into() } else { ink(0.86) }))
                    .tooltip(move |_, cx| cx.new(|_| Hint(name.into())).into())
                    .on_click(cx.listener(move |a, _, w, cx| a.run(Cmd::Format(bit), w, cx))),
            )
        }
        if compact {
            return tools;
        }
        tools = tools.child(space()).child(sep()).child(space());
        for (i, (id, name)) in [
            ("text-align-start", "Align left"),
            ("text-align-center", "Center text"),
            ("text-align-end", "Align right"),
        ]
        .into_iter()
        .enumerate()
        {
            let on = n.justify == i as u8;
            tools = tools.child(
                plate(on)
                    .id(("text-alignment", i))
                    .w(px(27.))
                    .px_0()
                    .child(icon(id).text_color(if on { rgb(ACCENT).into() } else { ink(0.82) }))
                    .tooltip(move |_, cx| cx.new(|_| Hint(name.into())).into())
                    .on_click(cx.listener(move |a, _, w, cx| a.run(Cmd::Justify(i as u8), w, cx))),
            )
        }
        tools
    }
    fn role_inspector(&self, role: StyleRole, cx: &Cx) -> Stateful<Div> {
        let t = &self.ui.typing;
        let styles = self.s.doc.resolved_styles();
        let tok = styles.get(role);
        let ids = t.matches();
        let face = ids.get(t.index).map_or(&tok.family, |&i| &t.fonts[i]);
        let linked = self
            .s
            .doc
            .slides
            .iter()
            .flat_map(|s| &s.nodes)
            .filter(|n| n.kind == Kind::Text && n.role == Some(role) && n.role_overrides & 1 == 0)
            .count();
        col()
            .id("role-inspector")
            .overflow_y_scroll()
            .w(px(RIGHT))
            .flex_shrink_0()
            .h_full()
            .text_size(px(12.))
            .child(
                row()
                    .h(px(PANEL))
                    .px(px(GUTTER))
                    .flex_shrink_0()
                    .child(header(role.label()))
                    .child(space())
                    .child(keycap("Esc"))
                    .child(tool(cx, "x", Cmd::RoleFonts(role))),
            )
            .child(
                section()
                    .child(
                        col()
                            .rounded(px(10.))
                            .bg(rgb(CANVAS))
                            .overflow_hidden()
                            .child(
                                row()
                                    .h(px(92.))
                                    .justify_center()
                                    .bg(rgb(tok.color))
                                    .text_color(rgb(contrast_text(tok.color)))
                                    .font_family(face.clone())
                                    .text_size(px(38.))
                                    .child("Aa  Бб  12"),
                            )
                            .child(
                                row()
                                    .px(px(10.))
                                    .h(px(34.))
                                    .gap(px(6.))
                                    .child(div().truncate().child(face.clone()))
                                    .child(space())
                                    .child(sub(format!("{:.0} pt", tok.size))),
                            ),
                    )
                    .child(sub(match linked {
                        0 => "No linked layers".into(),
                        1 => "1 linked layer".into(),
                        n => format!("{n} linked layers"),
                    }))
                    .child(self.font_choices(cx, &tok.family))
                    .child(
                        row()
                            .gap(px(5.))
                            .child(keycap("↑↓"))
                            .child(sub("Preview"))
                            .child(space())
                            .child(keycap("↵"))
                            .child(sub("Apply")),
                    ),
            )
    }
    fn font_choices(&self, cx: &Cx, current: &str) -> Div {
        let t = &self.ui.typing;
        let ids = t.matches();
        let len = ids.len();
        let start = t.index.saturating_sub(5);
        let search = row()
            .gap(px(8.))
            .h(px(30.))
            .px(px(8.))
            .child(icon("search"))
            .child(
                sub(if t.query.is_empty() {
                    "Search fonts…".to_string()
                } else {
                    t.query.clone()
                })
                .truncate(),
            )
            .child(space())
            .child(sub(len.to_string()));
        let list = col()
            .id("font-results")
            .rounded(px(9.))
            .bg(rgb(0x292a2e))
            .p(px(4.))
            .child(search)
            .on_scroll_wheel(cx.listener(move |a, e: &ScrollWheelEvent, _, cx| {
                let dy = f32::from(e.delta.pixel_delta(px(14.)).y);
                if dy.abs() > 0.5 {
                    let t = &mut a.ui.typing;
                    t.index = t
                        .index
                        .saturating_add_signed(-dy.signum() as isize)
                        .min(len.saturating_sub(1));
                    cx.notify()
                }
                cx.stop_propagation()
            }))
            .when(len == 0, |l| l.child(sub("No matching fonts").p(px(8.))))
            .children(
                ids.into_iter()
                    .enumerate()
                    .skip(start)
                    .take(6)
                    .map(|(j, i)| {
                        let f = &t.fonts[i];
                        let on = current == f;
                        plate(j == t.index)
                            .id(("family", i))
                            .justify_start()
                            .h(px(29.))
                            .child(
                                div()
                                    .font_family(f.clone())
                                    .text_size(px(14.))
                                    .truncate()
                                    .child(f.clone()),
                            )
                            .child(space())
                            .when(on, |d| d.child(icon("check").text_color(rgb(ACCENT))))
                            .on_click(cx.listener(move |a, _, w, cx| a.run(Cmd::Family(i), w, cx)))
                    }),
            );
        let list = div().child(list);
        list
    }
    fn typography(&self, cx: &Cx, n: &Node) -> Div {
        let mut block = section()
            .child(header("Typography").child(space()).child(btn(
                cx,
                if self.editing { "Done" } else { "Edit" },
                if self.editing {
                    Cmd::Pick(n.id)
                } else {
                    Cmd::Edit
                },
                self.editing,
            )))
            .child(
                plate(self.ui.typing.menu)
                    .id("font-family")
                    .h(px(32.))
                    .bg(ink(0.065))
                    .justify_start()
                    .child(icon("text"))
                    .child(div().truncate().child(n.family_name().to_owned()))
                    .child(space())
                    .child(icon(if self.ui.typing.menu {
                        "chevron-up"
                    } else {
                        "down"
                    }))
                    .on_click(cx.listener(|a, _, w, cx| a.run(Cmd::FontMenu, w, cx))),
            );
        if self.ui.typing.menu {
            let list = self.font_choices(cx, n.family_name());
            block = block.child(entrance(list, "typefaces".into(), self.ui.prefs.reduce))
        }
        block
            .child(
                row()
                    .gap(px(GAP))
                    .child(self.field(cx, "Size", 7, n.font))
                    .child(self.field(cx, "Line %", 28, n.line_pct as f32)),
            )
            .child(self.type_controls(cx, n, false))
            .child(
                col()
                    .gap(px(6.))
                    .pt(px(4.))
                    .border_t_1()
                    .border_color(ink(0.065))
                    .child(
                        row()
                            .child(sub("Text style"))
                            .child(space())
                            .when(n.role.is_some() && n.role_overrides != 0, |d| {
                                d.child(sub("Overridden").text_color(rgb(ACCENT)))
                            }),
                    )
                    .child(
                        segment().children(
                            [
                                (None, "None"),
                                (Some(StyleRole::Heading), "Heading"),
                                (Some(StyleRole::Body), "Body"),
                                (Some(StyleRole::Accent), "Accent"),
                            ]
                            .into_iter()
                            .map(|(role, label)| {
                                btn(cx, label, Cmd::AssignRole(role), n.role == role)
                                    .flex_1()
                                    .px_0()
                                    .h(px(24.))
                                    .text_size(px(11.))
                            }),
                        ),
                    )
                    .when(n.role.is_some(), |d| {
                        d.child(
                            row()
                                .gap(px(6.))
                                .child(
                                    btn(cx, "Update all", Cmd::PushStyleToRole, false)
                                        .flex_1()
                                        .h(px(24.))
                                        .text_size(px(11.)),
                                )
                                .when(n.role_overrides != 0, |r| {
                                    r.child(
                                        btn(cx, "Reset", Cmd::ResetRoleOverrides, false)
                                            .flex_1()
                                            .h(px(24.))
                                            .text_size(px(11.)),
                                    )
                                }),
                        )
                    }),
            )
    }
}
