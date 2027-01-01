use super::*;
include!("panels.rs");
include!("pro_view.rs");
include!("layer_navigation.rs");
include!("icon_panel.rs");
include!("layout_overlay.rs");
include!("image_view.rs");
include!("photo_panel.rs");
include!("content.rs");
include!("data_modal.rs");
fn edge_cursors(d: Div, x: f32, y: f32, w: f32, h: f32) -> Div {
    d.children(edges::zones(w, h).into_iter().map(|edge| {
        let [a, b, width, height] = edge.rect;
        at(x + a, y + b)
            .w(px(width))
            .h(px(height))
            .cursor(edge.cursor())
    }))
}
fn at(x: f32, y: f32) -> Div {
    div().absolute().left(px(x)).top(px(y))
}
include!("typography.rs");
fn button(cx: &Cx, id: &'static str, label: &'static str, cmd: Cmd, active: bool) -> Stateful<Div> {
    plate(active)
        .id(SharedString::from(format!("{id}-{label}-{cmd:?}")))
        .when(label.is_empty(), |d| {
            d.size(px(CONTROL)).px_0().flex_shrink_0()
        })
        .when(!id.is_empty(), |d| d.child(icon(id)))
        .when(!label.is_empty(), |d| d.child(label))
        .when(!id.is_empty(), |d| {
            d.tooltip(move |_, cx| {
                cx.new(|_| {
                    Hint(if label.is_empty() {
                        hint(id).to_string()
                    } else {
                        label.to_string()
                    })
                })
                .into()
            })
        })
        .on_click(cx.listener(move |a, _, w, cx| a.run(cmd, w, cx)))
}
fn tool(cx: &Cx, id: &'static str, cmd: Cmd) -> Stateful<Div> {
    button(cx, id, "", cmd, false)
}
fn btn(cx: &Cx, label: &'static str, cmd: Cmd, on: bool) -> Stateful<Div> {
    button(cx, "", label, cmd, on)
}
fn space() -> Div {
    div().flex_1()
}
fn sep() -> Div {
    div().w(px(1.)).h(px(14.)).bg(ink(0.12)).mx(px(4.))
}
fn kind_icon(k: Kind) -> &'static str {
    match k {
        Kind::Line => "minus",
        Kind::Arrow => "move-up-right",
        Kind::Triangle => "triangle",
        Kind::Star => "star",
        Kind::Diamond => "diamond",
        Kind::Hexagon => "hexagon",
        Kind::Code => "code-xml",
        Kind::Table => "table-2",
        Kind::Icon => "shapes",
        Kind::Chart => "chart-column",
        Kind::Text => "text",
        Kind::Frame => "frame",
        Kind::Rectangle => "rect",
        Kind::Ellipse => "ellipse",
    }
}
impl Editor {
    fn paper(&self, s: &Slide, z: f32, live: bool) -> Div {
        self.paint_slide(s, z, live, false)
    }
    fn paint_slide(&self, s: &Slide, z: f32, live: bool, thumbnail: bool) -> Div {
        self.paint_frame(s, z, live, thumbnail, 1.)
    }
    fn paint_frame(&self, s: &Slide, z: f32, live: bool, thumbnail: bool, text_alpha: f32) -> Div {
        let mut sheet = div()
            .relative()
            .flex_shrink_0()
            .w(px(1280. * z))
            .h(px(720. * z))
            .bg(grad(s.bg, &s.fill))
            .overflow_hidden();
        let current = std::ptr::eq(s, self.s.slide());
        if s.fill.image.is_some() {
            sheet = sheet.child(self.masked_picture(
                &s.fill,
                current && self.s.sel.is_empty(),
                0.,
                None,
                thumbnail,
            ))
        }
        for n in &s.nodes {
            if s.blocked(n.id, false) {
                continue;
            }
            let [x, y, b, h] = s.world(n).map(|v| v * z);
            let mut o = at(x, y).w(px(b)).h(px(h));
            if n.kind == Kind::Icon {
                o = o
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(library::glyph(&n.text, b.min(h), n.color));
            } else if n.kind.block() {
                let block = render_block(n, z, b, h, self.s.doc.preset);
                if n.travel == 0. {
                    o = o.child(block)
                } else {
                    // Clip at the moving boundary without resizing text or grid cells.
                    let inset = (b * n.travel.max(0.)).round();
                    let width = if n.travel > 0. {
                        b - inset
                    } else {
                        (b * (1. + n.travel)).round()
                    };
                    if width <= 0. {
                        continue;
                    }
                    o = at(x + inset, y)
                        .w(px(width))
                        .h(px(h))
                        .overflow_hidden()
                        .child(at(-inset, 0.).w(px(b)).h(px(h)).child(block));
                }
            } else if n.kind == Kind::Text {
                o = o.child(self.text_body(n, z, live));
            } else if n.fill.image.is_some() || n.compound.is_some() || n.rotation != 0. {
                let mask = if n.rotation != 0. {
                    let (mask, w, v) = n.rotated_mask(b, h);
                    o = at(x + (b - w) / 2., y + (h - v) / 2.).w(px(w)).h(px(v));
                    Some(mask)
                } else {
                    (n.kind.vector() || n.kind == Kind::Ellipse || n.compound.is_some())
                        .then(|| n.mask())
                };
                if n.fill.image.is_some() {
                    o = o.child(self.masked_picture(
                        &n.fill,
                        current && self.s.sel.last() == Some(&n.id),
                        n.radius * z,
                        mask,
                        thumbnail,
                    ))
                } else if let Some(mask) = mask {
                    let color = grad(n.color, &n.fill);
                    o = o.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                mask_rows(
                                    &mask,
                                    bounds,
                                    window.scale_factor(),
                                    false,
                                    |l, r, t, b| {
                                        let clip = ContentMask {
                                            bounds: Bounds::new(
                                                bounds.origin + point(px(l), px(t)),
                                                size(px(r - l), px(b - t)),
                                            ),
                                        };
                                        window.with_content_mask(Some(clip), |w| {
                                            w.paint_quad(gpui::fill(bounds, color))
                                        });
                                    },
                                )
                            },
                        )
                        .size_full(),
                    )
                }
            } else if n.kind.vector() {
                let outline = n.outline();
                let fill = grad(n.color, &n.fill);
                o = o.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let mut path = PathBuilder::fill();
                            for (i, p) in outline.iter().enumerate() {
                                let v = bounds.origin + point(px(p[0] * z), px(p[1] * z));
                                if i == 0 {
                                    path.move_to(v)
                                } else {
                                    path.line_to(v)
                                }
                            }
                            path.close();
                            if let Ok(path) = path.build() {
                                window.paint_path(path, fill)
                            }
                        },
                    )
                    .size_full(),
                )
            } else if n.kind == Kind::Ellipse && b == h {
                // Metal's rounded quad draws a true circle in one pass.
                // Non-circular ellipses still use the general path renderer.
                o = o.bg(grad(n.color, &n.fill)).rounded(px(b * 0.5))
            } else if n.kind == Kind::Ellipse {
                let c = grad(n.color, &n.fill);
                o = o.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let mut path = PathBuilder::fill();
                            for i in 0..128 {
                                let angle = i as f32 * std::f32::consts::TAU / 128.;
                                let v = bounds.center()
                                    + point(px(b * 0.5 * angle.cos()), px(h * 0.5 * angle.sin()));
                                if i == 0 {
                                    path.move_to(v)
                                } else {
                                    path.line_to(v)
                                }
                            }
                            path.close();
                            if let Ok(p) = path.build() {
                                window.paint_path(p, c)
                            }
                        },
                    )
                    .size_full(),
                )
            } else if n.color != 0 || n.kind != Kind::Frame || n.fill.end.is_some() {
                o = o.bg(grad(n.color, &n.fill)).rounded(px(n.radius * z))
            }
            let alpha = if n.kind == Kind::Text { text_alpha } else { 1. };
            sheet = sheet.child(o.opacity(s.alpha(n) * alpha))
        }
        if live {
            if self.ui.columns && self.ui.crop.is_none() && self.ui.preview.is_none() {
                let [_, y, _, height] = s.content();
                for (x, width) in self.s.doc.grid.columns(s) {
                    sheet = sheet.child(
                        at(x * z, y * z)
                            .w(px(width * z))
                            .h(px(height * z))
                            .bg(rgba(0x8270ff16))
                            .border_l_1()
                            .border_r_1()
                            .border_color(rgba(0x8270ff50)),
                    );
                }
            }
            if self.ui.crop.is_none() && self.ui.guides && s.inset != [0.; 4] {
                let [x, y, w, h] = s.content().map(|v| v * z);
                sheet = sheet.child(
                    at(x, y)
                        .w(px(w))
                        .h(px(h))
                        .border_1()
                        .border_dashed()
                        .border_color(rgba(0x489affbd)),
                )
            }
            if let Some([a, b, c, d]) = self.ui.marquee {
                sheet = sheet.child(
                    at(a * z, b * z)
                        .w(px(c * z))
                        .h(px(d * z))
                        .bg(rgba(0x489aff20))
                        .border_1()
                        .border_color(rgb(ACCENT)),
                )
            }
        }
        sheet
    }
    fn handles(&self, z: f32) -> Div {
        let mut sheet = div().relative().w(px(1280. * z)).h(px(720. * z));
        let s = self.s.slide();
        if self.ui.drop_preview {
            return self.drop_marker(sheet, z);
        }
        for id in &self.s.sel {
            let [x, y, b, h] = s.world(s.get(*id)).map(|v| v * z);
            let angle = s.get(*id).rotation;
            if angle != 0. {
                sheet = sheet.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, win, _| {
                            let mut path = PathBuilder::stroke(px(1.));
                            for (i, p) in [[x, y], [x + b, y], [x + b, y + h], [x, y + h]]
                                .into_iter()
                                .enumerate()
                            {
                                let [u, v] = edges::around(p, [x + b / 2., y + h / 2.], angle);
                                let pt = bounds.origin + point(px(u), px(v));
                                if i == 0 {
                                    path.move_to(pt)
                                } else {
                                    path.line_to(pt)
                                }
                            }
                            path.close();
                            if let Ok(path) = path.build() {
                                win.paint_path(path, rgb(ACCENT))
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                );
            } else {
                sheet = sheet.child(
                    at(x - 1., y - 1.)
                        .w(px(b + 2.))
                        .h(px(h + 2.))
                        .border_1()
                        .border_color(rgb(ACCENT)),
                );
            }
            if !self.editing && self.s.sel.last() == Some(id) {
                for i in 0..3 {
                    for j in 0..3 {
                        if i == 1 && j == 1 {
                            continue;
                        }
                        let r = if i == 1 || j == 1 { 3. } else { 4. };
                        let [u, v] = edges::around(
                            [x + b * i as f32 / 2., y + h * j as f32 / 2.],
                            [x + b / 2., y + h / 2.],
                            angle,
                        );
                        sheet = sheet.child(
                            at(u - r, v - r)
                                .size(px(2. * r))
                                .rounded(px(1.5))
                                .bg(white())
                                .border_1()
                                .border_color(rgb(ACCENT)),
                        )
                    }
                }
            }
        }
        self.spacing_overlay(sheet, z)
    }
    fn sidebar(&mut self, w: &Window, cx: &Cx, delete_preview: bool) -> Div {
        let (pos, active) =
            self.ui
                .tab
                .sample(self.layers, self.ui.prefs.reduce, std::time::Instant::now());
        if active {
            w.request_animation_frame()
        }
        const WIDTH: f32 = 78.;
        let tab = |label, layers| {
            let mix = if layers { pos } else { 1. - pos };
            btn(cx, label, Cmd::Layers(layers), false)
                .w(px(WIDTH))
                .text_color(ink(0.68 + 0.32 * mix))
        };
        let mut list = col()
            .id(if self.layers {
                "layers-list"
            } else {
                "slides-list"
            })
            .overflow_y_scroll()
            .flex_1()
            .gap(px(if self.layers { 2. } else { 12. }))
            .px(px(GUTTER))
            .py(px(8.));
        if self.layers {
            let s = self.s.slide();
            list = list.track_scroll(&self.ui.tree.scroll);
            let selected = self.s.sel.last().copied();
            let reveal = selected.filter(|&id| Some(id) != self.ui.tree.revealed);
            self.ui.tree.revealed = selected;
            if let Some(id) = reveal {
                for parent in s.chain(id).into_iter().take_while(|&p| p != id) {
                    self.ui.folded.remove(&parent);
                }
            }
            let mut row_index = 0;
            self.ui.tree.bounds.borrow_mut().clear();
            let root_bounds = self.ui.tree.bounds.clone();
            list = list.child(
                row()
                    .relative()
                    .flex_shrink_0()
                    .h(px(26.))
                    .rounded(px(6.))
                    .gap(px(8.))
                    .px(px(6.))
                    .when(self.ui.tree.target == Some((Id::nil(), 0)), |d| {
                        d.bg(rgba(0x489aff44))
                    })
                    .child(icon("slide"))
                    .child(sub(format!("Slide {:02}", self.s.i + 1)))
                    .child(space())
                    .child(sub("Root"))
                    .id("layer-root")
                    .cursor_pointer()
                    .hover(|d| d.bg(ink(0.06)))
                    .on_click(cx.listener(|a, _, w, cx| a.run(Cmd::Clear, w, cx)))
                    .child(
                        at(0., 0.).size_full().child(
                            canvas(
                                move |b, _, _| {
                                    root_bounds.borrow_mut().insert(Id::nil(), b);
                                },
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        ),
                    ),
            );
            let mut stack: Vec<_> = s.nodes.iter().filter(|n| n.parent.is_none()).collect();
            while let Some(n) = stack.pop() {
                let id = n.id;
                row_index += 1;
                if reveal == Some(id) {
                    self.ui.tree.scroll.scroll_to_item(row_index);
                }
                let kids: Vec<_> = s.nodes.iter().filter(|v| v.parent == Some(id)).collect();
                let has = !kids.is_empty();
                let fold = self.ui.folded.contains(&id);
                if !fold {
                    stack.extend(kids)
                }
                let bounds = self.ui.tree.bounds.clone();
                let zone = self.ui.tree.target.filter(|t| t.0 == id).map(|t| t.1);
                let rename = self.ui.tree.rename.as_ref().filter(|v| v.0 == id);
                list = list.child(
                    row()
                        .relative()
                        .h(px(28.))
                        .group("layer-row")
                        .child(
                            at(0., 0.).size_full().child(
                                canvas(
                                    move |b, _, _| {
                                        bounds.borrow_mut().insert(id, b);
                                    },
                                    |_, _, _, _| {},
                                )
                                .size_full(),
                            ),
                        )
                        .when(zone == Some(0), |d| d.bg(rgba(0x489aff52)))
                        .when(zone == Some(-1) || zone == Some(1), |d| {
                            d.child(
                                at(0., if zone == Some(-1) { 0. } else { 26. })
                                    .w_full()
                                    .h(px(2.))
                                    .bg(rgb(ACCENT)),
                            )
                        })
                        .gap(px(2.))
                        .flex_shrink_0()
                        .pl(px(((s.chain(id).len() - 1) * 12).min(60) as f32))
                        .rounded(px(R))
                        .when(self.s.sel.contains(&id), |d| d.bg(rgba(0x489aff30)))
                        .child(if has {
                            tool(cx, if fold { "right" } else { "down" }, Cmd::Fold(id))
                                .w(px(20.))
                                .px_0()
                                .into_any_element()
                        } else {
                            div().w(px(20.)).into_any_element()
                        })
                        .child(
                            plate(false)
                                .id(SharedString::from(id.to_string()))
                                .flex_1()
                                .min_w_0()
                                .px(px(3.))
                                .justify_start()
                                .child(icon(kind_icon(n.kind)))
                                .child(
                                    div()
                                        .truncate()
                                        .when(rename.is_some(), |d| d.bg(rgba(0x489aff55)))
                                        .child(rename.map_or_else(
                                            || n.name(),
                                            |(_, v, all)| {
                                                if *all { v.clone() } else { format!("{v}│") }
                                            },
                                        )),
                                )
                                .when(s.blocked(id, true), |d| d.opacity(0.4))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |a, e: &MouseDownEvent, w, cx| {
                                        if e.click_count >= 2 {
                                            a.run(Cmd::Rename(id), w, cx);
                                            return;
                                        }
                                        if !a.s.slide().blocked(id, true) {
                                            if e.modifiers.shift || e.modifiers.platform {
                                                a.run(Cmd::ToggleLayer(id),w,cx);return;
                                            }
                                            a.run(Cmd::Pick(id), w, cx);
                                            a.drag = Some((
                                                Drag::Layer(id),
                                                e.position.x.into(),
                                                e.position.y.into(),
                                                a.s.clone(),
                                            ))
                                        }
                                    }),
                                )
                                .tooltip(|_, cx| {
                                    cx.new(|_| {
                                        Hint("⇧ Click to select more   ·   Drag to move   ·   Double-click to rename".into())
                                    })
                                    .into()
                                }),
                        )
                        .child(
                            tool(cx, if n.locked { "lock" } else { "unlock" }, Cmd::Lock(id))
                                .when(!n.locked && !self.s.sel.contains(&id),|d|d.opacity(0.28).group_hover("layer-row",|h|h.opacity(1.)))
                                .px(px(5.)),
                        )
                        .child(
                            tool(
                                cx,
                                if n.hidden { "eye-off" } else { "eye" },
                                Cmd::Visible(id),
                            ).when(!n.hidden && !self.s.sel.contains(&id),|d|d.opacity(0.38).group_hover("layer-row",|h|h.opacity(1.)))
                            .px(px(5.)),
                        ),
                )
            }
        }
        let list = if self.layers {
            list.when(self.s.slide().nodes.is_empty(), |d| {
                d.child(
                    col()
                        .mt(px(14.))
                        .gap(px(8.))
                        .child(sub("No layers yet"))
                        .child(
                            button(cx, "text", "Add text", Cmd::Insert(Kind::Text), false)
                                .justify_start()
                                .child(space())
                                .child(keycap("T")),
                        )
                        .child(
                            button(cx, "square-plus", "Insert", Cmd::More, false)
                                .justify_start()
                                .child(space())
                                .child(keycap("I")),
                        ),
                )
            })
            .into_any_element()
        } else {
            self.ui.slide_bounds.borrow_mut().clear();
            let active = self.active_slides();
            let count = self.s.doc.slides.len();
            if self.ui.last_thumb != Some(self.s.i) {
                self.ui
                    .slide_scroll
                    .scroll_to_item(self.s.i, ScrollStrategy::Center);
                self.ui.last_thumb = Some(self.s.i);
            }
            let thumb_scale = (LEFT - 2. * GUTTER - 34.) / 1280.;
            uniform_list("slide-thumbnails",count,cx.processor(move|editor,range:std::ops::Range<usize>,_,cx|{
                range.map(|i| {
                    let s = &editor.s.doc.slides[i];
                    let is_current = i == editor.s.i;
                    let is_sel = active.contains(&i);
                    let will_delete = delete_preview && is_sel;
                    let bounds_ref = editor.ui.slide_bounds.clone();
                    let drop_before = editor.ui.slide_drop == Some(i);
                    let drop_after = i + 1 == count && editor.ui.slide_drop == Some(count);
                    let trans_label = motion::caption(s.transition);
                    div()
                        .relative()
                        .px(px(GUTTER))
                        .py(px(5.))
                        .when(drop_before, |d| {
                            d.child(
                                at(GUTTER, 0.)
                                    .w(px(LEFT - 2. * GUTTER))
                                    .h(px(2.))
                                    .rounded(px(1.))
                                    .bg(rgb(ACCENT)),
                            )
                        })
                        .when(drop_after, |d| {
                            d.child(
                                at(GUTTER, (720. * thumb_scale) + 14.)
                                    .w(px(LEFT - 2. * GUTTER))
                                    .h(px(2.))
                                    .rounded(px(1.))
                                    .bg(rgb(ACCENT)),
                            )
                        })
                        .child(
                            row()
                                .id(("slide", i))
                                .relative()
                                .w_full()
                                .gap(px(8.))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .tooltip(move |_, cx| {
                                    cx.new(|_| {
                                        Hint(format!(
                                            "Slide {}{}  ·  Drag to reorder  ·  ⇧/⌘ multi-select",
                                            i + 1,trans_label.map(|l|format!("  ·  {l}")).unwrap_or_default()
                                        ))
                                    })
                                    .into()
                                })
                                .child(
                                    at(0., 0.).size_full().child(
                                        canvas(
                                            move |b, _, _| {
                                                bounds_ref.borrow_mut().insert(i, b);
                                            },
                                            |_, _, _, _| {},
                                        )
                                        .size_full(),
                                    ),
                                )
                                .child(
                                    col()
                                        .w(px(18.))
                                        .items_center()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_center()
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(if will_delete {
                                                    0xff9991
                                                } else if is_current {
                                                    ACCENT
                                                } else if is_sel {
                                                    TEXT
                                                } else {
                                                    MUTED
                                                }))
                                                .child(format!("{:02}", i + 1)),
                                        )
                                        .when(will_delete, |d| d.child(icon("trash").size(px(12.)).text_color(rgb(0xff9991))))
                                        .when_some(trans_label,|d,label| d.child(icon(match label {"Push"=>"move", "Smart"=>"sparkles",_=>"layers"}).size(px(12.)).text_color(rgb(if label=="Smart"{ACCENT}else{MUTED}))))
                                        .when(s.hidden, |d| {
                                            d.child(
                                                icon("eye-off")
                                                    .size(px(11.))
                                                    .text_color(rgb(MUTED)),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .p(px(2.))
                                        .border_2()
                                        .rounded(px(9.))
                                        .border_color(if will_delete {
                                            rgb(0xff9991).into()
                                        } else if is_current {
                                            rgb(ACCENT).into()
                                        } else if is_sel {
                                            rgba(0x68a6ffaa).into()
                                        } else {
                                            ink(0.)
                                        })
                                        .when(!is_sel, |d| d.hover(|h| h.border_color(ink(0.34))))
                                        .when(s.hidden, |d| d.opacity(0.4))
                                        .child(
                                            div().rounded(px(5.)).overflow_hidden().child(
                                                editor.paint_slide(s, thumb_scale, false, true),
                                            ),
                                        )
                                        ,
                                )
                                .on_mouse_down(MouseButton::Left,cx.listener(move |a,e,w,cx| a.slide_pointer(i,e,w,cx)))
                                .on_mouse_down(MouseButton::Right,cx.listener(move |a,e,w,cx| a.slide_pointer(i,e,w,cx))),
                        )
                }).collect()
            })).flex_1().w_full().py(px(4.)).track_scroll(self.ui.slide_scroll.clone())
                .into_any_element()
        };
        let smart_breaks = if !self.layers {
            self.ui
                .slide_drop
                .map(|slot| {
                    self.s
                        .doc
                        .smart_breaks_after_move(&self.active_slides(), slot)
                })
                .unwrap_or_default()
        } else {
            vec![]
        };
        col()
            .w(px(LEFT))
            .flex_shrink_0()
            .h_full()
            .child(
                row()
                    .px(px(GUTTER))
                    .h(px(PANEL))
                    .flex_shrink_0()
                    .gap(px(4.))
                    .child(
                        segment()
                            .relative()
                            .child(
                                at(2. + (WIDTH + 2.) * pos, 2.)
                                    .w(px(WIDTH))
                                    .h(px(TAB))
                                    .rounded(px(R))
                                    .bg(ink(0.1)),
                            )
                            .child(tab("Slides", false))
                            .child(tab("Layers", true)),
                    )
                    .child(space())
                    .when(!self.layers, |d| {
                        d.child(tool(cx, "grid", Cmd::ToggleSlideGrid))
                    })
                    .child(sub(format!(
                        "{}",
                        if self.layers {
                            self.s.slide().nodes.len()
                        } else {
                            self.s.doc.slides.len()
                        }
                    ))),
            )
            .child(list)
            .when(!smart_breaks.is_empty(), |d| {
                let lbl = smart_breaks
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                d.child(
                    row()
                        .mx(px(GUTTER))
                        .mb(px(4.))
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(rgba(0x4a3010ff))
                        .border_1()
                        .border_color(rgba(0xd9770688))
                        .text_size(px(11.))
                        .text_color(rgb(0xfde68a))
                        .child(format!("Smart → Fade (slide {lbl})")),
                )
            })
            .child(
                row()
                    .px(px(GUTTER))
                    .h(px(48.))
                    .flex_shrink_0()
                    .gap(px(4.))
                    .child(
                        button(cx, "add", "New slide", Cmd::New, true)
                            .flex_1()
                            .h(px(30.)),
                    )
                    .when(!self.layers, |d| {
                        let can_delete = self.active_slides().len() < self.s.doc.slides.len();
                        d.child(tool(cx, "copy", Cmd::DupSlide))
                            .child(if can_delete {
                                tool(cx, "trash", Cmd::DelSlide)
                            } else {
                                row()
                                    .id("trash-disabled")
                                    .justify_center()
                                    .rounded(px(R))
                                    .size(px(CONTROL))
                                    .flex_shrink_0()
                                    .opacity(0.35)
                                    .cursor_default()
                                    .child(icon("trash"))
                                    .tooltip(|_, cx| {
                                        cx.new(|_| Hint("Keep at least one slide".into())).into()
                                    })
                            })
                    })
                    .when(self.layers, |d| {
                        d.when_some(self.s.sel.last().copied(), |d, id| {
                            d.child(tool(cx, "pencil", Cmd::Rename(id)))
                                .child(tool(cx, "back", Cmd::Order(false)))
                                .child(tool(cx, "front", Cmd::Order(true)))
                        })
                    }),
            )
    }
}
impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        use Cmd::*;
        self.ui.typing.sys = Some(w.text_system().clone());
        self.ui.layouts.resize(self.s.doc.slides.len(), None);
        for (s, key) in self.s.doc.slides.iter_mut().zip(&mut self.ui.layouts) {
            s.layout_if_changed(key, |n| measure(n, w));
        }
        self.ui.pictures.begin_frame(w, cx);
        let sz = w.viewport_size();
        let width = f32::from(sz.width);
        let height = f32::from(sz.height);
        let side = !self.hide && !self.play;
        let l = if side { LEFT } else { 0. };
        let banner = self.safety_banner(cx);
        let t = self.canvas_top();
        let cw = width - l - if side { RIGHT } else { 0. };
        let ch = height - t;
        if let Some(c) = self.ui.camera {
            if self.drag.is_none()
                && !self.play
                && !self.ui.prefs.reduce
                && let Some(point) = c.sample(std::time::Instant::now())
            {
                (self.zoom, self.pan) = point;
                w.request_animation_frame();
            } else {
                if self.drag.is_none() {
                    (self.zoom, self.pan) = c.goal;
                }
                self.ui.camera = None;
            }
        }
        let (z, x, y) = if self.play {
            let z = (width / 1280.).min(height / 720.);
            (z, (width - 1280. * z) / 2., (height - 720. * z) / 2.)
        } else {
            slide_geometry(cw, ch, self.zoom, self.pan)
        };
        let ox = l + x;
        let oy = t + y;
        let delete_preview = self.slide_delete_preview(w, w.mouse_position());
        self.ui.typing.origin = [ox, oy];
        self.ui.typing.zoom = z;
        let root = col()
            .size_full()
            .track_focus(&self.focus)
            .bg(rgba(if self.ui.prefs.solid {
                0x1e1e1eff
            } else {
                SHELL
            }))
            .text_color(rgb(TEXT))
            .text_size(px(SIZE))
            .when(self.editing && !self.ui.typing.menu, |d| {
                let editor = cx.entity();
                let focus = self.focus.clone();
                d.child(
                    at(0., 0.).size_full().child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, w, cx| {
                                w.handle_input(
                                    &focus,
                                    ElementInputHandler::new(bounds, editor.clone()),
                                    cx,
                                )
                            },
                        )
                        .size_full(),
                    ),
                )
            })
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(|a, e: &KeyUpEvent, _, cx| {
                if e.keystroke.key == "space" && a.ui.space_pan {
                    a.ui.space_pan = false;
                    cx.notify();
                }
            }))
            .on_mouse_move(
                cx.listener(move |a, e: &MouseMoveEvent, _, cx| a.motion(e, z, ox, oy, cx)),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|a, _, _, cx| a.finish(cx)))
            .on_mouse_up(MouseButton::Middle, cx.listener(|a, _, _, cx| a.finish(cx)));
        let narrow = width < NARROW;
        if self.ui.home || self.ui.settings {
            return root
                .child(self.titlebar(cx, narrow))
                .child(entrance(
                    self.lounge(cx, width),
                    format!("screen-{}-{}", self.ui.settings, self.ui.category).into(),
                    self.ui.prefs.reduce,
                ))
                .when(self.ui.palette.is_some(), |d| {
                    d.child(self.overlay(cx, height))
                })
                .when(self.ui.conflict.is_some(), |d| {
                    d.child(self.conflict_modal(cx, height))
                })
                .when(self.ui.quit_guard.is_some(), |d| {
                    d.child(self.quit_modal(cx, height))
                })
                .into_any_element();
        }
        if self.play {
            let now = std::time::Instant::now();
            if let Some(f) = self.ui.anim
                && f.finished(now)
            {
                self.ui.anim = None;
                if self.ui.queued {
                    self.navigate(if f.forward { 1 } else { -1 }, now);
                }
            }
            let elapsed = self
                .ui
                .present_hud
                .map_or(2., |t| t.elapsed().as_secs_f32());
            let show_hud = elapsed < 1.8;
            let hud_alpha = if self.ui.prefs.reduce {
                1.
            } else {
                motion::panel(((1.8 - elapsed) / 0.32).clamp(0., 1.))
            };
            if show_hud && hud_alpha < 1. {
                w.request_animation_frame()
            }
            if let Some(whiteout) = self.ui.blackout {
                return root
                    .bg(if whiteout { white() } else { black() })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|a, _, _, cx| {
                            a.ui.blackout = None;
                            a.ui.present_hud = Some(std::time::Instant::now());
                            cx.notify();
                        }),
                    )
                    .into_any_element();
            }
            let sheet = self.transition_frame(z, self.ui.anim, false, w);
            return root
                .bg(black())
                .child(at(x, y).child(sheet))
                .when(!self.ui.jump_buf.is_empty(), |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom(px(28.))
                            .left_0()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(
                                row()
                                    .px(px(14.))
                                    .py(px(8.))
                                    .rounded(px(9.))
                                    .bg(rgba(0x18191ee6))
                                    .border_1()
                                    .border_color(ink(0.16))
                                    .text_size(px(14.))
                                    .text_color(white())
                                    .child(format!("Go to slide: {}  ↵", self.ui.jump_buf)),
                            ),
                    )
                })
                .when(self.ui.jump_buf.is_empty() && show_hud, |d| {
                    d.child(
                        div()
                            .absolute()
                            .right(px(20.))
                            .opacity(hud_alpha)
                            .bottom(px(12. + 6. * hud_alpha))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(7.))
                            .bg(rgba(0x18191ecc))
                            .text_size(px(12.))
                            .text_color(ink(0.85))
                            .child(format!(
                                "{} / {}{}",
                                self.s.i + 1,
                                self.s.doc.slides.len(),
                                if self.s.slide().hidden {
                                    "  ·  Hidden"
                                } else {
                                    ""
                                }
                            )),
                    )
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|a, _, w, cx| a.run(Next(1), w, cx)),
                )
                .into_any_element();
        }
        if self
            .ui
            .preview
            .is_some_and(|t| t.elapsed().as_secs_f32() >= self.s.slide().duration)
        {
            self.ui.preview = None;
        }
        let bar = self.titlebar(cx, narrow);
        let tools = self.dock(cx, cw);
        let allow_drop = self.ui.photos.is_none()
            && self.ui.library.is_none()
            && self.ui.finder.is_none()
            && self.ui.palette.is_none()
            && self.ui.draft.is_none();
        let destination = move |s: &State, pt: Point<Pixels>, count: usize| {
            if count > 1 {
                return import::Destination::New([
                    (f32::from(pt.x) - ox) / z,
                    (f32::from(pt.y) - oy) / z,
                ]);
            }
            s.drop_destination((f32::from(pt.x) - ox) / z, (f32::from(pt.y) - oy) / z)
        };
        let stage = div()
            .when(allow_drop, |d| {
                d.on_drag_move(cx.listener(|a, e: &DragMoveEvent<ExternalPaths>, _, cx| {
                    a.ui.drop_count = e.drag(cx).paths().len();
                    cx.notify()
                }))
                .on_drop(cx.listener(move |a, files: &ExternalPaths, w, cx| {
                    a.editing = false;
                    a.ui.typing.drag = false;

                    let dest = destination(&a.s, w.mouse_position(), files.paths().len());
                    a.import_images(
                        files
                            .paths()
                            .iter()
                            .cloned()
                            .map(import::Source::File)
                            .collect(),
                        dest,
                        cx,
                    );
                }))
            })
            .flex_1()
            .relative()
            .h_full()
            .bg(rgb(CANVAS))
            .rounded(px(12.))
            .overflow_hidden()
            .child(
                at(0., 0.).size_full().child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, w, _| {
                            let step = 20.;
                            for ix in 0..(cw / step) as usize {
                                let dx = (cw % step) * 0.5 + 10. + ix as f32 * step;
                                for iy in 0..(ch / step) as usize {
                                    let dy = (ch % step) * 0.5 + 10. + iy as f32 * step;
                                    if dx > x && dx < x + 1280. * z && dy > y && dy < y + 720. * z {
                                        continue;
                                    }
                                    w.paint_quad(fill(
                                        Bounds::new(
                                            bounds.origin + point(px(dx), px(dy)),
                                            size(px(1.), px(1.)),
                                        ),
                                        rgba(DOT),
                                    ));
                                }
                            }
                        },
                    )
                    .size_full(),
                ),
            )
            .child(at(x, y).shadow_lg().child(self.transition_frame(
                z,
                self.ui.preview.map(|t| {
                    motion::Flight::new(
                        self.previous_visible().unwrap_or(self.s.i),
                        self.s.i,
                        true,
                        self.s.slide().duration,
                        t,
                    )
                }),
                true,
                w,
            )))
            .when(
                self.ui.crop.is_none()
                    && (!self.s.sel.is_empty() || self.ui.marquee.is_some())
                    && self
                        .ui
                        .preview
                        .is_none_or(|t| t.elapsed().as_secs_f32() >= self.s.slide().duration),
                |d| d.child(at(x, y).child(self.handles(z))),
            )
            .when_some(
                self.ui
                    .tree
                    .hovered
                    .filter(|_| self.ui.tree.picking && self.ui.menu.is_some()),
                |d, id| {
                    if let Some(n) = self.s.slide().nodes.iter().find(|n| n.id == id) {
                        let [a, b, w, h] = self.s.slide().visible_bounds(n);
                        d.child(
                            at(x + a * z, y + b * z)
                                .w(px(w * z))
                                .h(px(h * z))
                                .border_2()
                                .border_color(rgb(ACCENT))
                                .bg(rgba(0x68a6ff18)),
                        )
                    } else {
                        d
                    }
                },
            )
            .when(self.ui.crop.is_some(), |d| {
                d.child(at(x, y).child(self.crop_overlay(z)))
            })
            .when(allow_drop && cx.has_active_drag(), |d| {
                let pt = w.mouse_position();
                let (mx, my) = (f32::from(pt.x) - l, f32::from(pt.y) - t);
                if mx < 0. || mx >= cw || my < 0. || my >= ch {
                    return d;
                }
                let (r, label) = match destination(&self.s, pt, self.ui.drop_count) {
                    import::Destination::Layer(id) => (
                        self.s.slide().world(self.s.slide().get(id)),
                        if self.s.slide().get(id).fill.image.is_some() {
                            "Replace image"
                        } else {
                            "Mask image"
                        },
                    ),
                    _ => (
                        [0., 0., 1280., 720.],
                        if self.ui.drop_count > 1 {
                            "Place images"
                        } else {
                            "Place image"
                        },
                    ),
                };
                d.child(
                    at(x + r[0] * z, y + r[1] * z)
                        .w(px(r[2] * z))
                        .h(px(r[3] * z))
                        .border_2()
                        .border_color(rgb(ACCENT))
                        .bg(rgba(0x438cff1a)),
                )
                .child(
                    at(
                        (mx + 14.).min((cw - 134.).max(0.)),
                        (my + 16.).min(ch - 38.),
                    )
                    .child(
                        row()
                            .h(px(28.))
                            .px(px(10.))
                            .gap(px(6.))
                            .rounded(px(R))
                            .bg(rgb(SELECTED))
                            .text_color(white())
                            .text_size(px(12.))
                            .child(icon("image").text_color(white()))
                            .child(label),
                    ),
                )
            })
            .when_some(self.ui.snap_lines[0], |d, g| {
                d.child(at(x + g * z, y).w(px(1.)).h(px(720. * z)).bg(rgb(0xf35088)))
            })
            .when_some(self.ui.snap_lines[1], |d, g| {
                d.child(
                    at(x, y + g * z)
                        .h(px(1.))
                        .w(px(1280. * z))
                        .bg(rgb(0xf35088)),
                )
            })
            .child(
                div()
                    .absolute()
                    .size_full()
                    .on_scroll_wheel(cx.listener(move |a, e: &ScrollWheelEvent, _, cx| {
                        let d = e.delta.pixel_delta(px(14.));
                        if let Some(frame) = a.image_frame().filter(|_| a.ui.crop.is_some())
                            && let Some(edit) = &mut a.ui.crop
                        {
                            let pt = frame.local(
                                (f32::from(e.position.x) - ox) / z,
                                (f32::from(e.position.y) - oy) / z,
                            );
                            if edit.gesture.is_none() && f32::from(d.y) != 0. {
                                edit.placement = frame.zoom(
                                    edit.placement,
                                    (f32::from(d.y) * 0.004).clamp(-0.45, 0.45).exp(),
                                    if frame.contains(pt) {
                                        pt
                                    } else {
                                        frame.center()
                                    },
                                );
                                cx.notify()
                            }
                            return;
                        }
                        if a.drag.is_some() {
                            return;
                        }
                        a.ui.camera = None;
                        if e.modifiers.platform || e.modifiers.control {
                            let anchor = [
                                f32::from(e.position.x) - l - cw * 0.5,
                                f32::from(e.position.y) - t - (ch - TOOL_AREA) * 0.5,
                            ];
                            a.zoom_at((f32::from(d.y) * 0.01).exp(), anchor, z / a.zoom);
                        } else {
                            a.pan[0] += f32::from(d.x);
                            a.pan[1] += f32::from(d.y)
                        }
                        cx.notify()
                    }))
                    .when(self.editing, |d| d.cursor_text())
                    .when(self.ui.tool.is_some(), |d| d.cursor_crosshair())
                    .when(self.ui.hand || self.ui.space_pan, |d| {
                        d.cursor(CursorStyle::OpenHand)
                    })
                    .when(matches!(self.drag, Some((Drag::Pan, ..))), |d| {
                        d.cursor(CursorStyle::ClosedHand)
                    })
                    .when_some(self.active_grip(), |d, g| {
                        d.cursor(if g.side % 2 == 0 {
                            CursorStyle::ResizeLeftRight
                        } else {
                            CursorStyle::ResizeUpDown
                        })
                    })
                    .when(self.ui.drop_preview, |d| d.cursor(CursorStyle::ClosedHand))
                    .when_some(self.ui.crop, |d, edit| {
                        let Some(frame) = self.image_frame() else {
                            return d;
                        };
                        let [a, b, w, h] = frame.rect.map(|v| v * z);
                        let d = d.child(at(x + a, y + b).w(px(w)).h(px(h)).cursor(
                            if edit.gesture.is_some() {
                                CursorStyle::ClosedHand
                            } else {
                                CursorStyle::OpenHand
                            },
                        ));
                        edge_cursors(d, x + a, y + b, w, h)
                    })
                    .when(
                        self.ui.crop.is_none()
                            && !self.editing
                            && !self.ui.hand
                            && !self.ui.space_pan
                            && self.ui.tool.is_none()
                            && self.active_grip().is_none()
                            && !self.ui.drop_preview,
                        |d| {
                            if let Some((grip @ (Drag::Size(..) | Drag::Rotate), ..)) = self.drag {
                                return d.cursor(edges::cursor(
                                    grip,
                                    self.s.selected().map_or(0., |n| n.rotation),
                                ));
                            }
                            if self.drag.is_none() && self.s.selected().is_some() {
                                d.when_some(self.ui.edge_cursor, |d, c| d.cursor(c))
                            } else {
                                d
                            }
                        },
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |a, e, _, cx| a.down(e, ox, oy, z, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |a, e, _, cx| a.down(e, ox, oy, z, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |a, e, _, cx| a.down(e, ox, oy, z, cx)),
                    ),
            )
            .when(
                self.s.slide().nodes.is_empty()
                    && self.ui.tool.is_none()
                    && self.ui.photo_tool.is_none()
                    && self.ui.crop.is_none()
                    && !self.ui.hand
                    && !self.ui.space_pan
                    && !self.ui.drop_preview
                    && !self.editing
                    && y + 720. * z + 42. < ch - TOOL_AREA,
                |d| {
                    d.child(
                        at(0., y + 720. * z + 12.)
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(
                                row().occlude().gap(px(4.)).text_size(px(12.)).children(
                                    [
                                        ("Text", "T", Insert(Kind::Text)),
                                        ("Shape", "S", Commands(true)),
                                        ("Insert", "I", More),
                                    ]
                                    .into_iter()
                                    .map(
                                        |(label, key, cmd)| {
                                            btn(cx, label, cmd, false).child(keycap(key))
                                        },
                                    ),
                                ),
                            ),
                    )
                },
            )
            .child(
                at(0., ch - FOOTER - DOCK_HEIGHT - GAP)
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(entrance(
                        tools.occlude(),
                        if self.ui.crop.is_some() {
                            "image-tools".into()
                        } else {
                            "dock".into()
                        },
                        self.ui.prefs.reduce,
                    )),
            )
            .child(
                at(0., ch - FOOTER).occlude().w_full().child(
                    row()
                        .pl(px(GUTTER))
                        .pr(px(GUTTER - (CONTROL - ICON) / 2.))
                        .h(px(FOOTER))
                        .gap(px(4.))
                        .text_size(px(11.))
                        .text_color(rgb(MUTED))
                        .child(
                            if !self.s.sel.is_empty()
                                && self.ui.crop.is_none()
                                && self.ui.tool.is_none()
                                && self.ui.photo_tool.is_none()
                                && !self.ui.drop_preview
                                && !self.editing
                                && self.active_grip().is_none()
                                && !self.s.selected().is_some_and(|n| n.kind.block())
                            {
                                self.layer_path(cx, cw).into_any_element()
                            } else {
                                let status: String = if self.ui.crop.is_some() {
                                    if cw < 490. {
                                        "Edit image".to_string()
                                    } else {
                                        "Drag to move   ·   Scroll to zoom   ·   Esc to cancel"
                                            .to_string()
                                    }
                                } else if self.ui.photo_tool.is_some() {
                                    if cw < 490. {
                                        "Place photo".into()
                                    } else {
                                        "Click or drag to place photo   ·   Esc".into()
                                    }
                                } else if self.ui.drop_preview {
                                    if cw < 490. {
                                        "Esc to cancel".into()
                                    } else {
                                        "Release to place   ·   Esc to cancel".into()
                                    }
                                } else if let Some(g) = self.active_grip() {
                                    if cw < 490. {
                                        "⇧ Step 10".into()
                                    } else if g.side < 4 {
                                        "⌥ Adjust one side   ·   ⇧ Step 10   ·   Esc to cancel"
                                            .into()
                                    } else {
                                        "Drag to adjust gap   ·   ⇧ Step 10   ·   Esc to cancel"
                                            .into()
                                    }
                                } else if self.editing {
                                    if cw < 490. {
                                        "Editing text".into()
                                    } else {
                                        "Editing text   ·   Esc to finish".into()
                                    }
                                } else if let Some(k) = self.ui.tool.filter(|k| k.block()) {
                                    if cw < 490. {
                                        format!("Drag to place {k:?}")
                                    } else {
                                        format!("{k:?}  ·  Drag to place  ·  ↵ Edit  ·  Esc")
                                    }
                                } else if self.s.selected().is_some_and(|n| n.kind.block()) {
                                    if cw < 490. {
                                        "↵ Edit".into()
                                    } else {
                                        "Double-click or press Enter to edit".into()
                                    }
                                } else {
                                    format!("Slide {} of {}", self.s.i + 1, self.s.doc.slides.len())
                                };
                                div().min_w_0().truncate().child(status).into_any_element()
                            },
                        )
                        .child(space())
                        .child(button(cx, "columns", "", Columns, self.ui.columns))
                        .child(
                            plate(!self.ui.prefs.no_snap)
                                .id("snapping")
                                .px(px(6.))
                                .child(icon("magnet").text_color(rgb(if self.ui.prefs.no_snap {
                                    MUTED
                                } else {
                                    ACCENT
                                })))
                                .when(cw > 490., |d| {
                                    d.child(if self.ui.prefs.no_snap {
                                        "Snap off"
                                    } else {
                                        "Snap on"
                                    })
                                })
                                .tooltip(|_, cx| {
                                    cx.new(|_| Hint("Snapping   ⇧S   ·   Hold ⌥ to pause".into()))
                                        .into()
                                })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|a, _, w, cx| {
                                        cx.stop_propagation();
                                        a.run(Pref(4), w, cx)
                                    }),
                                ),
                        )
                        .child(sep())
                        .child(tool(cx, "minus", Zoom(0.8)))
                        .child(
                            plate(self.ui.zoom_menu)
                                .id("fit-percent")
                                .px_0()
                                .w(px(42.))
                                .child(format!("{:.0}%", z * 100.))
                                .tooltip(|_, cx| {
                                    cx.new(|_| {
                                        Hint(
                                            "Zoom options   ·   ⌘ scroll to zoom at pointer".into(),
                                        )
                                    })
                                    .into()
                                })
                                .on_click(cx.listener(|a, _, _, cx| {
                                    a.ui.zoom_menu = !a.ui.zoom_menu;
                                    cx.notify()
                                })),
                        )
                        .child(tool(cx, "add", Zoom(1.25)))
                        .child(sep())
                        .child(tool(cx, "fit", Fit)),
                ),
            );
        let stage = if self.editing
            && !self.range().is_empty()
            && let Some(n) = self.s.selected()
        {
            let [tx, ty, tw, th] = self.s.slide().world(n);
            let left = (x + (tx + tw / 2.) * z - 67.).clamp(8., cw - 142.);
            let top = if y >= 52. && (ty * z < 54. || cw < 490.) {
                y - 46.
            } else if y + ty * z >= 52. {
                y + ty * z - 48.
            } else {
                y + (ty + th) * z + 10.
            };
            let bubble = self
                .type_controls(cx, n, true)
                .occlude()
                .p(px(5.))
                .rounded(px(11.))
                .shadow_lg()
                .bg(rgb(0x25262b))
                .border_1()
                .border_color(ink(0.16));
            stage.child(
                at(left, top.clamp(6., ch - TOOL_AREA - 46.)).child(entrance(
                    bubble,
                    "text-tools".into(),
                    self.ui.prefs.reduce,
                )),
            )
        } else {
            stage
        };

        if !side || self.layers || self.ui.home || self.ui.slide_grid {
            self.ui.last_thumb = None;
        }
        self.ui.fields.borrow_mut().clear();
        self.ui.field_bounds.borrow_mut().clear();
        let kind = self.s.selected().map(|n| (n.kind, self.s.sel.len() > 1));
        if kind != self.ui.inspect_kind {
            self.ui.inspector_scroll = Default::default();
            self.ui.inspect_kind = kind;
        }
        let body = if self.ui.slide_grid {
            entrance(
                self.slide_grid_view(cx, width, delete_preview),
                "overview".into(),
                self.ui.prefs.reduce,
            )
        } else {
            row()
                .flex_1()
                .min_h_0()
                .when(side, |d| d.child(self.sidebar(w, cx, delete_preview)))
                .child(stage)
                .when(side, |d| d.child(self.inspect(cx)))
                .into_any_element()
        };
        root.child(bar)
            .when_some(banner, |d, b| d.child(b))
            .child(body)
            .when(
                side && !self.layers && !self.ui.slide_grid && !self.ui.slide_focus,
                |d| {
                    let editor = cx.entity().downgrade();
                    d.child(at(0., 0.).child(canvas(
                        |_, _, _| (),
                        move |_, _, w, _| {
                            // The dock and footer can occlude the editor's mouse-move handler.
                            w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                                if phase.capture()
                                    && let Some(editor) = editor.upgrade()
                                    && editor.read(cx).slide_delete_preview(w, e.position)
                                        != delete_preview
                                {
                                    cx.notify(editor.entity_id());
                                }
                            });
                        },
                    )))
                },
            )
            .when_some(self.ui.deleted_slides, |d, (count, _)| {
                d.child(
                    at(0., t + 12.).w_full().flex().justify_center().child(
                        row()
                            .occlude()
                            .gap(px(8.))
                            .pl(px(12.))
                            .pr(px(6.))
                            .py(px(4.))
                            .rounded(px(9.))
                            .border_1()
                            .border_color(ink(0.14))
                            .bg(rgba(FLOAT))
                            .shadow_lg()
                            .child(format!("Slides deleted · {count}"))
                            .child(btn(cx, "Undo", Undo, false)),
                    ),
                )
            })
            .when(self.ui.zoom_menu, |d| {
                let mut options = vec![("Fit slide", Fit)];
                if !self.s.sel.is_empty() {
                    options.push(("Zoom to selection", FocusSelection));
                }
                options.extend([
                    ("50%", Scale(50)),
                    ("100%", Scale(100)),
                    ("200%", Scale(200)),
                    ("400%", Scale(400)),
                ]);
                let top = height - FOOTER - 20. - options.len() as f32 * 30.;
                d.child(self.context_menu(cx, options, [l + cw - 232., top], [width, height]))
            })
            .when(self.ui.photos.is_some(), |d| d.child(self.photo_panel(cx)))
            .when(self.ui.library.is_some(), |d| d.child(self.icon_panel(cx)))
            .when(self.ui.draft.is_some(), |d| {
                d.child(self.block_modal(cx, width, height))
            })
            .when_some(self.ui.slide_menu, |d, (mx, my, idx)| {
                let hidden = self.s.doc.slides.get(idx).is_some_and(|s| s.hidden);
                let selected = self.active_slides().len();
                let mut items = vec![
                    ("New slide", New),
                    (
                        if selected > 1 {
                            "Duplicate selected"
                        } else {
                            "Duplicate slide"
                        },
                        DupSlide,
                    ),
                    ("Smart duplicate", SmartCopy),
                    (
                        if hidden {
                            "Show in presentation"
                        } else {
                            "Hide in presentation"
                        },
                        ToggleSlideHidden(Some(idx)),
                    ),
                ];
                if selected == 1
                    && self
                        .s
                        .doc
                        .slides
                        .get(idx)
                        .is_some_and(|s| !s.nodes.is_empty())
                {
                    items.push(("Clear slide", ClearSlide));
                }
                if selected < self.s.doc.slides.len() {
                    items.push((
                        if selected > 1 {
                            "Delete selected"
                        } else {
                            "Delete slide"
                        },
                        DelSlide,
                    ));
                }
                d.child(self.context_menu(cx, items, [mx, my], [width, height]))
            })
            .when_some(self.ui.menu, |d, (x, y)| {
                let world_pt = [(x - ox) / z, (y - oy) / z];
                if self.ui.tree.picking {
                    return d.child(self.layer_picker(cx, [x, y], [width, height], world_pt));
                }
                let items = if self.s.sel.is_empty() {
                    let mut list = vec![
                        ("New slide", New),
                        ("Duplicate slide", DupSlide),
                        ("Smart duplicate", SmartCopy),
                        (
                            if self.s.slide().hidden {
                                "Show in presentation"
                            } else {
                                "Hide in presentation"
                            },
                            ToggleSlideHidden(Some(self.s.i)),
                        ),
                        ("Fit slide", Fit),
                    ];
                    if self.ui.clipboard.is_some() {
                        list.insert(0, ("Paste here", PasteLayers(Some(world_pt))));
                    }
                    if !self.s.slide().nodes.is_empty() {
                        list.push(("Clear slide", ClearSlide));
                    }
                    list
                } else {
                    let mut list = vec![("Copy", CopyLayers), ("Cut", CutLayers)];
                    if self.s.sel.len() == 1 {
                        list.push(("Copy style", CopyStyle));
                    }
                    if self.ui.appearance.as_ref().is_some_and(|st| {
                        self.s
                            .sel
                            .iter()
                            .any(|id| st.compatible(self.s.slide().get(*id).kind))
                    }) {
                        list.push(("Paste style", PasteStyle));
                    }
                    if self.ui.clipboard.is_some() {
                        list.push(("Paste", PasteLayers(None)));
                    }
                    list.extend([
                        ("Duplicate", Copy),
                        ("Auto layout", Group),
                        ("Zoom to selection", FocusSelection),
                    ]);
                    if self.s.ungroupable_frame().is_some() {
                        list.push(("Ungroup frame", Ungroup));
                    }
                    if self.s.selected().is_some_and(|n| n.parent.is_some()) {
                        list.push(("Select parent", Parent));
                    }
                    if self
                        .s
                        .slide()
                        .hits(world_pt[0], world_pt[1])
                        .nth(1)
                        .is_some()
                    {
                        list.insert(0, ("Select layer…", ChooseLayer));
                    }
                    if let [id] = self.s.sel.as_slice() {
                        list.push(("Rename layer", Rename(*id)));
                    }
                    if self.s.sel.len() >= 3 {
                        list.push(("Distribute horizontally", Distribute(0)));
                        list.push(("Distribute vertically", Distribute(1)));
                    }
                    if self.s.sel.len() == 1 {
                        list.extend([
                            ("Bring forward", Order(true)),
                            ("Send backward", Order(false)),
                        ]);
                    }
                    list.push(("Delete", Delete));
                    list
                };
                d.child(self.context_menu(cx, items, [x, y], [width, height]))
            })
            .when(self.ui.finder.is_some(), |d| {
                d.child(self.finder_overlay(cx, height))
            })
            .when(self.ui.palette.is_some(), |d| {
                d.child(self.overlay(cx, height))
            })
            .when(self.ui.conflict.is_some(), |d| {
                d.child(self.conflict_modal(cx, height))
            })
            .when(self.ui.quit_guard.is_some(), |d| {
                d.child(self.quit_modal(cx, height))
            })
            .into_any_element()
    }
}

impl Editor {
    fn transition_frame(
        &self,
        z: f32,
        anim: Option<motion::Flight>,
        live: bool,
        w: &mut Window,
    ) -> Div {
        let target = self.s.slide();
        let now = std::time::Instant::now();
        if let Some(f) = anim
            && f.lower < f.upper
            && f.upper < self.s.doc.slides.len()
            && !f.finished(now)
            && (!self.ui.prefs.reduce || live)
        {
            let old = &self.s.doc.slides[f.lower];
            let target = &self.s.doc.slides[f.upper];
            let t = f.sample(now);
            if target.transition != 0 {
                w.request_animation_frame();
                let ease = motion::slide(t);
                if target.transition == 3
                    && old.linked(target)
                    && old.fill.image == target.fill.image
                {
                    return self.paper(&old.tween_at(target, ease, t), z, false);
                }
                let mut temp;
                let target = if target.transition == 3 {
                    temp = target.clone();
                    for n in &mut temp.nodes {
                        if n.kind == Kind::Text && n.motion < 2 {
                            n.travel = 1. - t;
                        }
                    }
                    &temp
                } else {
                    target
                };
                let (outgoing, incoming) = motion::text_handoff(ease);
                if (4..=7).contains(&target.transition) {
                    let (width, height) = (1280. * z, 720. * z);
                    let stage = div()
                        .relative()
                        .w(px(width))
                        .h(px(height))
                        .overflow_hidden()
                        .bg(black());
                    let paper = |s: &Slide, scale: f32| {
                        at(width * (1. - scale) * 0.5, height * (1. - scale) * 0.5)
                            .child(self.paper(s, z * scale, false))
                    };
                    return match target.transition {
                        // Incoming sheet rises over a quieter, receding background.
                        4 => stage
                            .child(paper(old, 1. - 0.045 * ease).opacity(1. - 0.25 * ease))
                            .child(
                                at(0., height * (1. - ease))
                                    .shadow_lg()
                                    .child(self.paper(target, z, false)),
                            ),
                        5 => stage
                            .child(at(-width * 0.0475 * ease, -height * 0.0475 * ease).child(
                                self.paint_frame(
                                    old,
                                    z * (1. + 0.095 * ease),
                                    false,
                                    false,
                                    outgoing,
                                ),
                            ))
                            .child(
                                at(
                                    -width * 0.0425 * (1. - ease),
                                    -height * 0.0425 * (1. - ease),
                                )
                                .opacity(ease)
                                .child(self.paint_frame(
                                    target,
                                    z * (1.085 - 0.085 * ease),
                                    false,
                                    false,
                                    incoming,
                                )),
                            ),
                        6 => stage.child(paper(old, 1.)).child(
                            at(0., 0.)
                                .w(px(width * ease))
                                .h(px(height))
                                .overflow_hidden()
                                .child(paper(target, 1.)),
                        ),
                        _ => stage.child(paper(old, 1.)).child(
                            paper(&motion::build(target, t), 1.)
                                .opacity(motion::slide((t / 0.48).min(1.))),
                        ),
                    };
                }
                let push = target.transition == 2;
                let distance = if push { 1280. * z } else { 0. };
                return div()
                    .relative()
                    .w(px(1280. * z))
                    .h(px(720. * z))
                    .overflow_hidden()
                    .child(at(-distance * ease, 0.).child(self.paint_frame(
                        old,
                        z,
                        false,
                        false,
                        if push { 1. } else { outgoing },
                    )))
                    .child(
                        at(distance * (1. - ease), 0.)
                            .opacity(if push { 1. } else { ease })
                            .child(self.paint_frame(
                                target,
                                z,
                                false,
                                false,
                                if push { 1. } else { incoming },
                            )),
                    );
            }
        }
        if let Some(start) = self.ui.words
            && !self.ui.prefs.reduce
        {
            let elapsed = start.elapsed().as_secs_f32();
            let p = (elapsed / 0.78).min(1.);
            if p < 1. {
                w.request_animation_frame();
                let mut temp = target.clone();
                for n in &mut temp.nodes {
                    if n.kind == Kind::Text && (self.play || self.s.sel.contains(&n.id)) {
                        match n.motion {
                            0 | 1 => n.travel = 1. - p,
                            3 => n.opacity *= motion::panel(p),
                            _ => {}
                        }
                    }
                }
                return self.paper(&temp, z, live);
            }
        }
        self.paper(target, z, live)
    }
}
