pub(super) const SHAPE_OPS: [(boolean::Op, &str, &str); 4] = [
    (
        boolean::Op::Union,
        "Union",
        "combine merge объединить слияние",
    ),
    (boolean::Op::Subtract, "Subtract", "difference вычесть"),
    (boolean::Op::Intersect, "Intersect", "пересечение"),
    (boolean::Op::Exclude, "Exclude", "xor исключить"),
];
impl Editor {
    pub(super) fn can_combine(&self) -> bool {
        let slide = self.s.slide();
        self.s.sel.len() > 1
            && !slide
                .nodes
                .iter()
                .any(|n| n.parent.is_some_and(|p| self.s.sel.contains(&p)))
            && self.s.sel.iter().all(|&id| {
                if slide.get(id).parent != slide.get(self.s.sel[0]).parent
                    || slide.blocked(id, true)
                {
                    return false;
                }

                let k = self.s.slide().get(id).kind;
                k.vector() || matches!(k, Kind::Rectangle | Kind::Ellipse)
            })
    }
}
pub(crate) struct Hint(pub(crate) String);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row()
            .rounded(px(9.))
            .bg(rgb(0x303034))
            .border_1()
            .border_color(ink(0.14))
            .px(px(11.))
            .py(px(7.))
            .shadow_lg()
            .text_color(rgb(TEXT))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}
fn hint(id: &str) -> &str {
    if id == "columns" {
        return "Layout grid   ⇧⌘G";
    }
    if id == "search" {
        return "Find in deck   ⌘F";
    }
    match id {
        "sidebar" => "Toggle panels    Tab",
        "open" => "Open .deck    ⌘O",
        "save" => "Save    ⌘S",
        "crop" => "Edit image   ·   Double-click",
        "reset-image" => "Reset image position and scale",
        "play" => "Present slides",
        "auto" => "Auto layout    ⇧A",
        "pointer" => "Select    V",
        "hand" => "Pan    H   ·   Hold Space to pan temporarily",
        "text" => "Text    T",
        "rect" => "Rectangle    R",
        "ellipse" => "Ellipse    O",
        "command" => "Command Palette    ⌘K",
        "shapes" => "More shapes    S",
        "minus-line" => "Line    L",
        "move-up-right" => "Arrow    ⇧L",
        "triangle" => "Triangle",
        "star" => "Star",
        "diamond" => "Diamond",
        "hexagon" => "Hexagon",
        "link" => "Use one padding value",
        "unlink" => "Set each side separately",
        "square-plus" => "Insert photos, icons, code, tables or charts    I",
        "pencil" => "Rename layer    F2",
        "code-xml" => "Code",
        "table-2" => "Table",
        "chart-column" => "Chart",
        "frame" => "Frame    F",
        "copy" => "Duplicate    ⌘D",
        "trash" => "Delete",
        "fit" => "Fit slide    ⌘0",
        "undo" => "Undo    ⌘Z",
        "redo" => "Redo    ⇧⌘Z",
        "up" => "Select parent    ⇧Enter",
        "eye" => "Hide layer",
        "eye-off" => "Show layer",
        "lock" => "Unlock",
        "unlock" => "Lock",
        "home" => "Home",

        "front" => "Move up one layer",
        "back" => "Move down one layer",
        "minus" => "Zoom out",
        "add" => "Zoom in",
        "settings" => "Settings    ⌘,",
        "x" => "Close    Esc",
        "palette" => "Change deck colors",
        "grid" => "Slide overview    G",
        "slide" => "Presentation",
        "layers" => "Layers",
        "right" => "Expand",
        "down" => "Collapse",
        _ => id,
    }
}
fn grad(c: u32, f: &PaintStyle) -> Background {
    if let Some(b) = f.end {
        linear_gradient(
            f.angle,
            linear_color_stop(rgb(c), 0.),
            linear_color_stop(rgb(b), 1.),
        )
    } else {
        rgb(c).into()
    }
}
fn header(t: &'static str) -> Div {
    row()
        .h(px(24.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(13.))
        .text_color(ink(0.96))
        .child(t)
}
impl Editor {
    fn field(&self, cx: &Cx, label: &'static str, i: usize, v: f32) -> Stateful<Div> {
        self.ui.fields.borrow_mut().push((i, v));
        let bounds = self.ui.field_bounds.clone();
        let edit = self.ui.entry.as_ref().filter(|e| e.index == i);
        let mixed = self.s.sel.len() > 1
            && self.s.sel.iter().any(|&id| {
                let n = self.s.slide().get(id);
                inspector_input::shared_value(n, i).is_some_and(|value| (value - v).abs() > 0.001)
            });
        let selected = edit.is_some_and(|e| e.text.is_none());
        let valid = edit.is_none_or(|e| e.valid(v));
        let str = edit
            .and_then(|e| e.text.as_ref())
            .map(|s| format!("{s}│"))
            .unwrap_or_else(|| {
                if mixed {
                    "Mixed".into()
                } else {
                    inspector_input::display(i, v)
                }
            });
        row()
            .id(("number", i))
            .relative()
            .child(
                at(0., 0.).size_full().child(
                    canvas(
                        move |b, _, _| {
                            bounds.borrow_mut().insert(i, b);
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .flex_1()
            .h(px(30.))
            .rounded(px(R))
            .border_1()
            .border_color(if !valid {
                rgb(0xff9991).into()
            } else if edit.is_some() {
                rgb(ACCENT).into()
            } else {
                ink(0.04)
            })
            .bg(rgba(FIELD))
            .px(px(GAP))
            .gap(px(GAP))
            .hover(|s| s.bg(ink(0.1)))
            .cursor(CursorStyle::ResizeLeftRight)
            .child(
                div()
                    .when(i < 4, |d| d.w(px(12.)))
                    .text_color(rgb(MUTED))
                    .child(label),
            )
            .child(
                div()
                    .truncate()
                    .rounded(px(3.))
                    .when(selected, |d| d.bg(rgba(0x397bf680)))
                    .child(str),
            )
            .when(edit.is_some(), |d| {
                d.on_mouse_down_out(cx.listener(move |a, _, _, cx| {
                    if a.ui.entry.as_ref().is_some_and(|e| e.index == i) {
                        a.finish_number(true);
                        cx.notify()
                    }
                }))
            })
            .tooltip(|_, cx| {
                cx.new(|_| Hint("Drag or type   ·   ↑↓ step   ·   ⇧ ×10   ·   Tab next".into()))
                    .into()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                    a.editing = false;
                    a.ui.slide_focus = false;
                    a.ui.typing.menu = false;
                    a.ui.entry = Some(inspector_input::Entry::new(i));
                    if i != 16 {
                        a.drag = Some((
                            Drag::Scrub(i, v),
                            e.position.x.into(),
                            e.position.y.into(),
                            a.s.clone(),
                        ))
                    }
                    cx.notify()
                }),
            )
    }
    fn frame_controls(&self, cx: &Cx, n: &Node) -> Div {
        use Cmd::*;
        let mut section = section().child(header("Auto layout")).child(
            self.sliding(
                "auto-flow",
                match n.flow {
                    Flow::Free => 0,
                    Flow::Row => 1,
                    Flow::Column => 2,
                    Flow::Grid => 3,
                },
                4,
            )
            .children(
                [
                    (Flow::Free, "Free"),
                    (Flow::Row, "Row"),
                    (Flow::Column, "Column"),
                    (Flow::Grid, "Grid"),
                ]
                .into_iter()
                .map(|(f, l)| {
                    btn(cx, l, Layout(f), false)
                        .text_color(ink(if f == n.flow { 1. } else { 0.7 }))
                        .flex_1()
                        .px_0()
                        .h(px(26.))
                }),
            ),
        );
        if n.flow == Flow::Free {
            return section;
        }
        let mut board = col()
            .p(px(3.))
            .w(px(72.))
            .h(px(72.))
            .flex_shrink_0()
            .rounded(px(8.))
            .bg(rgba(FIELD));
        for y in 0..3 {
            board = board.child(row().children((0..3).map(|x| {
                let i = y * 3 + x;
                let active = n.anchor == i;
                row()
                    .id(("anchor", i as usize))
                    .size(px(22.))
                    .rounded(px(5.))
                    .justify_center()
                    .cursor_pointer()
                    .when(active, |c| c.bg(rgba(0x397bf635)))
                    .hover(|c| c.bg(ink(0.13)))
                    .child(
                        div()
                            .rounded_full()
                            .size(px(if active { 9. } else { 4. }))
                            .bg(if active {
                                rgb(ACCENT).into()
                            } else {
                                ink(0.48)
                            }),
                    )
                    .tooltip(move |_, cx| {
                        cx.new(|_| {
                            Hint(
                                [
                                    "Top left",
                                    "Top center",
                                    "Top right",
                                    "Center left",
                                    "Center",
                                    "Center right",
                                    "Bottom left",
                                    "Bottom center",
                                    "Bottom right",
                                ][i as usize]
                                    .into(),
                            )
                        })
                        .into()
                    })
                    .on_click(cx.listener(move |a, _, w, cx| a.run(Anchor(i), w, cx)))
            })))
        }
        let mut fields = col()
            .flex_1()
            .gap(px(8.))
            .child(row().child(self.field(cx, "Gap", 4, n.gap)));
        let split = n.padding.is_some();
        let toggle = plate(split)
            .id("padding-sides")
            .px_0()
            .size(px(30.))
            .child(icon(if split { "unlink" } else { "link" }))
            .tooltip(move |_, cx| {
                cx.new(|_| {
                    Hint(
                        if split {
                            "Link sides using the left value"
                        } else {
                            "Individual padding"
                        }
                        .into(),
                    )
                })
                .into()
            })
            .on_click(cx.listener(|a, _, w, cx| a.run(Sides, w, cx)));
        let label = if split {
            row().flex_1().child(sub("Padding")).into_any_element()
        } else {
            self.field(cx, "Pad", 5, n.pad).into_any_element()
        };
        fields = fields.child(row().gap(px(6.)).child(label).child(toggle));
        section = section.child(row().gap(px(12.)).child(board).child(fields));
        if let Some(p) = n.padding {
            for j in [0, 2] {
                section =
                    section.child(row().gap(px(GAP)).children((j..j + 2).map(|k| {
                        self.field(cx, ["Left", "Top", "Right", "Bottom"][k], 8 + k, p[k])
                    })))
            }
        }
        if n.flow == Flow::Grid {
            section = section.child(row().child(self.field(cx, "Columns", 30, n.columns as f32)))
        }
        section
    }
    fn inspect(&self, cx: &Cx) -> Stateful<Div> {
        if let Some(edit) = self.ui.crop {
            return self.crop_inspector(cx, edit.placement);
        }
        use Cmd::*;
        if self.ui.typing.menu
            && let Some(role) = self.ui.font_role
            && self.s.sel.is_empty()
        {
            return self.role_inspector(role, cx);
        }
        let n = self.s.selected();
        let mut panel =
            col()
                .id(SharedString::from(format!(
                    "inspect-{:?}",
                    n.map(|n| n.kind)
                )))
                .overflow_y_scroll()
                .track_scroll(&self.ui.inspector_scroll)
                .w(px(RIGHT))
                .flex_shrink_0()
                .h_full()
                .text_size(px(12.))
                .child(
                    row()
                        .h(px(PANEL))
                        .flex_shrink_0()
                        .px(px(GUTTER))
                        .gap(px(4.))
                        .when(n.is_some_and(|n| n.parent.is_some()), |d| {
                            d.child(tool(cx, "up", Parent))
                        })
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(
                            if self.s.sel.len() > 1 {
                                format!("{} layers", self.s.sel.len())
                            } else {
                                n.map_or(format!("Slide {:02}", self.s.i + 1), |n| {
                                    if n.compound.is_some() {
                                        "Compound shape".into()
                                    } else {
                                        format!("{:?}", n.kind)
                                    }
                                })
                            },
                        ))
                        .child(space())
                        .when(n.is_none(), |d| {
                            d.child(sub("1280 × 720").text_size(px(11.)))
                        })
                        .when(n.is_some(), |d| {
                            d.child(tool(cx, "copy", Copy))
                                .child(tool(cx, "trash", Delete))
                        }),
                );
        if self.s.sel.len() > 1 {
            let selected: Vec<_> = self
                .s
                .sel
                .iter()
                .map(|&id| self.s.slide().get(id))
                .collect();
            let first = selected[0];
            let all_free = self.s.slide().movable_roots(&self.s.sel).len() == self.s.sel.len();
            if all_free {
                panel = panel.child(self.align_controls(cx, section()));
            }
            if selected.iter().all(|n| n.parent == first.parent) {
                let mut layout = section();
                if let Some(id) = first
                    .parent
                    .filter(|&id| self.s.slide().get(id).flow != Flow::Free)
                {
                    layout = layout.child(
                        button(cx, "frame", "Edit parent layout", Pick(id), true).justify_start(),
                    );
                }
                panel = panel.child(
                    layout.child(
                        button(cx, "auto", "Auto layout", Group, false)
                            .justify_start()
                            .child(space())
                            .child(keycap("⇧A")),
                    ),
                );
            }
            let mut shared = section().child(header("Shared properties")).child(
                row()
                    .gap(px(GAP))
                    .child(self.field(cx, "W", 2, first.rect[2]))
                    .child(self.field(cx, "H", 3, first.rect[3])),
            );
            if selected.iter().all(|n| n.rotatable()) {
                shared = shared.child(row().child(self.field(cx, "Rotation", 31, first.rotation)));
            }
            if selected
                .iter()
                .all(|n| n.compound.is_none() && matches!(n.kind, Kind::Rectangle | Kind::Frame))
            {
                shared =
                    shared.child(row().child(self.field(cx, "Corner radius", 6, first.radius)));
            }
            panel = panel.child(shared.child(row().child(self.field(
                cx,
                "Opacity %",
                29,
                first.opacity * 100.,
            ))));
        }
        if self.can_combine() {
            panel = panel.child(section().child(header("Combine shapes")).children(
                SHAPE_OPS.chunks(2).map(|pair| {
                    row()
                        .gap(px(GAP))
                        .children(pair.iter().map(|&(op, label, _)| {
                            let icon = match op {
                                boolean::Op::Union => "union",
                                boolean::Op::Subtract => "subtract",
                                boolean::Op::Intersect => "intersect",
                                boolean::Op::Exclude => "exclude",
                            };
                            button(cx, icon, label, Combine(op), false)
                                .bg(ink(0.045))
                                .justify_start()
                                .flex_1()
                        }))
                }),
            ));
        }
        if self.s.sel.len() > 1 {
            return panel.child(
                section()
                    .child(header("Selected layers").child(space()).child(tool(
                        cx,
                        "layers",
                        Layers(true),
                    )))
                    .children(self.s.sel.iter().enumerate().map(|(i, &id)| {
                        let n = self.s.slide().get(id);
                        plate(false)
                            .id(("inspect-layer", i))
                            .justify_start()
                            .px(px(6.))
                            .child(icon(kind_icon(n.kind)))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .child(n.name().replace(['\n', '\r'], " ")),
                            )
                            .child(icon("right").size(px(12.)))
                            .on_click(cx.listener(move |a, e: &ClickEvent, w, cx| {
                                a.run(
                                    if e.modifiers().shift {
                                        ToggleLayer(id)
                                    } else {
                                        Pick(id)
                                    },
                                    w,
                                    cx,
                                )
                            }))
                    })),
            );
        }
        if let Some(n) = n {
            if n.kind == Kind::Text {
                panel = panel.child(self.typography(cx, n))
            }
            let auto = n
                .parent
                .is_some_and(|p| self.s.slide().get(p).flow != Flow::Free);
            let mut s = section().child(
                header("Transform")
                    .child(space())
                    .child(tool(cx, "back", Order(false)))
                    .child(tool(cx, "front", Order(true))),
            );
            if !auto {
                s = s.child(
                    row()
                        .gap(px(GAP))
                        .child(self.field(cx, "X", 0, n.rect[0]))
                        .child(self.field(cx, "Y", 1, n.rect[1])),
                )
            } else if let Some(pid) = n.parent {
                let pf = self.s.slide().get(pid).flow;
                s = s.child(
                    plate(false)
                        .id("layout-parent")
                        .justify_start()
                        .gap(px(6.))
                        .bg(ink(0.04))
                        .child(icon("frame"))
                        .child(format!("{pf:?} layout"))
                        .child(space())
                        .child(sub("Parent"))
                        .child(icon("up"))
                        .tooltip(|_, cx| {
                            cx.new(|_| Hint("Edit parent layout    ⇧Enter".into()))
                                .into()
                        })
                        .on_click(cx.listener(|a, _, w, cx| a.run(Parent, w, cx))),
                );
            }
            s = s.child(
                row()
                    .gap(px(GAP))
                    .child(self.field(cx, "W", 2, n.rect[2]))
                    .child(self.field(cx, "H", 3, n.rect[3])),
            );
            if n.rotatable() {
                s = s.child(row().child(self.field(cx, "Rotation", 31, n.rotation)))
            }
            for i in 0..2 {
                let hug = n.flow != Flow::Free || n.kind == Kind::Text;
                let index = match n.modes[i] {
                    model::Mode::Fixed => 0,
                    model::Mode::Hug => 1,
                    model::Mode::Fill => {
                        if hug {
                            2
                        } else {
                            1
                        }
                    }
                };
                let mut modes = self
                    .sliding(
                        if i == 0 { "width-mode" } else { "height-mode" },
                        index,
                        if hug { 3 } else { 2 },
                    )
                    .flex_1();
                for (m, t) in [
                    (model::Mode::Fixed, "Fixed"),
                    (model::Mode::Hug, "Hug"),
                    (model::Mode::Fill, "Fill"),
                ] {
                    if m == model::Mode::Hug && n.flow == Flow::Free && n.kind != Kind::Text {
                        continue;
                    }
                    let parent_is_hug = m == model::Mode::Fill
                        && n.parent
                            .is_some_and(|p| self.s.slide().get(p).modes[i] == model::Mode::Hug);
                    modes = modes.child(
                        btn(cx, t, Mode(i, m), false)
                            .text_color(ink(if n.modes[i] == m { 1. } else { 0.7 }))
                            .h(px(23.))
                            .px_0()
                            .flex_1()
                            .when(parent_is_hug, |d| {
                                d.tooltip(|_, cx| {
                                    cx.new(|_| {
                                        Hint(
                                            "Fill available space (switches parent from Hug to Fixed)"
                                                .into(),
                                        )
                                    })
                                    .into()
                                })
                            }),
                    )
                }
                s = s.child(
                    row()
                        .gap(px(8.))
                        .child(sub(["Width", "Height"][i]).w(px(46.)))
                        .child(modes),
                )
            }
            if n.compound.is_none() && matches!(n.kind, Kind::Frame | Kind::Rectangle) {
                s = s.child(row().child(self.field(cx, "Corner radius", 6, n.radius)))
            }
            if !auto {
                s = self.align_controls(cx, s);
            }
            if n.kind.linear() {
                s = s.child(row().child(self.field(cx, "Stroke", 26, n.stroke)))
            }
            if !self.editing {
                panel = panel.child(s)
            }
            if n.kind.block() {
                let mut edit = section()
                    .child(button(
                        cx,
                        "pencil",
                        if n.kind == Kind::Code {
                            "Edit code"
                        } else {
                            "Edit data"
                        },
                        EditBlock,
                        true,
                    ))
                    .child(row().child(self.field(cx, "Font size", 7, n.font)));
                if n.kind == Kind::Code {
                    edit = edit
                        .child(
                            segment().children(blocks::LANGS.into_iter().enumerate().map(
                                |(i, l)| {
                                    btn(cx, l, Variant(i as u8), n.variant == i as u8)
                                        .px(px(3.))
                                        .text_size(px(11.))
                                        .flex_1()
                                },
                            )),
                        )
                        .child(row().child(self.field(
                            cx,
                            "Highlight line",
                            27,
                            n.highlight as f32,
                        )))
                        .child(sub("Set to 0 to clear"))
                }
                if n.kind != Kind::Code {
                    let choices = if n.kind == Kind::Chart {
                        blocks::CHARTS
                    } else {
                        blocks::TABLES
                    };
                    edit = edit.child(segment().children(choices.into_iter().enumerate().map(
                        |(i, l)| {
                            btn(cx, l, Variant(i as u8), n.variant == i as u8)
                                .px(px(3.))
                                .flex_1()
                        },
                    )))
                }
                panel = panel.child(edit)
            }
            if n.kind == Kind::Frame {
                panel = panel.child(self.frame_controls(cx, n))
            } else if n.kind != Kind::Text {
                panel = panel.child(section().child(button(
                    cx,
                    "auto",
                    "Auto layout    ⇧ A",
                    Group,
                    false,
                )))
            }
        } else {
            let slide = self.s.slide();
            let mut pad = section().child(
                header("Slide padding")
                    .child(space())
                    .child(tool(
                        cx,
                        if self.ui.guides { "eye" } else { "eye-off" },
                        Guides,
                    ))
                    .child(tool(
                        cx,
                        if self.ui.slide_sides || slide.inset.iter().any(|v| *v != slide.inset[0]) {
                            "unlink"
                        } else {
                            "link"
                        },
                        SlideSides,
                    )),
            );
            let uniform = slide.inset.iter().all(|v| *v == slide.inset[0]);
            if self.ui.slide_sides || !uniform {
                for pair in [0, 2] {
                    pad = pad.child(row().gap(px(GAP)).children((pair..pair + 2).map(|i| {
                        self.field(
                            cx,
                            ["Left", "Top", "Right", "Bottom"][i],
                            20 + i,
                            slide.inset[i],
                        )
                    })))
                }
            } else {
                pad = pad.child(row().child(self.field(cx, "All sides", 24, slide.inset[0])))
            }
            pad = pad
                .child(
                    segment().children(
                        [(0., "0"), (24., "24"), (48., "48"), (64., "64")]
                            .into_iter()
                            .map(|(v, label)| {
                                btn(cx, label, Padding(v), uniform && slide.inset[0] == v)
                                    .flex_1()
                                    .h(px(23.))
                            }),
                    ),
                )
                .when(self.s.doc.slides.len() > 1, |d| {
                    d.child(
                        button(cx, "copy", "Apply padding to all slides", AllPadding, false)
                            .justify_start(),
                    )
                });
            let mut trans = section()
                .child(header("Transition").child(space()).when(
                    self.previous_visible().is_some() && slide.transition != 0,
                    |d| d.child(button(cx, "play", "Preview", Preview, false)),
                ))
                .child(transition_grid(
                    cx,
                    slide.transition as usize,
                    self.ui.prefs.reduce,
                ));
            if slide.transition != 0 {
                trans = trans.child(row().child(self.field(
                    cx,
                    "Duration  ·  ms",
                    25,
                    slide.duration * 1000.,
                )))
            }
            if slide.transition == 3 {
                let previous = self.previous_visible().map(|i| &self.s.doc.slides[i]);
                let linked =
                    previous.is_some_and(|s| s.linked(slide) && s.fill.image == slide.fill.image);
                trans = trans.child(sub(if linked {
                    "Matching layers animate together."
                } else if previous.is_none() {
                    "Duplicate to animate changes."
                } else if previous.is_some_and(|s| s.fill.image != slide.fill.image) {
                    "Different backgrounds. Using fade."
                } else {
                    "No linked layers. Using fade."
                }))
            }
            panel = panel
                .child(pad)
                .child(self.pro_grid(cx))
                .child(trans.child(button(cx, "sparkles", "Smart duplicate", SmartCopy, true)));
        }
        if let Some(n) = n {
            panel = panel.child(
                section().child(
                    row()
                        .gap(px(8.))
                        .child(header("Opacity").w(px(96.)))
                        .child(self.field(cx, "%", 29, n.opacity * 100.)),
                ),
            );
        }
        let (c, f) = self.s.paint();
        let c = if self.editing && !self.range().is_empty() {
            self.s
                .selected()
                .map_or(c, |node| node.color_at(self.range().start))
        } else {
            c
        };
        let color = if self.ui.end { f.end.unwrap_or(c) } else { c };
        let mut fill = section()
            .child(header(if n.is_none() {
                "Background"
            } else if n.is_some_and(|n| n.kind == Kind::Text) {
                "Text color"
            } else {
                "Fill"
            }))
            .child(
                plate(self.ui.picker)
                    .id("picker")
                    .h(px(32.))
                    .gap(px(GAP))
                    .bg(rgba(FIELD))
                    .child(
                        div()
                            .size(px(18.))
                            .rounded(px(5.))
                            .bg(grad(c, f))
                            .when(f.image.is_some(), |d| {
                                d.relative().child(self.picture_layer(f, false, 4.))
                            })
                            .border_1()
                            .border_color(ink(0.16))
                            .when(
                                c == 0
                                    && f.image.is_none()
                                    && f.end.is_none()
                                    && n.is_some_and(|n| n.kind == Kind::Frame),
                                |d| {
                                    d.bg(ink(0.))
                                        .flex()
                                        .justify_center()
                                        .items_center()
                                        .child(icon("x").size(px(11.)))
                                },
                            ),
                    )
                    .child(if f.image.is_some() {
                        "Image".into()
                    } else if f.end.is_some() {
                        "Linear gradient".into()
                    } else {
                        if c == 0 && n.is_some_and(|n| n.kind == Kind::Frame) {
                            "No fill".to_string()
                        } else {
                            format!("#{c:06X}")
                        }
                    })
                    .child(space())
                    .child(icon("down"))
                    .on_click(cx.listener(|a, _, w, cx| a.run(Picker, w, cx))),
            );
        if f.image.is_some() {
            fill = fill.child(self.image_modes(cx, f.placement.mode)).child(
                row()
                    .gap(px(GAP))
                    .child(
                        button(
                            cx,
                            "crop",
                            "Edit image",
                            Framing(framing::Action::Start),
                            true,
                        )
                        .flex_1(),
                    )
                    .child(button(cx, "image", "Replace", Picture, false).flex_1()),
            )
        }
        if self.ui.picker {
            if n.is_none_or(|n| n.kind != Kind::Text && n.kind != Kind::Icon && !n.kind.block()) {
                fill = fill.child(
                    row()
                        .child(btn(
                            cx,
                            "Solid",
                            Gradient(false),
                            f.end.is_none() && f.image.is_none(),
                        ))
                        .child(btn(cx, "Gradient", Gradient(true), f.end.is_some()))
                        .child(btn(cx, "Image", Picture, f.image.is_some())),
                );
                fill = fill.child(
                    button(cx, "image", "Stock photos", Photos(true), false).justify_start(),
                );
            }
            if f.image.is_none() {
                if f.end.is_some() {
                    fill = fill.child(
                        row()
                            .child(btn(cx, "Start", Stop(false), !self.ui.end))
                            .child(btn(cx, "End", Stop(true), self.ui.end))
                            .child(self.field(cx, "°", 12, f.angle)),
                    )
                }
                fill = fill
                    .child(self.spectrum_view(cx, color, false))
                    .child(self.spectrum_view(cx, color, true))
                    .child(row().child(self.field(cx, "HEX", 16, color as f32)));
                for i in 0..3 {
                    let shift = 8 * (2 - i);
                    let v = (color >> shift) & 255;
                    let base = color & !(255 << shift);
                    fill = fill.child(
                        row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .cursor(CursorStyle::ResizeLeftRight)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |a, e: &MouseDownEvent, w, cx| {
                                            let left =
                                                f32::from(w.viewport_size().width) - RIGHT + GUTTER;
                                            a.ui.entry = None;
                                            a.drag =
                                                Some((Drag::Slider(13 + i), left, 0., a.s.clone()));
                                            a.s.adjust(
                                                13 + i,
                                                ((f32::from(e.position.x) - left) * 255. / 125.)
                                                    .round(),
                                                a.ui.end,
                                            );
                                            cx.notify()
                                        }),
                                    )
                                    .w(px(125.))
                                    .h(px(13.))
                                    .rounded(px(5.))
                                    .bg(linear_gradient(
                                        90.,
                                        linear_color_stop(rgb(base), 0.),
                                        linear_color_stop(rgb(base | (255 << shift)), 1.),
                                    ))
                                    .child(
                                        div()
                                            .ml(px(119. * v as f32 / 255.))
                                            .w(px(6.))
                                            .h_full()
                                            .rounded(px(3.))
                                            .bg(white())
                                            .border_1()
                                            .border_color(black()),
                                    ),
                            )
                            .child(self.field(cx, ["R", "G", "B"][i], 13 + i, v as f32)),
                    )
                }
            }
        }
        let pal = PALETTES[self.s.doc.preset.min(11)].1;
        if f.image.is_none() {
            fill = fill.child(
                row()
                    .justify_between()
                    .children(pal.into_iter().enumerate().map(|(i, v)| {
                        div()
                            .id(("token", i))
                            .w(px(37.))
                            .h(px(23.))
                            .rounded(px(6.))
                            .bg(rgb(v))
                            .border_1()
                            .border_color(if v == color {
                                rgb(ACCENT).into()
                            } else {
                                ink(0.14)
                            })
                            .cursor_pointer()
                            .tooltip(move |_, cx| {
                                cx.new(|_| {
                                    Hint(
                                        ["Paper", "Ink", "Accent", "Secondary", "Tertiary"][i]
                                            .into(),
                                    )
                                })
                                .into()
                            })
                            .on_click(cx.listener(move |a, _, w, cx| a.run(Paint(v), w, cx)))
                    })),
            );
        }
        if let Some(c) = &f.credit {
            fill = fill.child(credit_link(c))
        }
        if let Some(n) = n.filter(|n| n.kind == Kind::Icon) {
            panel = panel.child(section().child(button(
                cx,
                "shapes",
                "Replace icon",
                IconsPanel(true),
                true,
            )));
            if !library::colored(&n.text) {
                panel = panel.child(fill)
            }
        } else {
            panel = panel.child(fill)
        }
        if n.is_some_and(|n| n.kind == Kind::Text) {
            let n = n.unwrap();
            panel =
                panel.child(
                    section()
                        .child(
                            header("Text motion")
                                .child(space())
                                .child(button(cx, "play", "Preview", ReplayText, false)),
                        )
                        .child(self.sliding("text-motion", n.motion as usize, 4).children(
                            ["Flow", "Lift", "Off", "Fade"].into_iter().enumerate().map(
                                |(i, name)| {
                                    btn(cx, name, TextMotion(i as u8), false).flex_1().px_0()
                                },
                            ),
                        )),
                )
        }

        if n.is_none() {
            let current = self.s.doc.preset.min(PALETTES.len() - 1);
            panel = panel.child(
                section()
                    .child(header("Deck colors"))
                    .child(
                        button(cx, "palette", PALETTES[current].0, PaletteList, true)
                            .justify_start()
                            .child(space())
                            .child(icon("down")),
                    )
                    .when(self.ui.palettes_open, |d| {
                        d.children(PALETTES.iter().enumerate().map(|(i, (name, p))| {
                            plate(i == current)
                                .id(("preset", i))
                                .child(*name)
                                .child(space())
                                .children(
                                    p.iter()
                                        .map(|c| div().size(px(12.)).rounded_full().bg(rgb(*c))),
                                )
                                .on_click(cx.listener(move |a, _, w, cx| a.run(Preset(i), w, cx)))
                        }))
                    }),
            );
            let styles = self.s.doc.resolved_styles();
            let mut styles_sec = section().child(
                header("Text styles")
                    .child(space())
                    .child(icon("link").size(px(13.)).text_color(rgb(MUTED))),
            );
            for role in StyleRole::ALL {
                let tok = styles.get(role);

                styles_sec = styles_sec.child(
                    plate(false)
                        .id(("deck-role", role as usize))
                        .h(px(42.))
                        .gap(px(9.))
                        .justify_start()
                        .bg(ink(0.04))
                        .child(
                            row()
                                .size(px(26.))
                                .flex_shrink_0()
                                .rounded(px(6.))
                                .justify_center()
                                .bg(rgb(tok.color))
                                .border_1()
                                .border_color(ink(0.15))
                                .text_color(rgb(contrast_text(tok.color)))
                                .font_family(tok.family.clone())
                                .text_size(px(15.))
                                .child("Aa"),
                        )
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_color(rgb(TEXT))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(role.label()),
                                )
                                .child(
                                    sub(format!("{}  ·  {:.0} pt", tok.family, tok.size))
                                        .truncate()
                                        .text_size(px(11.)),
                                ),
                        )
                        .child(icon("right").size(px(13.)))
                        .tooltip(|_, cx| {
                            cx.new(|_| Hint("Change font for linked text across the deck".into()))
                                .into()
                        })
                        .on_click(cx.listener(move |a, _, w, cx| a.run(RoleFonts(role), w, cx))),
                );
            }
            panel = panel.child(styles_sec);
        }
        panel
    }
}
fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let channel = |k: f32| {
        let a = (k + h * 6.).rem_euclid(6.);
        (255. * v * (1. - s * a.min(4. - a).clamp(0., 1.))).round() as u32
    };
    channel(5.) << 16 | channel(3.) << 8 | channel(1.)
}
impl Editor {
    pub(crate) fn spectrum(&mut self, strip: bool, x: f32, y: f32, h: f32, s: f32, v: f32) {
        let x = x.clamp(0., 1.);
        self.ui.hue = if strip { x } else { h };
        let c = if strip {
            hsv(x, s, v)
        } else {
            hsv(h, x, 1. - y.clamp(0., 1.))
        };
        self.s.color(c, self.ui.end)
    }
    fn spectrum_view(&self, cx: &Cx, color: u32, strip: bool) -> Div {
        let c = rgb(color);
        let v = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        let s = if v > 0. { 1. - min / v } else { 0. };
        let h = if s > 0. { Hsla::from(c).h } else { self.ui.hue };
        let origin = std::rc::Rc::new(std::cell::Cell::new((0., 0.)));
        let pos = origin.clone();
        let mut bar = div()
            .relative()
            .w(px(216.))
            .h(px(if strip { 15. } else { 106. }))
            .rounded(px(7.))
            .overflow_hidden()
            .cursor_crosshair();
        let mix = |a, b| {
            linear_gradient(
                90.,
                linear_color_stop(rgb(a), 0.),
                linear_color_stop(rgb(b), 1.),
            )
        };
        if strip {
            bar = bar.child(row().size_full().children((0..6).map(|i| {
                div().flex_1().h_full().bg(mix(
                    hsv(i as f32 / 6., 1., 1.),
                    hsv((i + 1) as f32 / 6., 1., 1.),
                ))
            })))
        } else {
            bar = bar
                .bg(mix(0xffffff, hsv(h, 1., 1.)))
                .child(div().size_full().bg(linear_gradient(
                    180.,
                    linear_color_stop(rgba(0), 0.),
                    linear_color_stop(black(), 1.),
                )))
        }
        bar.child(
            at(
                if strip { h * 206. } else { s * 206. },
                if strip { 2. } else { (1. - v) * 96. },
            )
            .size(px(10.))
            .rounded_full()
            .border_2()
            .border_color(white())
            .shadow_md(),
        )
        .child(
            div().absolute().top_0().left_0().size_full().child(
                canvas(
                    move |b, _, _| pos.set((f32::from(b.origin.x), f32::from(b.origin.y))),
                    |_, _, _, _| {},
                )
                .size_full(),
            ),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                let (left, top) = origin.get();
                a.ui.entry = None;
                a.drag = Some((Drag::Spectrum(strip, h, s, v), left, top, a.s.clone()));
                a.spectrum(
                    strip,
                    (f32::from(e.position.x) - left) / 216.,
                    (f32::from(e.position.y) - top) / 106.,
                    h,
                    s,
                    v,
                );
                cx.notify()
            }),
        )
    }
}
#[cfg(test)]
mod spectrum_tests {
    use super::hsv;
    #[test]
    fn hue_wheel() {
        assert_eq!(hsv(0., 1., 1.), 0xff0000);
        assert_eq!(hsv(1. / 3., 1., 1.), 0x00ff00);
        assert_eq!(hsv(2. / 3., 1., 1.), 0x0000ff);
    }
}

const GROUPS: [(&str, &str); 5] = [
    ("grid", "All settings"),
    ("palette", "Appearance"),
    ("pointer", "Editing"),
    ("play", "Presentation"),
    ("sparkles", "Agentic Core"),
];
const OPTIONS: [(usize, &str, &str); 6] = [
    (
        1,
        "Opaque panels",
        "Use a solid background for the toolbar and side panels.",
    ),
    (
        2,
        "Direct selection",
        "Select a nested layer on the first click.",
    ),
    (
        2,
        "Keep drawing",
        "Keep the tool active after creating a shape or frame.",
    ),
    (
        3,
        "Reduce motion",
        "Minimize interface motion and skip transitions during playback.",
    ),
    (
        2,
        "Snapping",
        "Align with slide margins, centers and objects. Hold ⌥ to pause.",
    ),
    (
        2,
        "Wrap cursor",
        "Continue dragging numeric fields across screen edges.",
    ),
];
fn matches_setting(index: usize, section: usize, query: &str) -> bool {
    let (group, name, desc) = OPTIONS[index];
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        section == 0 || group == section
    } else {
        let text = format!("{} {name} {desc}", GROUPS[group].1).to_lowercase();
        q.split_whitespace().all(|word| text.contains(word))
    }
}
fn drag_region() -> Div {
    space()
        .h_full()
        .min_w(px(24.))
        .on_mouse_down(MouseButton::Left, |e, w, _| {
            if e.click_count == 2 {
                w.zoom_window()
            } else {
                w.start_window_move()
            }
        })
}
fn primary(cx: &Cx, id: &'static str, label: &'static str, c: Cmd) -> Stateful<Div> {
    row()
        .id(SharedString::from(format!("main-{c:?}")))
        .h(px(TAB))
        .px(px(8.))
        .gap(px(5.))
        .rounded(px(7.))
        .bg(rgb(SELECTED))
        .text_color(white())
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x508cff)))
        .child(icon(id).text_color(white()))
        .child(label)
        .on_click(cx.listener(move |a, _, w, cx| a.run(c, w, cx)))
}
fn group_title(t: &'static str) -> Div {
    row()
        .h(px(24.))
        .text_size(px(12.))
        .text_color(ink(0.65))
        .font_weight(FontWeight::MEDIUM)
        .child(t)
}
impl Editor {
    fn search_box(&self, cx: &Cx) -> Stateful<Div> {
        let filled = !self.ui.search.is_empty();
        row()
            .id("search-settings")
            .cursor_text()
            .w(px(208.))
            .h(px(28.))
            .gap(px(GAP))
            .px(px(GAP))
            .rounded(px(7.))
            .bg(rgba(FIELD))
            .border_1()
            .border_color(if self.ui.searching {
                rgb(ACCENT).into()
            } else {
                ink(0.07)
            })
            .child(icon("search"))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(ink(if filled { 1. } else { 0.55 }))
                    .child(if filled {
                        self.ui.search.clone()
                    } else {
                        "Search settings".into()
                    }),
            )
            .when(!filled, |d| d.child(sub("⌘F")))
            .when(filled, |d| d.child(tool(cx, "x", Cmd::ClearSearch)))
            .on_click(cx.listener(|a, _, w, cx| a.run(Cmd::Search, w, cx)))
    }
    fn titlebar(&self, cx: &Cx, narrow: bool) -> Div {
        use Cmd::*;
        let bar = row()
            .h(px(TITLE))
            .flex_shrink_0()
            .pl(px(84.))
            .pr(px(if self.ui.settings || self.ui.home {
                GUTTER
            } else {
                10.
            }))
            .gap(px(4.));
        if self.ui.settings {
            return bar
                .child(icon("settings"))
                .child(div().ml(px(4.)).child("Settings"))
                .child(drag_region())
                .when(narrow, |d| d.child(self.search_box(cx)).child(sep()))
                .child(keycap("Esc"))
                .child(tool(cx, "x", Settings));
        }
        if self.ui.home {
            return bar
                .child(icon("slide"))
                .child(
                    div()
                        .ml(px(4.))
                        .font_weight(FontWeight::MEDIUM)
                        .child("Deck Studio"),
                )
                .child(sub(format!(
                    "{}  ·  {}",
                    env!("CARGO_PKG_VERSION"),
                    crate::RELEASE
                )))
                .child(drag_region())
                .child(tool(cx, "command", Commands(false)))
                .child(tool(cx, "settings", Settings));
        }
        let title = self.doc_title();
        let shorten = |value: &str, size: f32, width: f32| {
            cx.text_system()
                .line_wrapper(font(".SystemUIFont"), px(size))
                .truncate_line(value.to_string().into(), px(width), "…", &mut vec![])
        };
        let suspended_errors = self
            .ui
            .suspended
            .iter()
            .filter(|d| d.dirty && d.draft_failed)
            .count();
        bar.child(tool(cx, "home", Home))
            .when(self.ui.agent.is_some(), |d| {
                d.child(button(cx, "sparkles", "MCP", AgentSettings, true).text_color(rgb(ACCENT)))
            })
            .when(suspended_errors > 0, |d| {
                d.child(
                    plate(false)
                        .id("suspended-errors-pill")
                        .px(px(6.))
                        .text_size(px(11.))
                        .text_color(rgb(0xf38b80))
                        .child(format!(
                            "{suspended_errors} draft {}",
                            if suspended_errors == 1 {
                                "error"
                            } else {
                                "errors"
                            }
                        ))
                        .on_click(cx.listener(|a, _, w, cx| a.run(Home, w, cx))),
                )
            })
            .when(!self.ui.slide_grid, |d| d.child(tool(cx, "sidebar", Hide)))
            .child(sep())
            .child(
                row()
                    .px(px(6.))
                    .h(px(TAB))
                    .gap(px(GAP))
                    .min_w_0()
                    .overflow_hidden()
                    .child(icon("slide"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .min_w_0()
                            .max_w(px(if narrow { 126. } else { 206. }))
                            .truncate()
                            .child(shorten(&title, 13., if narrow { 116. } else { 194. })),
                    )
                    .id("document-name")
                    .tooltip(move |_, cx| cx.new(|_| Hint(title.clone())).into())
                    .when(self.ui.recovery.dirty, |d| {
                        d.child(div().size(px(6.)).rounded_full().flex_shrink_0().bg(rgb(
                            if self.ui.recovery.failed {
                                0xf38b80
                            } else {
                                ACCENT
                            },
                        )))
                        .when(!narrow, |d| {
                            d.child(
                                sub(self.ui.recovery.status())
                                    .text_size(px(11.))
                                    .text_color(rgb(if self.ui.recovery.failed {
                                        0xf38b80
                                    } else {
                                        MUTED
                                    })),
                            )
                        })
                    }),
            )
            .when(self.status != "Edited" && !self.status.is_empty(), |d| {
                let message = self.status.clone();
                d.child(
                    row()
                        .id("editor-status")
                        .min_w_0()
                        .max_w(px(if narrow { 86. } else { 150. }))
                        .child(
                            sub(shorten(&message, 11., if narrow { 82. } else { 146. }))
                                .truncate()
                                .text_size(px(11.)),
                        )
                        .tooltip(move |_, cx| cx.new(|_| Hint(message.clone())).into()),
                )
            })
            .child(drag_region())
            .child(tool(cx, "undo", Undo).when(self.undo.is_empty(), |d| d.opacity(0.4)))
            .child(tool(cx, "redo", Redo).when(self.redo.is_empty(), |d| d.opacity(0.4)))
            .child(sep())
            .child(tool(cx, "open", Open))
            .child(tool(cx, "save", Save(false)))
            .child(
                row()
                    .id("export-menu")
                    .h(px(TAB))
                    .px(px(7.))
                    .rounded(px(R))
                    .justify_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink(0.76))
                    .cursor_pointer()
                    .hover(|s| s.bg(ink(0.08)).text_color(ink(1.)))
                    .tooltip(|_, cx| cx.new(|_| Hint("Export PDF or PowerPoint…".into())).into())
                    .gap(px(5.))
                    .child(icon("export"))
                    .when(!narrow, |d| {
                        d.child(if self.ui.exporting {
                            "Exporting…"
                        } else {
                            "Export"
                        })
                    })
                    .on_click(cx.listener(|a, _, w, cx| a.run(ExportMenu, w, cx))),
            )
            .child(sep())
            .when(!narrow, |d| d.child(tool(cx, "search", Find(false))))
            .child(tool(cx, "command", Commands(false)))
            .child(tool(cx, "settings", Settings))
            .child(
                div().ml(px(6.)).child(
                    row()
                        .id("present-button")
                        .h(px(TAB))
                        .px(px(10.))
                        .gap(px(5.))
                        .rounded(px(7.))
                        .bg(rgb(SELECTED))
                        .text_color(white())
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x508cff)))
                        .tooltip(|_, cx| {
                            cx.new(|_| Hint("Present from here  ·  ⇧Click from start".into()))
                                .into()
                        })
                        .child(icon("play").text_color(white()))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .child("Present")
                        .on_click(cx.listener(|a, e: &ClickEvent, w, cx| {
                            a.run(
                                if e.modifiers().shift {
                                    PlayFromStart
                                } else {
                                    Play
                                },
                                w,
                                cx,
                            )
                        })),
                ),
            )
    }
    fn dock(&self, cx: &Cx, cw: f32) -> Div {
        use Cmd::*;
        let mut dock = row()
            .h(px(DOCK_HEIGHT))
            .p(px(5.))
            .gap(px(2.))
            .rounded(px(14.))
            .border_1()
            .border_color(ink(0.14))
            .bg(rgba(if self.ui.prefs.solid {
                0x272729ff
            } else {
                FLOAT
            }))
            .shadow_lg();
        if let Some(edit) = self.ui.crop {
            return self.crop_dock(cx, dock, edit.placement);
        }
        let mut cells = Vec::new();
        let mut selected = None;
        let mut offset = 0.;
        let shape = self.ui.tool.filter(|k| k.vector()).unwrap_or(Kind::Ellipse);
        for (i, (id, cmd)) in [
            ("pointer", SelectTool),
            ("hand", Hand),
            ("frame", Insert(Kind::Frame)),
            ("rect", Insert(Kind::Rectangle)),
            (kind_icon(shape), Insert(shape)),
            ("shapes", Commands(true)),
            ("text", Insert(Kind::Text)),
            ("auto", Group),
            ("square-plus", More),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 2 || i == 6 || (i == 8 && cw >= 500.) {
                cells.push(sep().into_any_element());
                offset += 11.;
            }
            let active = match cmd {
                More => {
                    self.ui.palette.as_ref().is_some_and(|p| p.blocks)
                        || self.ui.tool.is_some_and(|k| k.block() || k == Kind::Icon)
                }
                SelectTool => {
                    self.ui.tool.is_none()
                        && !self.ui.hand
                        && !self.ui.space_pan
                        && self.ui.photo_tool.is_none()
                        && self.ui.palette.is_none()
                }
                Commands(true) => self.ui.palette.as_ref().is_some_and(|p| p.shapes),
                Hand => self.ui.hand || self.ui.space_pan,
                Insert(k) => self.ui.tool == Some(k),
                _ => false,
            };
            let disabled = matches!(cmd, Group) && self.s.sel.is_empty();
            let width = if i == 8 && cw >= 500. { 84. } else { TOOL };
            if active {
                selected = Some((offset, width));
            }
            offset += width + 2.;
            cells.push(
                row()
                    .id(("tool", i))
                    .size(px(TOOL))
                    .justify_center()
                    .rounded(px(9.))
                    .cursor_pointer()
                    .when(!active && !disabled, |d| d.hover(|h| h.bg(ink(0.1))))
                    .child(icon(id).size(px(17.)).text_color(ink(if active {
                        1.
                    } else if disabled {
                        0.3
                    } else {
                        0.85
                    })))
                    .when(i == 8 && cw >= 500., |d| {
                        d.w(px(84.))
                            .gap(px(6.))
                            .when(!active, |d| d.bg(ink(0.075)))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Insert"),
                            )
                    })
                    .when(disabled, |d| d.cursor_default())
                    .tooltip(move |_, cx| {
                        cx.new(|_| {
                            Hint(if id == "minus" {
                                "Line    L".to_string()
                            } else if disabled {
                                "Select layers to create an auto layout".into()
                            } else {
                                hint(id).into()
                            })
                        })
                        .into()
                    })
                    .when(!disabled, |d| {
                        d.on_click(cx.listener(move |a, _, w, cx| a.run(cmd, w, cx)))
                    })
                    .into_any_element(),
            );
        }
        let reduce = self.ui.prefs.reduce;
        if let Some((left, width)) = selected {
            dock = dock.relative().child(
                at(5., 5.).size_full().child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| {
                            let x = track(w, "dock-left".into(), left, reduce);
                            let width = track(w, "dock-width".into(), width, reduce);
                            let r = Bounds::new(
                                b.origin + point(px(x), px(0.)),
                                size(px(width), px(TOOL)),
                            );
                            w.paint_quad(gpui::fill(r, rgb(SELECTED)).corner_radii(px(9.)));
                        },
                    )
                    .size_full(),
                ),
            );
        }
        dock.children(cells)
    }
    fn preferences(&self, cx: &Cx, width: f32) -> Div {
        use Cmd::*;
        let narrow = width < NARROW;
        let p = &self.ui.prefs;
        let mut nav = if narrow {
            row().gap(px(4.))
        } else {
            col()
                .w(px(240.))
                .px(px(GUTTER))
                .pt(px(16.))
                .gap(px(4.))
                .child(self.search_box(cx))
                .child(div().h(px(10.)))
        };
        for (i, (id, label)) in GROUPS.into_iter().enumerate() {
            nav = nav.child(
                button(
                    cx,
                    id,
                    label,
                    Category(i),
                    self.ui.category == i && self.ui.search.is_empty(),
                )
                .h(px(30.))
                .justify_start()
                .gap(px(10.)),
            )
        }
        let mut body = col()
            .w(px(640f32.min(width - if narrow { 80. } else { 320. })))
            .gap(px(if narrow { 10. } else { 18. }))
            .py(px(if narrow { 16. } else { 40. }));
        let mut navigation = Some(nav);
        if narrow {
            body = body.child(navigation.take().unwrap())
        }
        let title = if self.ui.search.trim().is_empty() {
            GROUPS[self.ui.category].1
        } else {
            "Search results"
        };
        body = body.child(heading(title));
        let mut found = false;
        for (group, (_, title)) in GROUPS.iter().enumerate().skip(1) {
            let visible: Vec<_> = (0..OPTIONS.len())
                .filter(|i| {
                    OPTIONS[*i].0 == group && matches_setting(*i, self.ui.category, &self.ui.search)
                })
                .collect();
            if visible.is_empty() {
                continue;
            }
            found = true;
            let mut card = col()
                .bg(rgb(SURFACE))
                .rounded(px(12.))
                .border_1()
                .border_color(ink(0.06))
                .px(px(GUTTER));
            for (j, &i) in visible.iter().enumerate() {
                let (_, name, description) = OPTIONS[i];
                let on = [
                    p.solid, p.direct, p.sticky, p.reduce, !p.no_snap, !p.no_wrap,
                ][i];
                let reduce = p.reduce;
                let toggle = div().w(px(30.)).h(px(18.)).flex_shrink_0().child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| {
                            let x = track(
                                w,
                                ("settings-switch", i).into(),
                                if on { 1. } else { 0. },
                                reduce,
                            )
                            .clamp(0., 1.);
                            w.paint_quad(gpui::fill(b, ink(0.17)).corner_radii(px(9.)));
                            let mut color: Hsla = rgb(SELECTED).into();
                            color.a = x;
                            w.paint_quad(gpui::fill(b, color).corner_radii(px(9.)));
                            let knob = Bounds::new(
                                b.origin + point(px(3. + 12. * x), px(3.)),
                                size(px(12.), px(12.)),
                            );
                            w.paint_quad(gpui::fill(knob, white()).corner_radii(px(6.)));
                        },
                    )
                    .size_full(),
                );
                card = card.child(
                    row()
                        .id(("pref", i))
                        .py(px(if narrow { 8. } else { 14. }))
                        .gap(px(16.))
                        .hover(|s| s.bg(ink(0.025)))
                        .when(j > 0, |d| d.border_t_1().border_color(ink(0.065)))
                        .cursor_pointer()
                        .child(
                            col()
                                .flex_1()
                                .gap(px(4.))
                                .child(div().font_weight(FontWeight::MEDIUM).child(name))
                                .child(sub(description)),
                        )
                        .child(toggle)
                        .on_click(cx.listener(move |a, _, w, cx| a.run(Pref(i), w, cx))),
                )
            }
            let mut block = col().gap(px(if narrow { 2. } else { 6. }));
            if *title
                != if self.ui.search.is_empty() {
                    GROUPS[self.ui.category].1
                } else {
                    ""
                }
            {
                block = block.child(group_title(title))
            }
            body = body.child(block.child(card));
        }
        let query = self.ui.search.trim().to_lowercase();
        if (query.is_empty() && matches!(self.ui.category, 0 | 4))
            || (!query.is_empty()
                && query.split_whitespace().all(|word| {
                    "agentic core mcp codex json local server агенты агент".contains(word)
                }))
        {
            found = true;
            let live = self.ui.agent.as_ref();
            let mut session = row().gap(px(12.)).child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        row()
                            .gap(px(7.))
                            .child(div().size(px(7.)).rounded_full().bg(rgb(if live.is_some() {
                                ACCENT
                            } else {
                                MUTED
                            })))
                            .child(div().font_weight(FontWeight::MEDIUM).child(
                                if live.is_some_and(|s| s.read_only) {
                                    "Sharing · Read only"
                                } else if live.is_some() {
                                    "Sharing · Edit and export"
                                } else {
                                    "Local MCP server"
                                },
                            )),
                    )
                    .child(
                        sub(if self.ui.home {
                            "Open a presentation to enable sharing.".to_string()
                        } else {
                            self.doc_title()
                        })
                        .truncate(),
                    ),
            );
            if let Some(active) = live {
                session = session
                    .child(sub(format!("{} calls", active.calls)))
                    .child(button(cx, "x", "Stop sharing", AgentStop, false));
            } else if !self.ui.home {
                session = session
                    .child(button(cx, "eye", "Read only", AgentShare(true), false))
                    .child(primary(
                        cx,
                        "sparkles",
                        "Share this deck",
                        AgentShare(false),
                    ));
            }
            let card=col().px(px(GUTTER)).rounded(px(12.)).border_1().border_color(ink(0.06)).bg(rgb(SURFACE))
              .child(col().gap(px(12.)).py(px(14.)).child(session)
                .child(sub("Local clients can read and preview hidden slides in both modes. Share this deck also allows edits and exports. Going Home or switching decks ends access.")))
              .child(row().border_t_1().border_color(ink(0.065)).py(px(12.)).gap(px(8.))
                .child(col().flex_1().gap(px(4.)).child("Client configuration").child(sub("Copy once, then restart your client.")))
                .child(button(cx,"copy","Codex",AgentCopy(true),false))
                .child(button(cx,"copy","JSON",AgentCopy(false),false)))
              .when(!self.ui.agent_message.is_empty(),|d|d.child(sub(self.ui.agent_message.clone()).pb(px(12.)).text_color(rgb(ACCENT))));
            body = body.child(
                col()
                    .gap(px(6.))
                    .when(self.ui.category != 4 || !query.is_empty(), |d| {
                        d.child(group_title("Agentic Core"))
                    })
                    .child(card),
            );
            if self.ui.category == 4 {
                body=body.child(col().gap(px(8.)).child(group_title("Try a prompt"))
              .child(col().rounded(px(12.)).border_1().border_color(ink(0.06)).bg(rgb(SURFACE)).p(px(GUTTER)).gap(px(8.))
              .child("Review this deck for overflowing text and unreadable images. Show me the affected slides before making changes.")
              .child(sub("Agent edits support ⌘Z. Exports go to Documents/Deck Studio Exports."))));
            }
        }
        if !found {
            body = body.child(
                row()
                    .gap(px(12.))
                    .child(sub("No matching settings"))
                    .child(btn(cx, "Clear search", ClearSearch, true)),
            )
        }
        if self.ui.pref_error {
            body = body.child(sub(
                "Could not save preferences. Changes are active for this session.",
            ))
        }
        let content = inset().h_full().child(
            col()
                .id("settings-scroll")
                .size_full()
                .overflow_y_scroll()
                .items_center()
                .child(body),
        );
        row()
            .items_start()
            .flex_1()
            .min_h_0()
            .pr(px(GAP))
            .pb(px(GAP))
            .when(narrow, |d| d.pl(px(GAP)))
            .children(navigation)
            .child(content)
    }
    fn lounge(&self, cx: &Cx, width: f32) -> Div {
        use Cmd::*;
        if self.ui.settings {
            return self.preferences(cx, width);
        }
        let available = (width - 96.).min(944.);
        let mut content = col().w(px(available)).py(px(40.)).gap(px(20.)).child(
            row()
                .gap(px(8.))
                .child(heading("Presentations"))
                .child(space())
                .child(button(cx, "sparkles", "Studio Demo", Sample, false))
                .child(sep())
                .child(button(cx, "open", "Open file", Open, false))
                .child(primary(cx, "add", "New deck", Blank)),
        );
        if !self.ui.recovery.list.is_empty() || self.ui.recovery.damaged > 0 {
            let mut list = col().gap(px(8.)).child(header("Recover drafts"));
            for (i, d) in self.ui.recovery.list.iter().enumerate() {
                let mins = d.modified.elapsed().map_or(0, |t| t.as_secs() / 60);
                let age = match mins {
                    0 => "Just now".into(),
                    1..=59 => format!("{mins} min ago"),
                    60..=1439 => format!("{} h ago", mins / 60),
                    _ => format!("{} d ago", mins / 1440),
                };
                list = list.child(
                    row()
                        .id(("recover", i))
                        .px(px(GUTTER))
                        .h(px(60.))
                        .gap(px(12.))
                        .rounded(px(11.))
                        .bg(rgb(SURFACE))
                        .border_1()
                        .border_color(ink(0.09))
                        .cursor_pointer()
                        .hover(|r| r.bg(ink(0.10)))
                        .child(icon("history").size(px(18.)).text_color(rgb(ACCENT)))
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(d.name.clone()),
                                )
                                .child(sub(format!(
                                    "Recovered copy · ⌘S asks where to save · Slide {} of {} · {age}",
                                    d.slide + 1,
                                    d.count
                                ))),
                        )
                        .child(div().text_color(rgb(ACCENT)).child("Recover"))
                        .child(icon("right"))
                        .on_click(cx.listener(move |a, _, w, cx| a.run(Recover(i), w, cx))),
                )
            }
            if self.ui.recovery.damaged > 0 {
                list = list.child(sub(format!(
                    "Unreadable drafts kept on disk · {}",
                    self.ui.recovery.damaged
                )))
            }
            content = content.child(list);
        }
        let title = self.doc_title();
        let mut strip = row().gap(px(12.));
        let count = self.s.doc.slides.len();
        let start = self.s.i.saturating_sub(1).min(count.saturating_sub(3));
        let tile = (available - 2. * GUTTER - 2. - 24.) / 3.;
        for (i, s) in self.s.doc.slides.iter().enumerate().skip(start).take(3) {
            strip = strip.child(
                col()
                    .id(("cover", i))
                    .gap(px(6.))
                    .cursor_pointer()
                    .child(
                        div()
                            .w(px(tile))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .child(self.paper(s, tile / 1280., false)),
                    )
                    .child(
                        row()
                            .gap(px(6.))
                            .child(sub(format!("{:02}", i + 1)))
                            .when(i == self.s.i, |d| {
                                d.child(div().size(px(5.)).rounded_full().bg(rgb(ACCENT)))
                            }),
                    )
                    .hover(|d| d.opacity(0.85))
                    .on_click(cx.listener(move |a, _, w, cx| a.run(EditSlide(i), w, cx))),
            )
        }
        content = content.child(
            col()
                .p(px(GUTTER))
                .gap(px(12.))
                .rounded(px(14.))
                .border_1()
                .border_color(ink(0.08))
                .bg(rgb(SURFACE))
                .child(
                    row()
                        .gap(px(GAP))
                        .child(icon("slide"))
                        .child(
                            div()
                                .truncate()
                                .max_w(px(340.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(title),
                        )
                        .child(sub(format!(
                            "{count} {}",
                            if count == 1 { "slide" } else { "slides" }
                        )))
                        .child(space())
                        .child(button(cx, "", "Continue", Resume, true).child(icon("right"))),
                )
                .child(strip),
        );
        if !self.ui.suspended.is_empty() {
            content = content.child(group_title("Other drafts"))
        }
        for (i, doc) in self.ui.suspended.iter().enumerate() {
            let label = doc.title(i);
            let target_hint = if let Some(p) = &doc.path {
                format!(
                    "Original file · ⌘S saves to {}",
                    p.file_name().unwrap_or_default().to_string_lossy()
                )
            } else {
                "Unsaved draft · ⌘S asks where to save".into()
            };
            let mut row_el = row()
                .id(("draft", i))
                .px(px(GUTTER))
                .py(px(10.))
                .gap(px(12.))
                .rounded(px(11.))
                .bg(rgb(SURFACE))
                .border_1()
                .border_color(if doc.draft_failed {
                    rgb(0xf38b80).into()
                } else {
                    ink(0.08)
                })
                .cursor_pointer()
                .hover(|r| r.bg(ink(0.09)))
                .child(icon("slide"))
                .child(
                    col()
                        .min_w_0()
                        .flex_1()
                        .gap(px(2.))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(label),
                        )
                        .child(sub(format!(
                            "{target_hint} · {} slides",
                            doc.state.doc.slides.len()
                        )))
                        .when(doc.draft_failed, |c| {
                            c.child(
                                sub(format!(
                                    "Draft save failed: {}",
                                    doc.draft_error
                                        .as_deref()
                                        .unwrap_or("Unable to write draft")
                                ))
                                .text_color(rgb(0xf38b80)),
                            )
                        }),
                );
            if doc.draft_failed {
                row_el = row_el
                    .child(
                        plate(false)
                            .id(("retry-suspended", i))
                            .child("Retry")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |a, _, w, cx| {
                                    cx.stop_propagation();
                                    a.run(RetrySuspendedDraft(i), w, cx);
                                }),
                            ),
                    )
                    .child(
                        plate(true)
                            .id(("save-suspended", i))
                            .child("Save As…")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |a, _, w, cx| {
                                    cx.stop_propagation();
                                    a.run(SaveSuspendedAs(i), w, cx);
                                }),
                            ),
                    );
            }
            content = content
                .child(row_el.on_click(cx.listener(move |a, _, w, cx| a.run(Restore(i), w, cx))));
        }
        content = content.child(row().child(header("Recent files")));
        if !self.status.is_empty() && !matches!(self.status.as_str(), "Edited" | "Saved") {
            content = content.child(sub(self.status.clone()))
        }
        let mut list = col();
        if self.ui.prefs.recent.is_empty() {
            list = list.child(
                row()
                    .py(px(16.))
                    .border_t_1()
                    .border_color(ink(0.08))
                    .gap(px(10.))
                    .child(icon("open"))
                    .child(sub("Open or save a deck to find it here.")),
            )
        }
        for (i, p) in self.ui.prefs.recent.iter().enumerate() {
            list = list.child(
                row()
                    .id(("recent", i))
                    .py(px(12.))
                    .gap(px(12.))
                    .border_t_1()
                    .border_color(ink(0.07))
                    .hover(|d| d.bg(ink(0.03)))
                    .cursor_pointer()
                    .child(icon("slide"))
                    .child(
                        col()
                            .min_w_0()
                            .flex_1()
                            .gap(px(3.))
                            .child(
                                div().truncate().child(
                                    p.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string(),
                                ),
                            )
                            .child(sub(p.parent().unwrap_or(p).display().to_string()).truncate()),
                    )
                    .child(icon("right"))
                    .on_click(cx.listener(move |a, _, w, cx| a.run(Recent(i), w, cx))),
            )
        }
        col().flex_1().min_h_0().px(px(GAP)).pb(px(GAP)).child(
            inset().child(
                col()
                    .id("library")
                    .overflow_y_scroll()
                    .size_full()
                    .items_center()
                    .child(content.child(list)),
            ),
        )
    }
}
#[cfg(test)]
mod preference_tests {
    #[test]
    fn filter_by_group_and_words() {
        use super::matches_setting as hit;
        assert!(hit(1, 2, ""));
        assert!(!hit(1, 1, ""));
        assert!(hit(1, 1, "  Editing  nested "));
        assert!(hit(3, 0, "MOTION"));
        assert!(!hit(0, 0, "motion"));
        assert!(hit(0, 0, "  "));
    }
}

impl Editor {
    fn safety_banner(&self, cx: &Cx) -> Option<Div> {
        use Cmd::*;
        if let Some(err) = &self.ui.validation_error {
            return Some(
                row()
                    .flex_shrink_0()
                    .px(px(GUTTER))
                    .h(px(NOTICE_HEIGHT))
                    .gap(px(8.))
                    .bg(rgba(0x4a1f24ff))
                    .border_b_1()
                    .border_color(rgba(0xf38b8066))
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_color(rgb(0xfcd5d0))
                            .child(format!("Save blocked: {}", err.message)),
                    )
                    .when(err.slide.is_some(), |d| {
                        d.child(btn(cx, "Show layer", FocusValidationError, false))
                    })
                    .child(tool(cx, "x", DismissValidationError)),
            );
        }
        if self.ui.recovery.failed {
            let msg = self
                .ui
                .recovery
                .error
                .as_deref()
                .unwrap_or("Unable to write local draft");
            return Some(
                row()
                    .flex_shrink_0()
                    .px(px(GUTTER))
                    .h(px(NOTICE_HEIGHT))
                    .gap(px(8.))
                    .bg(rgba(0x4a251aff))
                    .border_b_1()
                    .border_color(rgba(0xf38b8066))
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_color(rgb(0xfcd5d0))
                            .child(format!("Draft save failed: {msg}")),
                    )
                    .child(btn(cx, "Retry", RetryDraft, false))
                    .child(btn(cx, "Save As…", Save(true), true)),
            );
        }
        None
    }
    fn conflict_modal(&self, cx: &Cx, h: f32) -> Div {
        use Cmd::*;
        let conflict = self.ui.conflict.as_ref().unwrap();
        let path_label = conflict.path.display().to_string();
        let age = conflict
            .disk_modified
            .and_then(|t| t.elapsed().ok())
            .map(|d| {
                let secs = d.as_secs();
                if secs < 60 {
                    format!("Modified {secs}s ago on disk")
                } else if secs < 3600 {
                    format!("Modified {}m ago on disk", secs / 60)
                } else {
                    format!("Modified {}h ago on disk", secs / 3600)
                }
            });
        let card = col()
            .occlude()
            .w(px(504.))
            .rounded(px(14.))
            .bg(rgb(0x222225))
            .border_1()
            .border_color(ink(0.15))
            .shadow_lg()
            .child(
                col()
                    .p(px(GUTTER))
                    .gap(px(6.))
                    .border_b_1()
                    .border_color(ink(0.09))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("File changed on disk"),
                    )
                    .child(sub(path_label).truncate())
                    .when_some(age, |d, s| d.child(sub(s))),
            )
            .child(
                col()
                    .p(px(GUTTER))
                    .gap(px(6.))
                    .child(sub("Changes compared to the file on disk:"))
                    .children(
                        conflict
                            .lines
                            .iter()
                            .map(|line| div().text_size(px(12.)).child(format!("• {line}"))),
                    ),
            )
            .child(
                row()
                    .px(px(GUTTER))
                    .py(px(12.))
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(ink(0.08))
                    .child(btn(cx, "Cancel", ConflictCancel, false))
                    .child(space())
                    .child(btn(cx, "Save Copy…", ConflictSaveCopy, false))
                    .child(
                        row()
                            .id("conflict-replace")
                            .justify_center()
                            .rounded(px(R))
                            .h(px(TAB))
                            .px(px(10.))
                            .bg(rgb(0xc84b31))
                            .text_color(white())
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0xdc5a3f)))
                            .child("Replace File")
                            .on_click(cx.listener(|a, _, w, cx| a.run(ConflictReplace, w, cx))),
                    ),
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(((h - 360.) / 2.).clamp(48., 160.)))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .size_full()
                    .occlude()
                    .bg(rgba(0x00000066))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|a, _, w, cx| a.run(ConflictCancel, w, cx)),
                    ),
            )
            .child(card)
    }
    fn quit_modal(&self, cx: &Cx, h: f32) -> Div {
        use Cmd::*;
        let issues = self.ui.quit_guard.as_ref().unwrap();
        let card = col()
            .occlude()
            .w(px(520.))
            .rounded(px(14.))
            .bg(rgb(0x222225))
            .border_1()
            .border_color(ink(0.15))
            .shadow_lg()
            .child(
                col()
                    .p(px(GUTTER))
                    .gap(px(4.))
                    .border_b_1()
                    .border_color(ink(0.09))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Unsaved drafts could not be written"),
                    )
                    .child(sub(
                        "Save a copy or retry before quitting to avoid losing work.",
                    )),
            )
            .child(
                col()
                    .p(px(GUTTER))
                    .gap(px(8.))
                    .children(issues.iter().enumerate().map(|(idx, issue)| {
                        let save_cmd = match issue.suspended {
                            Some(i) => SaveSuspendedAs(i),
                            None => Save(true),
                        };
                        row()
                            .id(("quit-issue", idx))
                            .p(px(10.))
                            .gap(px(10.))
                            .rounded(px(9.))
                            .bg(rgb(SURFACE))
                            .border_1()
                            .border_color(ink(0.08))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(issue.title.clone()),
                                    )
                                    .child(
                                        sub(issue.reason.clone())
                                            .text_color(rgb(0xf38b80))
                                            .truncate(),
                                    ),
                            )
                            .child(
                                plate(true)
                                    .id(("quit-save", idx))
                                    .child("Save As…")
                                    .on_click(
                                        cx.listener(move |a, _, w, cx| a.run(save_cmd, w, cx)),
                                    ),
                            )
                    })),
            )
            .child(
                row()
                    .px(px(GUTTER))
                    .py(px(12.))
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(ink(0.08))
                    .child(btn(cx, "Cancel", CancelQuit, false))
                    .child(space())
                    .child(btn(cx, "Retry Drafts", RetryAllDrafts, false))
                    .child(
                        row()
                            .id("quit-anyway")
                            .justify_center()
                            .rounded(px(R))
                            .h(px(TAB))
                            .px(px(10.))
                            .bg(rgb(0xc84b31))
                            .text_color(white())
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0xdc5a3f)))
                            .child("Quit Anyway")
                            .on_click(cx.listener(|a, _, w, cx| a.run(ForceQuit, w, cx))),
                    ),
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(((h - 380.) / 2.).clamp(48., 160.)))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .size_full()
                    .occlude()
                    .bg(rgba(0x00000066))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|a, _, w, cx| a.run(CancelQuit, w, cx)),
                    ),
            )
            .child(card)
    }
    fn slide_grid_view(&mut self, cx: &Cx, width: f32, delete_preview: bool) -> Div {
        use Cmd::*;
        self.ui.slide_bounds.borrow_mut().clear();
        let active = self.active_slides();
        let count = self.s.doc.slides.len();
        let can_delete = active.len() < count;
        let all_hidden = active.iter().all(|&i| self.s.doc.slides[i].hidden);
        let pad = 28.;
        let gap = 18.;
        let avail = (width - pad * 2.).max(320.);
        let cols = overview_columns(width);
        let tile_w = ((avail - gap * (cols as f32 - 1.)) / cols as f32).floor();
        let scale = (tile_w - 8.) / 1280.;
        let breaks = self
            .ui
            .slide_drop
            .map(|slot| self.s.doc.smart_breaks_after_move(&active, slot))
            .unwrap_or_default();

        let header_bar = row()
            .px(px(pad))
            .py(px(14.))
            .gap(px(8.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(ink(0.08))
            .child(icon("grid").size(px(16.)).text_color(rgb(ACCENT)))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Slide overview"),
            )
            .child(sub(format!(
                "{count} {}  ·  {} selected",
                if count == 1 { "slide" } else { "slides" },
                active.len()
            )))
            .child(space())
            .child(button(cx, "add", "New slide", New, false))
            .child(button(
                cx,
                if all_hidden { "eye" } else { "eye-off" },
                if all_hidden { "Show" } else { "Hide" },
                ToggleSlideHidden(None),
                false,
            ))
            .child(button(cx, "copy", "Duplicate", DupSlide, false))
            .child(if can_delete {
                button(cx, "trash", "Delete", DelSlide, false)
            } else {
                row()
                    .id("grid-trash-disabled")
                    .justify_center()
                    .rounded(px(R))
                    .h(px(TAB))
                    .px(px(8.))
                    .gap(px(6.))
                    .opacity(0.35)
                    .cursor_default()
                    .child(icon("trash"))
                    .child("Delete")
                    .tooltip(|_, cx| cx.new(|_| Hint("Keep at least one slide".into())).into())
            })
            .child(sep())
            .child(button(cx, "check", "Done", ToggleSlideGrid, true));

        if self.ui.last_grid != Some((self.s.i, cols)) {
            self.ui.grid_scroll.scroll_to_item(self.s.i);
            self.ui.last_grid = Some((self.s.i, cols));
        }
        let grid = div()
            .id("slide-grid-scroll")
            .track_scroll(&self.ui.grid_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(pad))
            .py(px(20.))
            .flex()
            .flex_wrap()
            .content_start()
            .gap(px(gap))
            .children((0..count).map(|i| {
                let s = &self.s.doc.slides[i];
                let is_current = i == self.s.i;
                let is_sel = active.contains(&i);
                let will_delete = delete_preview && is_sel;
                let bounds_ref = self.ui.slide_bounds.clone();
                let drop_before = self.ui.slide_drop == Some(i);
                let drop_after = i + 1 == count && self.ui.slide_drop == Some(count);
                let trans_label = motion::caption(s.transition);
                col()
                    .id(("grid-slide", i))
                    .relative()
                    .w(px(tile_w))
                    .gap(px(6.))
                    .cursor_pointer()
                    .when(drop_before, |d| {
                        d.child(
                            at(-gap * 0.5 - 1.5, 0.)
                                .w(px(3.))
                                .h(px((720. * scale) + 8.))
                                .rounded(px(2.))
                                .bg(rgb(ACCENT)),
                        )
                    })
                    .when(drop_after, |d| {
                        d.child(
                            at(tile_w + gap * 0.5 - 1.5, 0.)
                                .w(px(3.))
                                .h(px((720. * scale) + 8.))
                                .rounded(px(2.))
                                .bg(rgb(ACCENT)),
                        )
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
                        div()
                            .relative()
                            .p(px(2.))
                            .border_2()
                            .rounded(px(10.))
                            .border_color(if will_delete {
                                rgb(0xff9991).into()
                            } else if is_current {
                                rgb(ACCENT).into()
                            } else if is_sel {
                                rgba(0x68a6ffaa).into()
                            } else {
                                ink(0.08)
                            })
                            .when(!is_sel, |d| d.hover(|h| h.border_color(ink(0.32))))
                            .when(s.hidden, |d| d.opacity(0.42))
                            .child(
                                div()
                                    .rounded(px(7.))
                                    .overflow_hidden()
                                    .child(self.paint_slide(s, scale, false, true)),
                            ),
                    )
                    .child(
                        row()
                            .px(px(4.))
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if will_delete {
                                        0xff9991
                                    } else if is_sel {
                                        ACCENT
                                    } else {
                                        MUTED
                                    }))
                                    .child(format!("{:02}", i + 1)),
                            )
                            .when(will_delete, |d| {
                                d.child(icon("trash").size(px(12.)).text_color(rgb(0xff9991)))
                            })
                            .when(s.hidden, |d| {
                                d.child(icon("eye-off").size(px(12.)).text_color(rgb(MUTED)))
                            })
                            .child(space())
                            .when_some(trans_label, |d, label| {
                                d.child(sub(label).text_color(rgb(if s.transition == 3 {
                                    ACCENT
                                } else {
                                    MUTED
                                })))
                                .child(sep())
                            })
                            .child(sub(format!(
                                "{} {}",
                                s.nodes.len(),
                                if s.nodes.len() == 1 {
                                    "layer"
                                } else {
                                    "layers"
                                }
                            ))),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |a, e, w, cx| a.slide_pointer(i, e, w, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |a, e, w, cx| a.slide_pointer(i, e, w, cx)),
                    )
            }));

        let mut root = col().flex_1().min_h_0().bg(rgb(CANVAS)).child(header_bar);
        if !breaks.is_empty() {
            let label = breaks
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            root = root.child(
                row()
                    .flex_shrink_0()
                    .px(px(pad))
                    .py(px(6.))
                    .gap(px(6.))
                    .bg(rgba(0x4a3010ff))
                    .border_b_1()
                    .border_color(rgba(0xd9770688))
                    .text_size(px(12.))
                    .text_color(rgb(0xfde68a))
                    .child(format!(
                        "Reordering will change Smart → Fade on slide {}",
                        label
                    )),
            );
        }
        root.child(grid)
    }
    fn sliding(&self, key: &'static str, index: usize, count: usize) -> Div {
        let reduce = self.ui.prefs.reduce;
        let context = (self.s.sel.last().copied(), self.s.i, count);
        segment().relative().child(
            at(0., 0.).size_full().child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, _| {
                        let (pos, running) = w.with_global_id(key.into(), |id, w| {
                            w.with_element_state(
                                id,
                                |previous: Option<(
                                    (Option<Id>, usize, usize),
                                    motion::TabSlide,
                                )>,
                                 _| {
                                    let mut motion =
                                        previous.filter(|p| p.0 == context).map(|p| p.1);
                                    let init = motion.is_none();
                                    let mut slide = motion.take().unwrap_or_default();
                                    let result = slide.position(
                                        index as f32,
                                        reduce || init,
                                        std::time::Instant::now(),
                                    );
                                    (result, (context, slide))
                                },
                            )
                        });
                        if running {
                            w.request_animation_frame()
                        }
                        let stride = (f32::from(bounds.size.width) - 2.) / count as f32;
                        let r = Bounds::new(
                            bounds.origin + point(px(2. + pos * stride), px(2.)),
                            size(px(stride - 2.), bounds.size.height - px(4.)),
                        );
                        w.paint_quad(gpui::fill(r, ink(0.10)).corner_radii(px(R)));
                    },
                )
                .size_full(),
            ),
        )
    }
}

// Store animation state on the control, not the document. Unmounted controls
// disappear with their GPUI element state, including recycled sidebar rows.
fn track(w: &mut Window, key: ElementId, target: f32, reduce: bool) -> f32 {
    let (pos, running) = w.with_global_id(key, |id, w| {
        w.with_element_state(id, |previous: Option<motion::TabSlide>, _| {
            let init = previous.is_none();
            let mut spring = previous.unwrap_or_default();
            let result = spring.position(target, reduce || init, std::time::Instant::now());
            (result, spring)
        })
    });
    if running {
        w.request_animation_frame()
    }
    pos
}
fn transition_grid(cx: &Cx, index: usize, reduce: bool) -> Div {
    let index = index.min(7);
    let highlight = canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let x = track(w, "transition-x".into(), (index % 4) as f32, reduce);
            let y = track(w, "transition-y".into(), (index / 4) as f32, reduce);
            let stride = (f32::from(b.size.width) - 2.) / 4.;
            let r = Bounds::new(
                b.origin + point(px(2. + x * stride), px(2. + y * (TAB + 2.))),
                size(px(stride - 2.), px(TAB)),
            );
            w.paint_quad(gpui::fill(r, ink(0.11)).corner_radii(px(R)));
        },
    )
    .size_full();
    col()
        .relative()
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(8.))
        .bg(ink(0.038))
        .child(at(0., 0.).size_full().child(highlight))
        .children(motion::TRANSITIONS.chunks(4).enumerate().map(|(y, names)| {
            row()
                .gap(px(2.))
                .children(names.iter().enumerate().map(|(x, name)| {
                    let i = 4 * y + x;
                    btn(cx, name, Cmd::Transition(i as u8), false)
                        .flex_1()
                        .px_0()
                        .text_color(ink(if i == index { 1. } else { 0.72 }))
                }))
        }))
}
impl Editor {
    fn context_menu(
        &self,
        cx: &Cx,
        items: Vec<(&'static str, Cmd)>,
        [x, y]: [f32; 2],
        [width, height]: [f32; 2],
    ) -> Div {
        use Cmd::*;
        let dismiss = || {
            cx.listener(|a, _: &MouseDownEvent, _, cx| {
                a.ui.zoom_menu = false;
                a.ui.tree.picking = false;
                a.ui.tree.hovered = None;
                a.ui.slide_menu = None;
                a.ui.menu = None;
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
                at(
                    x.clamp(8., width - 232.),
                    y.clamp(8., (height - (items.len() as f32 * 30. + 24.)).max(8.)),
                )
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(entrance(
                    col()
                        .p(px(6.))
                        .w(px(224.))
                        .rounded(px(12.))
                        .shadow_lg()
                        .bg(rgba(FLOAT))
                        .border_1()
                        .border_color(ink(0.14))
                        .children(items.into_iter().map(|(label, cmd)| {
                            let (glyph, key) = match cmd {
                                New => ("add", "⌘N"),
                                DupSlide | Copy => ("copy", "⌘D"),
                                SmartCopy => ("sparkles", ""),
                                ToggleSlideHidden(_) => (
                                    if self.s.slide().hidden {
                                        "eye"
                                    } else {
                                        "eye-off"
                                    },
                                    "",
                                ),
                                ClearSlide => ("x", ""),
                                Delete | DelSlide => ("trash", "⌫"),
                                CopyStyle => ("palette", "⌥⌘C"),
                                PasteStyle => ("palette", "⌥⌘V"),
                                CopyLayers => ("copy", "⌘C"),
                                CutLayers => ("unlink", "⌘X"),
                                PasteLayers(_) => ("plus-square", ""),
                                Group => ("auto", "⇧A"),
                                Ungroup => ("unlink", "⌥⌘G"),
                                ChooseLayer => ("layers", ""),
                                Rename(_) => ("pencil", "⌘R"),
                                Parent => ("up", "⇧↵"),
                                Order(true) => ("front", ""),
                                Order(false) => ("back", ""),
                                FocusSelection => ("fit", "⇧2"),
                                Fit => ("fit", "⌘0"),
                                Scale(100) => ("", "⌘1"),
                                Scale(_) => ("", ""),
                                Distribute(0) => ("move", ""),
                                _ => ("move-vertical", ""),
                            };
                            plate(false)
                                .id(label)
                                .justify_start()
                                .gap(px(10.))
                                .h(px(30.))
                                .text_size(px(12.))
                                .when(!glyph.is_empty(), |d| d.child(icon(glyph).size(px(14.))))
                                .when(glyph.is_empty(), |d| d.child(div().w(px(14.))))
                                .child(label)
                                .child(space())
                                .when(!key.is_empty(), |d| d.child(sub(key).text_size(px(11.))))
                                .when(matches!(cmd, DelSlide | ClearSlide | Delete), |d| {
                                    d.text_color(rgb(0xff9991))
                                })
                                .on_click(cx.listener(move |a, _, w, cx| a.run(cmd, w, cx)))
                        })),
                    "context-menu".into(),
                    self.ui.prefs.reduce,
                )),
            )
    }
}

impl Editor {
    fn align_controls(&self, cx: &Cx, mut s: Div) -> Div {
        use Cmd::*;
        if self.s.sel.len() > 1 {
            s = s.child(
                row().gap(px(GAP)).child(sub("Align to")).child(
                    segment()
                        .flex_1()
                        .child(
                            btn(cx, "Selection", AlignParent(false), !self.ui.align_parent)
                                .px(px(4.))
                                .flex_1(),
                        )
                        .child(
                            btn(cx, "Parent", AlignParent(true), self.ui.align_parent)
                                .px(px(4.))
                                .flex_1(),
                        ),
                ),
            );
        }
        s = s.child(row().justify_between().children((0..6).map(|i| {
            plate(false)
                .id(("align", i))
                .px_0()
                .size(px(26.))
                .child(icon(palette::ALIGN_ICONS[i]))
                .tooltip(move |_, cx| cx.new(|_| Hint(palette::ALIGN_NAMES[i].into())).into())
                .on_click(cx.listener(move |a, _, w, cx| a.run(Align(i), w, cx)))
        })));
        if self.s.sel.len() >= 3 {
            s = s.child(
                row()
                    .gap(px(GAP))
                    .child(
                        button(cx, "move", "Distribute H", Distribute(0), false)
                            .flex_1()
                            .px(px(6.))
                            .text_size(px(11.)),
                    )
                    .child(
                        button(cx, "move-vertical", "Distribute V", Distribute(1), false)
                            .flex_1()
                            .px(px(6.))
                            .text_size(px(11.)),
                    ),
            );
        }
        s
    }
}
