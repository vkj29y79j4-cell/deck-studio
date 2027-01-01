use super::*;
pub struct Palette {
    pub text: String,
    pub index: usize,
    pub shapes: bool,
    pub blocks: bool,
    pub selection: bool,
    pub export: bool,
    pub warning: Option<String>,
}
impl Palette {
    pub fn new(shapes: bool) -> Self {
        Self {
            text: String::new(),
            index: 0,
            shapes,
            blocks: false,
            selection: false,
            export: false,
            warning: None,
        }
    }
}
#[derive(Clone, Copy)]
struct Action(&'static str, &'static str, &'static str, Cmd, &'static str);
use Cmd::*;
const EXPORTS: &[Action] = &[
    Action(
        "export",
        "PDF",
        "⇧⌘E",
        ExportPdf,
        "pdf export экспорт печать поделиться",
    ),
    Action(
        "image",
        "PowerPoint · Visual",
        "PPTX",
        PowerPoint(false),
        "pptx export точный вид экспорт презентация",
    ),
    Action(
        "layers",
        "PowerPoint · Editable",
        "PPTX",
        PowerPoint(true),
        "pptx export редактируемый экспорт презентация",
    ),
];
const BLOCKS: &[Action] = &[
    Action(
        "image",
        "Photo or GIF…",
        "",
        LocalPhoto,
        "local file image фото картинка файл гиф",
    ),
    Action(
        "image",
        "Stock photos",
        "⇧P",
        Photos(false),
        "stock photos images pictures фото сток картинки изображения",
    ),
    Action(
        "shapes",
        "Insert icon",
        "⇧I",
        IconsPanel(false),
        "иконки значки lucide eva",
    ),
    Action(
        "code-xml",
        "Insert code",
        "",
        Block(Kind::Code),
        "код программирование",
    ),
    Action(
        "table-2",
        "Insert table",
        "",
        Block(Kind::Table),
        "таблица данные",
    ),
    Action(
        "chart-column",
        "Insert chart",
        "",
        Block(Kind::Chart),
        "диаграмма график",
    ),
];
const SHAPES: &[Action] = &[
    Action(
        "rect",
        "Rectangle",
        "R",
        Insert(Kind::Rectangle),
        "shape прямоугольник",
    ),
    Action(
        "ellipse",
        "Ellipse",
        "O",
        Insert(Kind::Ellipse),
        "shape circle круг эллипс",
    ),
    Action("minus", "Line", "L", Insert(Kind::Line), "shape линия"),
    Action(
        "move-up-right",
        "Arrow",
        "⇧L",
        Insert(Kind::Arrow),
        "shape стрелка",
    ),
    Action(
        "triangle",
        "Triangle",
        "",
        Insert(Kind::Triangle),
        "shape треугольник",
    ),
    Action(
        "diamond",
        "Diamond",
        "",
        Insert(Kind::Diamond),
        "shape ромб",
    ),
    Action("star", "Star", "", Insert(Kind::Star), "shape звезда"),
    Action(
        "hexagon",
        "Hexagon",
        "",
        Insert(Kind::Hexagon),
        "shape шестиугольник",
    ),
];
pub const ALIGN_ICONS: [&str; 6] = [
    "align-horizontal-justify-start",
    "align-horizontal-justify-center",
    "align-horizontal-justify-end",
    "align-vertical-justify-start",
    "align-vertical-justify-center",
    "align-vertical-justify-end",
];
pub const ALIGN_NAMES: [&str; 6] = [
    "Align left",
    "Center horizontally",
    "Align right",
    "Align top",
    "Center vertically",
    "Align bottom",
];
fn filter(mut actions: Vec<Action>, query: &str) -> Vec<Action> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return actions;
    }
    actions.retain(|a| {
        let v = format!("{} {} {}", a.1, a.2, a.4).to_lowercase();
        q.split_whitespace().all(|w| v.contains(w))
    });
    actions.sort_by_key(|a| !a.1.to_lowercase().starts_with(&q));
    actions
}
impl Editor {
    fn preview_export(&mut self, w: &Window, cx: &mut Cx) {
        if self.ui.exporting {
            return;
        }
        let Some(p) = self.ui.palette.as_ref().filter(|p| p.export) else {
            return;
        };
        let Some(&Action(_, _, _, cmd, _)) = self.actions_for(p).get(p.index) else {
            return;
        };
        let ids = p.selection.then(|| self.active_slides());
        self.ui.layouts.resize(self.s.doc.slides.len(), None);
        for (s, key) in self.s.doc.slides.iter_mut().zip(&mut self.ui.layouts) {
            s.layout_if_changed(key, |n| view::measure(n, w));
        }
        let deck = self.s.doc.for_export(ids.as_deref());
        if deck.slides.is_empty() {
            return;
        }
        self.ui.exporting = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
                    let path = temp.path().join(if matches!(cmd, PowerPoint(_)) {
                        "Preview.pptx"
                    } else {
                        "Preview.pdf"
                    });
                    match cmd {
                        PowerPoint(editable) => {
                            crate::pptx::export(&deck, &path, editable)?;
                        }
                        _ => {
                            crate::export::export_pdf(&deck, &path)?;
                        }
                    }
                    let status = std::process::Command::new("/usr/bin/qlmanage")
                        .arg("-p")
                        .arg(path)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                        .map_err(|e| e.to_string())?;
                    if !status.success() {
                        return Err("Quick Look unavailable".to_string());
                    }
                    Ok(())
                })
                .await;
            let _ = this.update(cx, |a, cx| {
                a.ui.exporting = false;
                if let Err(message) = result {
                    a.status = message.clone();
                    if let Some(p) = a.ui.palette.as_mut().filter(|p| p.export) {
                        p.warning = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn actions_for(&self, p: &Palette) -> Vec<Action> {
        if p.export {
            return filter(EXPORTS.to_vec(), &p.text);
        }
        if p.blocks {
            return filter(BLOCKS.to_vec(), &p.text);
        }
        let mut a = vec![Action(
            "play",
            "Studio Demo",
            "",
            Sample,
            "showcase пример демо презентация",
        )];
        if !p.shapes {
            a.push(Action(
                "sparkles",
                "Agentic Core · MCP",
                "",
                AgentSettings,
                "agents codex connect local mcp агент подключить",
            ));
        }
        if !self.ui.home && !self.ui.settings {
            if !p.shapes {
                a.extend_from_slice(BLOCKS);
                a.extend([
                    Action(
                        "check",
                        "Check slides",
                        "",
                        Review,
                        "preflight проверить проверка ошибки экспорт",
                    ),
                    Action(
                        "search",
                        "Find in deck",
                        "⌘F",
                        Find(false),
                        "поиск слайд слой текст",
                    ),
                    Action(
                        "search",
                        "Find and replace",
                        "⌥⌘F",
                        Find(true),
                        "заменить поиск текст",
                    ),
                    Action(
                        "columns",
                        "Toggle layout grid",
                        "⇧⌘G",
                        Columns,
                        "колонки сетка привязка columns",
                    ),
                ]);
                if self.s.sel.len() == 1 {
                    a.push(Action(
                        "palette",
                        "Copy style",
                        "⌥⌘C",
                        CopyStyle,
                        "скопировать стиль оформление",
                    ));
                }
                if !self.s.sel.is_empty() && self.ui.appearance.is_some() {
                    a.push(Action(
                        "palette",
                        "Paste style",
                        "⌥⌘V",
                        PasteStyle,
                        "вставить стиль оформление",
                    ));
                }
                if self.can_combine() {
                    for (op, label, terms) in view::SHAPE_OPS {
                        a.push(Action("shapes", label, "", Combine(op), terms))
                    }
                }
                a.extend([
                    Action("add", "New slide", "⌘N", New, "слайд добавить"),
                    Action(
                        "copy",
                        "Duplicate with Smart Transition",
                        "",
                        SmartCopy,
                        "morph анимация копия умный переход",
                    ),
                    Action("copy", "Duplicate slide", "", DupSlide, "копия слайд"),
                    Action(
                        "frame",
                        "Slide padding",
                        "",
                        ShowPadding,
                        "поля отступы margins",
                    ),
                    Action("play", "Present from here", "", Play, "показ"),
                    Action(
                        "play",
                        "Present from start",
                        "",
                        PlayFromStart,
                        "показ сначала старт",
                    ),
                    Action(
                        "grid",
                        "Slide overview",
                        "G",
                        ToggleSlideGrid,
                        "обзор сетка слайды grid",
                    ),
                    Action(
                        if self.s.slide().hidden {
                            "eye"
                        } else {
                            "eye-off"
                        },
                        if self.s.slide().hidden {
                            "Show slide in presentation"
                        } else {
                            "Hide slide in presentation"
                        },
                        "",
                        ToggleSlideHidden(Some(self.s.i)),
                        "скрыть показать слайд hide",
                    ),
                    Action(
                        "magnet",
                        "Toggle snapping",
                        "⇧S",
                        Pref(4),
                        "snap magnet привязка снаппинг",
                    ),
                    Action("frame", "Draw frame", "F", Insert(Kind::Frame), "фрейм"),
                    Action("text", "Insert text", "T", Insert(Kind::Text), "текст"),
                    Action("shapes", "More shapes", "S", Commands(true), "фигуры"),
                    Action("pointer", "Select", "V", SelectTool, "выбор"),
                    Action("hand", "Pan", "H", Hand, "рука"),
                    Action(
                        "fit",
                        "Zoom to selection",
                        "⇧2",
                        FocusSelection,
                        "выделение масштаб",
                    ),
                    Action("fit", "Fit slide", "⌘0", Fit, "масштаб"),
                    Action("fit", "Actual size", "⌘1", Scale(100), "100 zoom масштаб"),
                    Action("add", "Zoom in", "⌘+", Zoom(1.25), "увеличить масштаб"),
                    Action("minus", "Zoom out", "⌘−", Zoom(0.8), "уменьшить масштаб"),
                    Action("sidebar", "Toggle panels", "Tab", Hide, "панели"),
                    Action("layers", "Show layers", "", Layers(true), "слои"),
                    Action("slide", "Show slides", "", Layers(false), "слайды"),
                    Action("grid", "Toggle padding guides", "", Guides, "направляющие"),
                    Action("save", "Save deck", "⌘S", Save(false), "сохранить"),
                    Action("save", "Save as…", "⇧⌘S", Save(true), "копия сохранить"),
                    Action(
                        "export",
                        "Export…",
                        "",
                        ExportMenu,
                        "pdf pptx powerpoint экспорт",
                    ),
                    EXPORTS[0],
                    EXPORTS[1],
                    EXPORTS[2],
                    Action("home", "Go home", "", Home, "домой"),
                ]);
                if self.previous_visible().is_some() {
                    for (i, name) in [
                        "Transition: Rise",
                        "Transition: Zoom",
                        "Transition: Wipe",
                        "Transition: Build",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        a.push(Action(
                            "play",
                            name,
                            "",
                            Transition(4 + i as u8),
                            "анимация переход",
                        ))
                    }
                    a.push(Action(
                        "slide",
                        "Set Smart Transition",
                        "",
                        Transition(3),
                        "умный переход morph",
                    ));
                }
                if self.previous_visible().is_some() && self.s.slide().transition != 0 {
                    a.push(Action(
                        "play",
                        "Preview transition",
                        "",
                        Preview,
                        "переход просмотр",
                    ))
                }
                if !self.s.slide().nodes.is_empty() {
                    a.push(Action(
                        "trash",
                        "Clear slide",
                        "",
                        ClearSlide,
                        "очистить слайд удалить слои",
                    ))
                }
                if !self.s.sel.is_empty() {
                    a.push(Action(
                        "pencil",
                        "Rename layer",
                        "F2",
                        Rename(*self.s.sel.last().unwrap()),
                        "переименовать слой",
                    ));
                    if self.s.selected().is_some_and(|n| n.kind == Kind::Text) {
                        for role in StyleRole::ALL {
                            a.push(Action(
                                "text",
                                match role {
                                    StyleRole::Heading => "Style: Heading",
                                    StyleRole::Body => "Style: Body",
                                    StyleRole::Accent => "Style: Accent",
                                },
                                "",
                                AssignRole(Some(role)),
                                "стиль роль заголовок текст акцент",
                            ));
                        }
                        if self.s.selected().is_some_and(|n| n.role.is_some()) {
                            a.push(Action(
                                "text",
                                "Update style across deck",
                                "",
                                PushStyleToRole,
                                "обновить стиль везде",
                            ));
                            a.push(Action(
                                "reset-image",
                                "Reset style overrides",
                                "",
                                ResetRoleOverrides,
                                "сбросить переопределение стиля",
                            ));
                        }
                    }
                    if self.s.selected().is_some_and(|n| n.kind.block()) {
                        a.push(Action(
                            "pencil",
                            "Edit content",
                            "Enter",
                            EditBlock,
                            "данные код",
                        ))
                    }
                    a.extend([
                        Action("copy", "Copy", "⌘C", CopyLayers, "копировать"),
                        Action("copy", "Cut", "⌘X", CutLayers, "вырезать"),
                        Action("auto", "Auto layout", "⇧A", Group, "автолейаут"),
                        Action("copy", "Duplicate layer", "⌘D", Copy, "копия"),
                        Action("trash", "Delete layer", "⌫", Delete, "удалить"),
                    ]);
                    if self.s.ungroupable_frame().is_some() {
                        a.push(Action(
                            "unlink",
                            "Ungroup frame",
                            "⌥⌘G",
                            Ungroup,
                            "разгруппировать",
                        ));
                    }
                    if self.ui.clipboard.is_some() {
                        a.push(Action("copy", "Paste", "⌘V", PasteLayers(None), "вставить"));
                    }
                    if self.s.sel.len() >= 3 {
                        a.push(Action(
                            "move",
                            "Distribute horizontally",
                            "",
                            Distribute(0),
                            "распределить горизонтально",
                        ));
                        a.push(Action(
                            "move-vertical",
                            "Distribute vertically",
                            "",
                            Distribute(1),
                            "распределить вертикально",
                        ));
                    }
                    if self.s.selected().unwrap().parent.is_some() {
                        a.push(Action("up", "Select parent", "⇧Enter", Parent, "родитель"))
                    }
                    if self.s.selected().is_some_and(|n| {
                        n.parent
                            .is_none_or(|p| self.s.slide().get(p).flow == Flow::Free)
                    }) {
                        for i in 0..6 {
                            a.push(Action(
                                ALIGN_ICONS[i],
                                ALIGN_NAMES[i],
                                "",
                                Align(i),
                                "align выровнять",
                            ))
                        }
                    }
                }
                if !self.undo.is_empty() {
                    a.push(Action("undo", "Undo", "⌘Z", Undo, "отмена"))
                }
                if !self.redo.is_empty() {
                    a.push(Action("redo", "Redo", "⇧⌘Z", Redo, "повтор"))
                }
                if self.s.sel.is_empty() && self.ui.clipboard.is_some() {
                    a.push(Action("copy", "Paste", "⌘V", PasteLayers(None), "вставить"));
                }
            }
            a.extend_from_slice(SHAPES);
        } else {
            a.push(Action(
                "slide",
                "Return to editor",
                "Esc",
                Resume,
                "редактор",
            ))
        }
        if !p.shapes {
            a.extend([
                Action(
                    "settings",
                    if self.ui.settings {
                        "Close settings"
                    } else {
                        "Open settings"
                    },
                    "⌘,",
                    Settings,
                    "настройки",
                ),
                Action("open", "Open deck…", "⌘O", Open, "открыть"),
                Action("add", "New deck", "", Blank, "создать презентацию"),
            ])
        }
        filter(a, &p.text)
    }
    pub fn palette_key(&mut self, k: &Keystroke, w: &mut Window, cx: &mut Cx) {
        let mut p = self.ui.palette.take().unwrap();
        let a = self.actions_for(&p);
        let len = a.len().max(1);
        cx.notify();
        match k.key.as_str() {
            "escape" => return,
            "k" if k.modifiers.platform => return,
            "enter" => {
                if let Some(action) = a.get(p.index) {
                    if p.export {
                        self.ui.palette = Some(p);
                    }
                    self.run(action.3, w, cx);
                    return;
                }
            }
            "space" if p.export => {
                self.ui.palette = Some(p);
                self.preview_export(w, cx);
                return;
            }
            "tab" if p.export => {
                p.selection = !p.selection;
                p.warning = None;
            }
            "down" => p.index = (p.index + 1) % len,
            "up" => p.index = (p.index + len - 1) % len,
            "backspace" => {
                p.text.pop();
                p.index = 0
            }
            "v" if k.modifiers.platform => {
                if let Some(t) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    p.text = t.chars().filter(|v| !v.is_control()).take(60).collect();
                    p.index = 0
                }
            }
            key if !k.modifiers.platform && !k.modifiers.control => {
                let t = k
                    .key_char
                    .as_deref()
                    .unwrap_or(if key == "space" { " " } else { key });
                if t.chars().count() == 1
                    && !t.contains(char::is_control)
                    && p.text.chars().count() < 60
                {
                    p.text.push_str(t);
                    p.index = 0
                }
            }
            _ => {}
        }
        self.ui.palette = Some(p)
    }
    pub fn overlay(&self, cx: &Cx, h: f32) -> Div {
        let p = self.ui.palette.as_ref().unwrap();
        let items = self.actions_for(p);
        let len = items.len();
        let rows = if h < 620. { 8 } else { 9 };
        let start = p.index.saturating_sub(rows - 1);
        let visible = self.s.doc.slides.iter().filter(|s| !s.hidden).count();
        let hidden = self.s.doc.slides.len() - visible;
        let mut results = col().p(px(8.)).gap(px(2.));
        if p.export {
            let selected = self
                .active_slides()
                .iter()
                .filter(|&&i| !self.s.doc.slides[i].hidden)
                .count();
            results = results.child(
                segment().mb(px(5.)).children(
                    [
                        (false, format!("All visible · {visible}")),
                        (true, format!("Selection · {selected}")),
                    ]
                    .into_iter()
                    .map(|(selection, label)| {
                        plate(p.selection == selection)
                            .id(("export-scope", selection as usize))
                            .flex_1()
                            .child(label)
                            .on_click(cx.listener(move |a, _, _, cx| {
                                if let Some(p) = a.ui.palette.as_mut() {
                                    p.selection = selection;
                                    p.warning = None;
                                    cx.notify()
                                }
                            }))
                    }),
                ),
            );
        }
        if let Some(message) = &p.warning {
            results = results.child(
                sub(message.clone())
                    .text_color(rgb(0xff9789))
                    .px(px(9.))
                    .py(px(5.))
                    .truncate(),
            );
        }
        if items.is_empty() {
            results = results.child(
                row()
                    .h(px(64.))
                    .justify_center()
                    .text_color(rgb(MUTED))
                    .child("No matching commands"),
            )
        }
        for (i, &Action(id, name, shortcut, cmd, _)) in
            items.iter().enumerate().skip(start).take(rows)
        {
            let active = i == p.index;
            results = results.child(
                row()
                    .id(("command", i))
                    .px(px(12.))
                    .h(px(if p.export { 58. } else { 36. }))
                    .gap(px(12.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(active, |d| d.bg(ink(0.10)))
                    .on_mouse_move(cx.listener(move |a, _: &MouseMoveEvent, _, cx| {
                        if let Some(p) = a.ui.palette.as_mut()
                            && p.index != i
                        {
                            p.index = i;
                            cx.notify();
                        }
                    }))
                    .child(icon(id).size(px(16.)).text_color(if active {
                        rgb(ACCENT).into()
                    } else {
                        ink(0.64)
                    }))
                    .child(col().flex_1().gap(px(3.)).child(name).when(p.export, |d| {
                        d.child(sub(match cmd {
                            PowerPoint(false) => "One image per slide · 2560 × 1440",
                            PowerPoint(true) => "Edit text, tables & shapes · Charts as images",
                            _ => "Vector pages for sharing and print",
                        }))
                    }))
                    .when(!shortcut.is_empty(), |d| d.child(keycap(shortcut)))
                    .on_click(cx.listener(move |a, _, w, cx| a.run(cmd, w, cx))),
            )
        }
        let card = col()
            .occlude()
            .w(px(504.))
            .rounded(px(14.))
            .bg(rgb(0x222225))
            .border_1()
            .border_color(ink(0.15))
            .shadow_lg()
            .on_scroll_wheel(cx.listener(move |a, e: &ScrollWheelEvent, _, cx| {
                if let Some(p) = &mut a.ui.palette {
                    let dy = f32::from(e.delta.pixel_delta(px(14.)).y);
                    if dy.abs() > 0.5 {
                        p.index = (p.index as i32 - dy.signum() as i32)
                            .clamp(0, len.saturating_sub(1) as i32)
                            as usize;
                        cx.notify()
                    }
                }
            }))
            .child(
                row()
                    .px(px(GUTTER))
                    .h(px(50.))
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(ink(0.09))
                    .child(
                        icon(if p.export {
                            "export"
                        } else if p.blocks {
                            "square-plus"
                        } else if p.shapes {
                            "shapes"
                        } else {
                            "search"
                        })
                        .size(px(17.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_size(px(15.))
                            .text_color(ink(if p.text.is_empty() { 0.55 } else { 1. }))
                            .child(if p.text.is_empty() {
                                if p.export {
                                    if hidden == 0 {
                                        "Export".into()
                                    } else {
                                        format!("Export   ·   {hidden} hidden")
                                    }
                                } else if p.blocks {
                                    "Search photos, icons, code, tables, charts…".into()
                                } else if p.shapes {
                                    "Search shapes…".into()
                                } else {
                                    "Search commands…".into()
                                }
                            } else {
                                format!("{}│", p.text)
                            }),
                    )
                    .when(p.export, |d| {
                        d.child(
                            plate(false)
                                .id("preview-export")
                                .child(icon("eye"))
                                .child(if self.ui.exporting {
                                    "Working…"
                                } else {
                                    "Preview"
                                })
                                .on_click(cx.listener(|a, _, w, cx| a.preview_export(w, cx)))
                                .tooltip(|_, cx| {
                                    cx.new(|_| view::Hint("Quick Look · Space".into())).into()
                                }),
                        )
                        .child(
                            plate(false)
                                .id("check-export")
                                .child(icon("check"))
                                .child("Check slides")
                                .on_click(cx.listener(|a, _, w, cx| a.run(Review, w, cx))),
                        )
                    })
                    .child(keycap("Esc")),
            )
            .child(results)
            .child(
                row()
                    .px(px(GUTTER))
                    .h(px(36.))
                    .border_t_1()
                    .border_color(ink(0.08))
                    .gap(px(12.))
                    .when(!p.export, |d| {
                        d.child(sub("↑ ↓  Navigate")).child(sub("↵  Run"))
                    })
                    .when(p.export, |d| {
                        d.child(sub(
                            if p.selection
                                && !self
                                    .active_slides()
                                    .iter()
                                    .any(|&i| !self.s.doc.slides[i].hidden)
                            {
                                "No visible slides selected"
                            } else if visible == 0 {
                                "Unhide a slide to export"
                            } else {
                                "Static slides only · No transitions or GIF playback"
                            },
                        ))
                    })
                    .child(div().flex_1())
                    .child(sub(format!("{} / {}", (p.index + 1).min(len), len))),
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(((h - 430.) / 2.).clamp(46., 145.)))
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
                        cx.listener(|a, _, _, cx| {
                            a.ui.palette = None;
                            cx.notify()
                        }),
                    )
                    .map(|d| {
                        if self.ui.prefs.reduce {
                            d.into_any_element()
                        } else {
                            d.with_animation(
                                "command-shade",
                                Animation::new(std::time::Duration::from_millis(155)),
                                |d, t| d.opacity(motion::panel(t)),
                            )
                            .into_any_element()
                        }
                    }),
            )
            .child(crate::view::entrance(
                card,
                "command-box".into(),
                self.ui.prefs.reduce,
            ))
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn russian_search() {
        assert_eq!(
            super::filter(super::SHAPES.to_vec(), "стрелка")[0].1,
            "Arrow"
        );
        assert_eq!(super::filter(super::SHAPES.to_vec(), "shape star").len(), 1)
    }
}
