pub(super) fn entrance(d: Div, id: SharedString, reduce: bool) -> AnyElement {
    if reduce {
        return d.into_any_element();
    }
    let (duration, rise) = match id.as_ref() {
        "dock" | "image-tools" => (320, 14.),
        "command-box" | "data-sheet" | "icon-panel" | "photos" | "edit-sheet" => (285, 16.),
        "text-tools" | "typefaces" => (175, 5.),
        "context-menu" => (140, -3.),
        _ => (225, 8.),
    };
    d.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(duration)),
        move |d, t| {
            let remaining = 1. - motion::panel(t);
            d.top(px(rise * remaining))
                .opacity(0.08 + 0.92 * motion::panel((t * 1.6).min(1.)))
        },
    )
    .into_any_element()
}
fn styled_code(line: String, language: u8) -> StyledText {
    static TOKEN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r##""(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|//.*|#.*|\b\d+(?:\.\d+)?\b|\b[A-Za-z_]\w*\b"##,
        )
        .unwrap()
    });
    let mut highlights = vec![];
    if language != 4 {
        for m in TOKEN.find_iter(&line) {
            let v = m.as_str();
            let color = if v.starts_with(['\'', '"']) {
                0xaddb92
            } else if v.starts_with("//") || v.starts_with('#') {
                0x818b9e
            } else if v.as_bytes()[0].is_ascii_digit() {
                0xffba78
             } else if match language {
                0 => "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while",
                1 => "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield",
                2 => "as async await break case catch class const continue default else export extends false finally for from function if import in let new null of return static switch this throw true try typeof var while yield",
                _ => "true false null",
            }.split_ascii_whitespace().any(|k|k==v) {
                0xd6acff
            } else if line[m.end()..].starts_with(['(', '!']) {
                0x84bfff
            } else {
                continue;
            };
            highlights.push((
                m.range(),
                HighlightStyle {
                    color: Some(rgb(color).into()),
                    ..Default::default()
                },
            ))
        }
    }
    StyledText::new(line).with_highlights(highlights)
}
fn code_line(i: usize, line: StyledText, size: f32, lit: bool) -> Div {
    row()
        .flex_shrink_0()
        .h(px(size * 1.52))
        .line_height(px(size * 1.52))
        .text_size(px(size))
        .font_family("Menlo")
        .text_color(rgb(0xe4e9f2))
        .whitespace_nowrap()
        .when(lit, |d| d.bg(rgba(0x779cff38)))
        .child(
            div()
                .w(px(size * 2.7))
                .text_right()
                .mr(px(size))
                .text_color(rgb(0x8290a4))
                .child(format!("{}", i + 1)),
        )
        .child(line)
}
fn render_block(n: &Node, z: f32, b: f32, h: f32, preset: usize) -> Div {
    block_with_progress(n, z, b, h, 1., preset)
}
fn block_with_progress(n: &Node, z: f32, b: f32, h: f32, time: f32, preset: usize) -> Div {
    let base = div()
        .relative()
        .size_full()
        .overflow_hidden()
        .rounded(px(n.radius * z));
    if n.kind == Kind::Code {
        let lines = n.text.split('\n').collect::<Vec<_>>();
        let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let font = (n.font * z)
            .min(b / (cols as f32 * 0.61 + 4.))
            .min(h / (lines.len() as f32 * 1.52 + 3.4));
        return base
            .bg(rgb(n.color))
            .flex()
            .flex_col()
            .pt(px(font * 0.75))
            .child(
                row()
                    .pl(px(font * 1.15))
                    .h(px(font * 1.7))
                    .text_color(rgb(0xb1bdce))
                    .text_size(px(font * 0.76))
                    .child(blocks::LANGS[n.variant.min(4) as usize]),
            )
            .children(lines.iter().enumerate().map(|(i, l)| {
                code_line(
                    i,
                    styled_code(l.replace('\t', "    "), n.variant),
                    font,
                    n.highlight == i + 1,
                )
            }));
    }
    let data = blocks::stored_grid(&n.text);
    let rows = data.len();
    let cols = data[0].len();
    if n.kind == Kind::Table {
        let layout = blocks::table_layout(n);
        let data = &layout.cells;
        let rh = h / rows as f32;
        let cw = b / cols as f32;
        let font = (n.font * z).min(rh * 0.56).min(cw * 0.18);
        let light = rgb(n.color);
        let dark = light.r * 0.3 + light.g * 0.59 + light.b * 0.11 > 0.57;
        return base
            .flex()
            .flex_col()
            .bg(rgb(0xffffff))
            .children(data.iter().enumerate().map(|(i, r)| {
                row()
                    .w_full()
                    .h(px(rh))
                    .flex_shrink_0()
                    .bg(rgb(if i == 0 {
                        n.color
                    } else if i % 2 == 1 || n.variant != 0 {
                        0xffffff
                    } else {
                        0xf0f1f4
                    }))
                    .text_color(rgb(if i == 0 && !dark { 0xffffff } else { 0x222328 }))
                    .text_size(px(font))
                    .when(i > 0 && n.variant == 1, |r| {
                        r.border_b_1().border_color(rgb(0xdddddf))
                    })
                    .when(i == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .children(r.iter().map(|v| {
                        div()
                            .w(px(cw))
                            .when(n.variant == 1, |c| {
                                c.border_r_1().border_color(rgb(0xdddddf))
                            })
                            .px(px(font * 0.65))
                            .h(px(rh))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .font_family("Helvetica Neue")
                            .children(v.iter().map(|line| {
                                div()
                                    .h(px(font * 1.2))
                                    .line_height(px(font * 1.2))
                                    .whitespace_nowrap()
                                    .flex_shrink_0()
                                    .child(line.clone())
                            }))
                    }))
            }));
    }
    let mut d = base.bg(rgb(0xffffff));
    let series_count = cols.saturating_sub(1).clamp(1, 4);
    let palette = blocks::series_palette(n.color, preset);
    let title = if series_count == 1 {
        data[0].get(1).cloned().unwrap_or_default()
    } else {
        String::new()
    };
    let font = (n.font * z).min(h / 10.).min(b / 12.);
    if series_count == 1 {
        d = d.child(
            at(font, font * 0.6)
                .w(px(b - font * 2.))
                .truncate()
                .text_color(rgb(0x252631))
                .text_size(px(font))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        );
    } else {
        let mut legend = row()
            .gap(px(font * 0.9))
            .flex_wrap()
            .items_center()
            .max_w(px(b - font * 2.));
        for s in 0..series_count {
            let name = data[0]
                .get(1 + s)
                .filter(|v| !v.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Series {}", s + 1));
            legend = legend.child(
                row()
                    .gap(px(font * 0.35))
                    .items_center()
                    .child(
                        div()
                            .size(px((font * 0.45).max(5.)))
                            .rounded_full()
                            .bg(rgb(palette[s])),
                    )
                    .child(
                        div()
                            .text_size(px(font * 0.72))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0x3a3d4a))
                            .child(name),
                    ),
            );
        }
        d = d.child(at(font, font * 0.7).child(legend));
    }
    let mut hi = 0f32;
    let mut lo = 0f32;
    let series_vals: Vec<Vec<f32>> = data
        .iter()
        .skip(1)
        .map(|r| {
            (0..series_count)
                .map(|s| {
                    let val = blocks::numeric(r.get(1 + s).map_or("0", String::as_str));
                    hi = hi.max(val);
                    lo = lo.min(val);
                    val
                })
                .collect()
        })
        .collect();
    let ratio = |v: f32| (v - lo) / if hi > lo { hi - lo } else { 1. };
    let count = series_vals.len().max(1) as f32;
    let multi = series_count > 1;
    let axis = if multi { font * 3.6 } else { 0. };
    let width = b - font * 2. - axis;
    let top = font * if series_count > 1 { 2.9 } else { 3.1 };
    let height = h
        - top
        - font
            * (1.7
                + if multi {
                    series_count as f32 * 0.91
                } else {
                    0.
                });
    let geometry = (series_count == 1)
        .then_some(n.chart_frame.as_ref())
        .flatten();
    let line = geometry.map_or(n.variant as f32, |g| g.line);
    let zero = geometry.map_or(ratio(0.), |g| g.zero);
    let y = |v: f32| top + (1. - v) * height;
    let step = width / count;
    let mut polylines: Vec<(u32, Vec<[f32; 2]>)> =
        (0..series_count).map(|s| (palette[s], vec![])).collect();
    if n.variant != 2 {
        let ticks = if multi { 2 } else { 3 };
        for j in 0..=ticks {
            let yy = top + j as f32 * height / ticks as f32;
            if multi {
                let label = blocks::tick(lo, hi, j, &n.unit);
                let size = blocks::fit_label(&label, font * 0.65, axis - font * 0.4);
                d = d.child(
                    at(font, yy - size * 0.6)
                        .w(px(axis - font * 0.4))
                        .text_right()
                        .text_size(px(size))
                        .text_color(rgb(0x686b78))
                        .child(label),
                );
            }
            d = d.child(at(font + axis, yy).w(px(width)).h(px(z)).bg(rgb(0xe5e7ee)))
        }
    }
    for (i, row_vals) in series_vals.iter().enumerate() {
        let delay = 0.16 * i as f32 / count;
        let progress = motion::panel(((time - delay) / 0.84).clamp(0., 1.));
        let label = data[i + 1][0].clone();
        let x = font + axis + (i as f32 + 0.5) * step;
        if n.variant == 2 {
            let row_h = (h - font * 3.) / count;
            let bar_area = row_h * 0.72;
            let sub_h = (bar_area / series_count as f32).max(2.);
            let f = (font * 0.8).min(row_h * 0.56);
            let yy = font * 2.35 + row_h * i as f32;
            let bar = b * 0.58;
            d = d.child(
                at(font, yy)
                    .w(px(b * 0.2))
                    .text_size(px(f))
                    .text_color(rgb(0x454954))
                    .truncate()
                    .child(label),
            );
            for s in 0..series_count {
                let v = zero + (ratio(row_vals[s]) - zero) * progress;
                let caption = data[i + 1]
                    .get(1 + s)
                    .filter(|raw| blocks::valid_number(raw))
                    .map(|raw| blocks::format_metric(raw, &n.unit))
                    .unwrap_or_default();
                let sy = yy + s as f32 * sub_h;
                d = d.child(
                    at(b * 0.26 + v.min(zero) * bar, sy)
                        .w(px(bar * (v - zero).abs()))
                        .h(px((sub_h - if series_count > 1 { 2. } else { 0. }).max(2.)))
                        .rounded(px(f * 0.18))
                        .bg(rgb(palette[s])),
                );
                {
                    let size = blocks::fit_label(&caption, f.min(sub_h * 0.78), b * 0.135);
                    d = d.child(
                        at(b * 0.855, sy)
                            .w(px(b * 0.135))
                            .text_size(px(size))
                            .text_color(rgb(INK))
                            .opacity(progress)
                            .truncate()
                            .child(caption),
                    );
                }
            }
            continue;
        }
        let f = (font * 0.76).min(step * 0.26);
        let group_w = step * 0.72;
        let sub_w = group_w / series_count as f32;
        for s in 0..series_count {
            let target = geometry.map_or(ratio(row_vals[s]), |g| g.positions[i]);
            let v = zero + (target - zero) * progress;
            let sx = if series_count == 1 {
                x
            } else {
                x - group_w * 0.5 + (s as f32 + 0.5) * sub_w
            };
            if line < 1. {
                let bw = if series_count == 1 {
                    step * 0.62 * (1. - line)
                } else {
                    (sub_w - 2. * z).max(2.) * (1. - line)
                };
                let base_y = y(zero) + (y(v) - y(zero)) * line;
                d = d.child(
                    at(sx - bw / 2., y(v).min(base_y))
                        .w(px(bw))
                        .h(px((y(v) - base_y).abs()))
                        .rounded(px(f * 0.18))
                        .bg(rgb(palette[s])),
                )
            }
            if line > 0. {
                polylines[s].1.push([x, y(v)]);
                let radius = f * 0.22 * line;
                d = d.child(
                    at(x - radius, y(v) - radius)
                        .size(px(radius * 2.))
                        .rounded_full()
                        .bg(rgb(palette[s])),
                )
            }
            {
                let caption = data[i + 1]
                    .get(1 + s)
                    .filter(|raw| blocks::valid_number(raw))
                    .map(|raw| blocks::format_metric(raw, &n.unit))
                    .unwrap_or_default();
                d = d.child(
                    at(
                        x - step / 2.,
                        if multi {
                            top + height + font * (1.25 + s as f32 * 0.91)
                        } else {
                            y(v) - f * 1.7
                        },
                    )
                    .w(px(step))
                    .text_center()
                    .text_color(rgb(if multi {
                        blocks::label_ink(palette[s])
                    } else {
                        INK
                    }))
                    .text_size(px(blocks::fit_label(
                        &caption,
                        if multi { f.min(font * 0.68) } else { f },
                        step * 0.94,
                    )))
                    .opacity(progress)
                    .truncate()
                    .child(caption),
                );
            }
        }
        d = d.child(
            at(x - step / 2., top + height + font * 0.25)
                .w(px(step))
                .text_center()
                .text_color(rgb(0x686b78))
                .text_size(px(blocks::fit_label(&label, f, step * 0.94)))
                .truncate()
                .child(label),
        );
    }
    for (c, points) in polylines {
        if points.len() > 1 {
            d = d.child(
                at(0., 0.).size_full().child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, w, _| {
                            let mut p = PathBuilder::stroke(px(font * 0.14 * line));
                            for (i, v) in points.iter().enumerate() {
                                let pt = bounds.origin + point(px(v[0]), px(v[1]));
                                if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                            }
                            if let Ok(path) = p.build() {
                                w.paint_path(path, rgb(c))
                            }
                        },
                    )
                    .size_full(),
                ),
            )
        }
    }
    d
}
impl Editor {
    fn block_modal(&self, cx: &Cx, w: f32, h: f32) -> Div {
        let d = self.ui.draft.as_ref().unwrap();
        if !d.code {
            return self.data_modal(cx, w, h, d);
        }
        let n = &d.node;
        let width = (w - 96.).min(760.);
        let mut card = col()
            .w(px(width))
            .h(px((h - 96.).min(520.)))
            .rounded(px(16.))
            .p(px(20.))
            .gap(px(16.))
            .bg(rgb(0x222225))
            .border_1()
            .border_color(ink(0.13))
            .shadow_lg()
            .occlude()
            .child(
                row()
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
                            .child(if d.creating {
                                "Create code block"
                            } else {
                                "Edit code"
                            }),
                    )
                    .child(space())
                    .children([false, true].into_iter().map(|redo| {
                        let enabled = if redo {
                            !d.code_redo.is_empty()
                        } else {
                            !d.code_undo.is_empty()
                        };
                        plate(false)
                            .id(("code-history", usize::from(redo)))
                            .opacity(if enabled { 1. } else { 0.32 })
                            .child(icon(if redo { "redo" } else { "undo" }))
                            .on_click(cx.listener(move |a, _, _, cx| {
                                if let Some(d) = a.ui.draft.as_mut() {
                                    d.code_history(redo);
                                }
                                cx.notify();
                            }))
                    }))
                    .child(
                        segment().children(blocks::LANGS.into_iter().enumerate().map(
                            |(i, name)| {
                                plate(n.variant == i as u8)
                                    .id(("code-language", i))
                                    .child(name)
                                    .on_click(cx.listener(move |a, _, _, cx| {
                                        if let Some(d) = a.ui.draft.as_mut() {
                                            d.node.variant = i as u8
                                        }
                                        cx.notify()
                                    }))
                            },
                        )),
                    ),
            );
        let mut scroll = col()
            .flex_1()
            .min_h_0()
            .id("edit-data")
            .overflow_scroll()
            .rounded(px(9.))
            .bg(rgb(0x141416))
            .p(px(10.));
        {
            let mut start = 0;
            scroll = scroll.when(d.all, |s| s.bg(rgb(0x243b59))).children(
                d.source.split('\n').enumerate().map(|(i, line)| {
                    // Map the shaped line's UTF-8 byte offsets back to the source.
                    let mut text = String::new();
                    let mut offsets = vec![start];
                    for (byte, ch) in line.char_indices() {
                        if !d.all && d.cursor == start + byte {
                            text.push('│');
                        }
                        if ch == '\t' {
                            text.push_str("    ");
                        } else {
                            text.push(ch);
                        }
                        offsets.resize(text.len(), start + byte);
                        offsets.push(start + byte + ch.len_utf8());
                    }
                    let end = start + line.len();
                    if !d.all && d.cursor == end {
                        text.push('│');
                    }
                    start = end + 1;
                    let styled = styled_code(text, n.variant);
                    let layout = styled.layout().clone();
                    code_line(i, styled, 14., n.highlight == i + 1)
                        .cursor_text()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |a, ev: &MouseDownEvent, _, cx| {
                                let Some(d) = &mut a.ui.draft else { return };
                                let byte =
                                    layout.index_for_position(ev.position).unwrap_or_else(|i| i);
                                d.cursor = offsets.get(byte).copied().unwrap_or(end);
                                d.all = false;
                                cx.notify()
                            }),
                        )
                }),
            );
        }
        let footer = row()
            .gap(px(8.))
            .child(sub(if d.error.is_empty() {
                "⌘Z undo   ·   ⌘V paste   ·   ⌘Enter apply".to_string()
            } else {
                d.error.clone()
            }))
            .child(space())
            .child(
                plate(false)
                    .id("discard")
                    .child("Cancel")
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.ui.draft = None;
                        cx.notify()
                    })),
            )
            .child(
                row()
                    .id("apply")
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_color(white())
                    .hover(|s| s.bg(rgb(0x438fff)))
                    .bg(rgb(SELECTED))
                    .child(if d.creating {
                        "Place code"
                    } else {
                        "Apply changes"
                    })
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.apply_draft();
                        cx.notify()
                    })),
            );
        card = card.child(scroll).child(footer);
        at(0., 0.)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .bg(rgba(0x00000088))
            .child(entrance(card, "edit-sheet".into(), self.ui.prefs.reduce))
    }
}
