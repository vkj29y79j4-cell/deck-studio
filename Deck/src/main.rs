mod blocks;
mod boolean;
mod edges;
mod export;
mod framing;
mod import;
mod inspector_input;
mod layers;
mod library;
mod motion;
mod navigation;
mod palette;
mod photos;
mod pptx;
mod pro;
mod recovery;
mod showcase;
mod snap;
mod spacing;
mod storage;
mod studio;
mod typekit;
mod wrap;
use studio::*;
mod mcp;
mod model;
// A version bump requires a matching public release name.
const RELEASE: &str = include_str!(concat!("../releases/", env!("CARGO_PKG_VERSION"), ".txt"));
mod theme;
mod view;
use gpui::{prelude::*, *};
use model::*;
use std::path::PathBuf;
use theme::*;
type Cx<'a> = Context<'a, Editor>;
#[derive(Clone, Copy, Debug)]
enum Cmd {
    AgentSettings,
    AgentShare(bool),
    AgentStop,
    AgentCopy(bool),
    Framing(framing::Action),
    More,
    LocalPhoto,
    Combine(boolean::Op),
    Photos(bool),
    IconsPanel(bool),
    ChooseIcon(usize, bool),
    Block(Kind),
    EditBlock,
    Variant(u8),

    Rename(Id),
    TextMotion(u8),
    ReplayText,

    Commands(bool),
    ShowPadding,
    Align(usize),
    AlignParent(bool),
    SlideSides,
    Padding(f32),
    AllPadding,
    Preview,
    SmartCopy,
    Guides,
    Restore(usize),
    Recover(usize),
    Home,
    Resume,
    Settings,
    Category(usize),
    PaletteList,
    Search,
    ClearSearch,
    EditSlide(usize),
    FocusSlide,
    Blank,
    Sample,
    Recent(usize),
    Pref(usize),
    Hand,
    Parent,
    Visible(Id),
    Lock(Id),
    Fold(Id),
    Preset(usize),
    Picker,
    Gradient(bool),
    Picture,
    Stop(bool),
    Sides,
    Transition(u8),
    Insert(Kind),
    New,
    Next(i32),
    DupSlide,
    DelSlide,
    ClearSlide,
    CopyLayers,
    CutLayers,
    PasteLayers(Option<[f32; 2]>),
    Distribute(usize),
    ToggleSlideHidden(Option<usize>),
    ToggleSlideGrid,
    GridRow(bool),
    PlayFromStart,
    ConflictReplace,
    ConflictSaveCopy,
    ConflictCancel,
    RetryDraft,
    RetrySuspendedDraft(usize),
    SaveSuspendedAs(usize),
    RetryAllDrafts,
    FocusValidationError,
    DismissValidationError,
    RequestQuit,
    CancelQuit,
    ForceQuit,
    Pick(Id),
    ToggleLayer(Id),
    ChooseLayer,
    Delete,
    Copy,
    Group,
    Ungroup,
    Layout(Flow),
    Anchor(u8),
    FocusSelection,
    Mode(usize, Mode),
    Paint(u32),
    Step(usize, f32),
    Format(u8),
    Family(usize),
    AssignRole(Option<StyleRole>),
    PushStyleToRole,
    ResetRoleOverrides,
    RoleFonts(StyleRole),
    FontMenu,
    Justify(u8),
    Edit,
    Layers(bool),
    Hide,
    Undo,
    Redo,
    Save(bool),
    Review,
    Find(bool),
    Columns,
    SetColumns(u8),
    SetGutter(u8),
    CopyStyle,
    PasteStyle,
    ExportMenu,
    ExportPdf,
    PowerPoint(bool),
    Open,
    Play,
    Zoom(f32),
    Scale(u16),
    Fit,
    Clear,
    SelectTool,
    Order(bool),
}
#[derive(Clone)]
struct State {
    doc: Deck,
    i: usize,
    sel: Vec<Id>,
}
impl State {
    fn slide(&self) -> &Slide {
        &self.doc.slides[self.i]
    }
    fn slide_mut(&mut self) -> &mut Slide {
        &mut self.doc.slides[self.i]
    }
    fn selected(&self) -> Option<&Node> {
        self.sel.last().map(|id| self.slide().get(*id))
    }
    fn editable_frame(&self) -> Option<Id> {
        let [id] = self.sel.as_slice() else {
            return None;
        };
        (self.slide().get(*id).kind == Kind::Frame && !self.slide().blocked(*id, true))
            .then_some(*id)
    }
    fn ungroupable_frame(&self) -> Option<Id> {
        self.editable_frame()
            .filter(|&id| self.slide().nodes.iter().any(|n| n.parent == Some(id)))
    }
    fn node(&mut self) -> Option<&mut Node> {
        let id = *self.sel.last()?;
        self.slide_mut().nodes.iter_mut().find(|n| n.id == id)
    }
}
#[derive(Clone, Copy)]
enum Drag {
    Slide(bool),
    Spacing(spacing::Grip),
    Layer(Id),
    Move,
    Rotate,
    Size(i8, i8),
    Draw(Id),
    Scrub(usize, f32),
    Slider(usize),
    Spectrum(bool, f32, f32, f32),
    Marquee,
    Pan,
}
struct Editor {
    ui: Studio,
    focus: FocusHandle,
    s: State,
    undo: Vec<State>,
    redo: Vec<State>,
    drag: Option<(Drag, f32, f32, State)>,
    zoom: f32,
    pan: [f32; 2],
    layers: bool,
    hide: bool,
    play: bool,
    path: Option<PathBuf>,
    status: String,
    editing: bool,

    cursor: usize,
}
fn remap(nodes: &mut [Node]) {
    let map: std::collections::HashMap<_, _> = nodes.iter().map(|n| (n.id, Id::new_v4())).collect();
    for n in nodes {
        n.id = map[&n.id];
        if let Some(p) = n.parent.and_then(|id| map.get(&id)) {
            n.parent = Some(*p)
        }
    }
}
impl Editor {
    fn canvas_top(&self) -> f32 {
        if self.play {
            0.
        } else if self.ui.validation_error.is_some() || self.ui.recovery.failed {
            TITLE + NOTICE_HEIGHT
        } else {
            TITLE
        }
    }
    fn targets_slides(&self, w: &Window, p: Point<Pixels>) -> bool {
        self.ui.slide_grid
            || (!self.layers
                && !self.hide
                && (self.ui.slide_focus
                    || (px(0.) <= p.x
                        && p.x < px(LEFT)
                        && px(self.canvas_top()) <= p.y
                        && p.y < w.viewport_size().height)))
    }
    fn slide_delete_preview(&self, w: &Window, p: Point<Pixels>) -> bool {
        self.targets_slides(w, p)
            && !self.editing
            && self.drag.is_none()
            && !self.ui.drop_preview
            && self.ui.entry.is_none()
            && self.ui.crop.is_none()
            && self.ui.tree.rename.is_none()
            && !self.ui.typing.menu
            && self.ui.photos.is_none()
            && self.ui.library.is_none()
            && self.ui.draft.is_none()
            && self.ui.finder.is_none()
            && self.ui.palette.is_none()
            && self.ui.conflict.is_none()
            && self.ui.quit_guard.is_none()
            && self.active_slides().len() < self.s.doc.slides.len()
    }
    fn record(&mut self, before: State) {
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.ui.deleted_slides = None;
        self.undo.push(before);
        self.redo.clear();
        if self.ui.validation_error.is_some() && self.s.doc.validate_detailed().is_ok() {
            self.ui.validation_error = None;
        }
        self.ui.recovery.touch();
        self.status = "Edited".into()
    }
    fn cancel_drag(&mut self) -> bool {
        if let Some((kind, _, _, old)) = self.drag.take() {
            if !matches!(kind, Drag::Pan) {
                self.s = old;
            }
            self.ui.snap_lines = [None; 2];
            self.ui.edge_cursor = None;
            self.ui.drop_preview = false;
            self.ui.drop_notice = None;
            self.ui.slide_drop = None;
            self.ui.hot_grip = None;
            self.ui.marquee = None;
            self.ui.tree.target = None;
            self.ui.wrap_offset = 0.;
            self.ui.entry = None;
            return true;
        }
        false
    }
    fn save_to(&mut self, mut p: PathBuf, force_replace: bool) -> bool {
        if let Err(reason) = deck_destination(&mut p) {
            self.status = reason.into();
            return false;
        }
        self.ui.layouts.resize(self.s.doc.slides.len(), None);
        for (s, key) in self.s.doc.slides.iter_mut().zip(&mut self.ui.layouts) {
            s.layout_if_changed(key, |n| [n.rect[2].max(1.), n.rect[3].max(1.)]);
        }
        if let Err(err) = self.s.doc.validate_detailed() {
            if let Some(si) = err.slide {
                self.s.i = si.min(self.s.doc.slides.len().saturating_sub(1));
                self.ui.slide_sel = vec![self.s.i];
                self.ui.slide_grid = false;
                self.s.sel = err.node.into_iter().collect();
                self.ui.home = false;
                self.ui.settings = false;
            }
            self.status = err.message.clone();
            self.ui.validation_error = Some(err);
            return false;
        }
        self.ui.validation_error = None;
        if !force_replace && p.exists() && self.path.as_ref().is_some_and(|cur| same_path(cur, &p))
        {
            let disk = DiskStamp::read(&p);
            if disk != self.ui.disk_stamp {
                let lines = match Deck::load(&p) {
                    Ok(disk_doc) => diff_summary(&self.s.doc, &disk_doc),
                    Err(_) => {
                        vec!["File on disk was changed externally and could not be parsed.".into()]
                    }
                };
                self.ui.conflict = Some(SaveConflict {
                    path: p,
                    disk_modified: disk.and_then(|d| d.modified),
                    lines,
                });
                self.status = "File changed on disk".into();
                return false;
            }
        }
        self.flush_draft();
        match self.s.doc.save(&p) {
            Ok(()) => {
                self.ui.remember(p.clone());
                self.ui.recovery.saved(&p);
                self.ui.disk_stamp = DiskStamp::read(&p);
                self.ui.conflict = None;
                self.path = Some(p);
                self.status = "Saved".into();
                if let Some(issues) = &mut self.ui.quit_guard {
                    issues.retain(|item| item.suspended.is_some());
                    if issues.is_empty() {
                        self.ui.quit_guard = None;
                    }
                }
                true
            }
            Err(e) => {
                self.status = e;
                false
            }
        }
    }
    fn previous_visible(&self) -> Option<usize> {
        self.s.doc.slides[..self.s.i]
            .iter()
            .rposition(|s| !s.hidden)
    }
    fn navigate(&mut self, dir: i32, now: std::time::Instant) {
        let forward = dir > 0;
        if let Some(f) = &mut self.ui.anim
            && !f.finished(now)
            && self.play
        {
            if f.forward != forward {
                f.reverse(now);
                self.s.i = f.goal();
                self.ui.slide_sel = vec![self.s.i];
                self.ui.queued = false;
            } else {
                self.ui.queued = true;
            }
            return;
        }
        let step = if forward { 1isize } else { -1isize };
        let len = self.s.doc.slides.len() as isize;
        let mut idx = self.s.i as isize + step;
        let mut target = None;
        while idx >= 0 && idx < len {
            let candidate = idx as usize;
            if !self.play || !self.s.doc.slides[candidate].hidden {
                target = Some(candidate);
                break;
            }
            idx += step;
        }
        let next = target.unwrap_or(self.s.i);
        self.ui.queued = false;
        self.ui.words = None;
        self.ui.anim = None;
        self.ui.blackout = None;
        self.ui.jump_buf.clear();
        if self.play {
            self.ui.present_hud = Some(now);
        }
        if next == self.s.i {
            return;
        }
        let upper = next.max(self.s.i);
        let slide = &self.s.doc.slides[upper];
        if self.play && !self.ui.prefs.reduce {
            if slide.transition != 0 {
                self.ui.anim = Some(motion::Flight::new(
                    self.s.i.min(next),
                    upper,
                    forward,
                    slide.duration,
                    now,
                ))
            } else {
                self.ui.words = Some(now)
            }
        }
        self.s.i = next;
        self.ui.slide_sel = vec![next];
        self.s.sel.clear();
    }
    fn run(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) {
        use Cmd::*;
        self.ui.zoom_menu = false;
        self.ui.tree.hovered = None;
        self.ui.tree.picking = matches!(cmd, ChooseLayer);
        if self.ui.tree.picking {
            cx.notify();
            return;
        }
        if matches!(cmd, Fit | Zoom(_) | Scale(_) | FocusSelection) {
            self.viewport(cmd, w, cx);
            return;
        }
        if let Framing(action) = cmd {
            self.image_action(action, cx);
            return;
        }
        if matches!(cmd, Pref(4)) {
            self.ui.prefs.no_snap = !self.ui.prefs.no_snap;
            self.ui.snap_lines = [None; 2];
            self.ui.pref_error = self.ui.prefs.store().is_err();
            cx.notify();
            return;
        }
        self.end_crop(true);
        self.ui.hot_grip = None;
        self.ui.drop_preview = false;
        self.ui.snap_lines = [None; 2];
        self.ui.wrap_offset = 0.;
        if self.ui.pending.is_some() {
            if matches!(self.drag, Some((Drag::Draw(_), ..)))
                && let Some((_, _, _, old)) = self.drag.take()
            {
                self.s = old
            }
            self.ui.pending = None;
            self.ui.tool = None;
        }
        self.ui.slide_focus = matches!(
            cmd,
            New | DupSlide | SmartCopy | DelSlide | Next(_) | ToggleSlideGrid | FocusSlide
        );
        let keep_edit = self.editing
            && matches!(
                cmd,
                Format(_) | Family(_) | FontMenu | Justify(_) | Undo | Redo | Paint(_)
            );
        self.ui.typing.drag = false;
        if !matches!(cmd, FontMenu | RoleFonts(_)) {
            self.ui.typing.menu = false
        }
        self.ui.tree.rename = None;
        self.ui.tree.target = None;
        self.ui.words = None;
        let selected_only = self
            .ui
            .palette
            .as_ref()
            .is_some_and(|p| p.export && p.selection);
        self.ui.palette = None;
        self.ui.finder = None;
        self.ui.photos = None;
        self.ui.photo_tool = None;
        self.ui.library = None;
        self.ui.preview = None;
        self.editing = keep_edit;
        self.cancel_drag();
        self.ui.entry = None;
        self.ui.menu = None;
        self.ui.slide_menu = None;
        if !matches!(cmd, Paint(_) | Stop(_) | Gradient(_) | Picker | Picture) {
            self.ui.picker = false;
            self.ui.end = false;
        }
        if !matches!(
            cmd,
            Insert(_) | Hand | Settings | Category(_) | Search | ClearSearch | Pref(_) | Hide
        ) {
            self.ui.tool = None;
            self.ui.hand = false;
        }
        cx.notify();
        let old = self.s.clone();
        let ids = old.sel.clone();
        let count = old.doc.slides.len();
        match cmd {
            Framing(_) => unreachable!(),
            LocalPhoto => {
                self.pick_file(true, cx);
                return;
            }
            Combine(op) => match self.s.slide_mut().combine(&ids, op) {
                Ok(id) => self.s.sel = vec![id],
                Err(e) => self.status = e.into(),
            },
            Photos(fill) => self.ui.photos = Some(photos::Browser::new(fill)),
            IconsPanel(replace) => self.ui.library = Some(library::Browser::new(replace)),
            ChooseIcon(i, replace) => {
                if replace {
                    if let Some(n) = self.s.node().filter(|n| n.kind == Kind::Icon) {
                        library::assign(n, i)
                    }
                } else {
                    self.ui.chosen_icon = i;
                    self.ui.tool = Some(Kind::Icon);
                    self.s.sel.clear()
                }
            }
            More => {
                let mut p = palette::Palette::new(false);
                p.blocks = true;
                self.ui.palette = Some(p)
            }
            Block(kind) => self.create_data(kind),
            EditBlock => self.edit_block(),
            Variant(i) => {
                if let Some(n) = self.s.node() {
                    n.variant = i
                }
            }
            TextMotion(i) => {
                if let Some(n) = self.s.node() {
                    n.motion = i
                }
                self.ui.words = Some(std::time::Instant::now())
            }
            ReplayText => self.ui.words = Some(std::time::Instant::now()),
            Rename(id) => {
                if !self.s.slide().blocked(id, true) {
                    self.s.sel = vec![id];
                    self.hide = false;
                    self.layers = true;
                    self.ui.tree.revealed = None;
                    self.ui.tree.rename = Some((id, self.s.slide().get(id).name(), true));
                }
            }
            ShowPadding => {
                self.hide = false;
                self.s.sel.clear()
            }
            Commands(shapes) => {
                self.ui.palette = Some(palette::Palette::new(shapes));
                return;
            }
            Preview => {
                if self.previous_visible().is_some() {
                    self.ui.preview = Some(std::time::Instant::now())
                }
            }
            SlideSides => {
                let pad = self.s.slide().inset;
                if self.ui.slide_sides || pad.iter().any(|v| *v != pad[0]) {
                    self.s.slide_mut().set_padding(4, pad[0]);
                    self.ui.slide_sides = false
                } else {
                    self.ui.slide_sides = true
                }
            }
            Padding(v) => self.s.slide_mut().set_padding(4, v),
            Guides => self.ui.guides = !self.ui.guides,
            AllPadding => {
                for slide in &mut self.s.doc.slides {
                    slide.apply_inset(old.slide().inset)
                }
            }
            AlignParent(v) => self.ui.align_parent = v,
            Align(i) if ids.len() > 1 && !self.ui.align_parent => {
                self.s.slide_mut().align_selection(&ids, i)
            }
            Align(i) => self.s.slide_mut().align(&ids, i),
            Recover(i) => {
                self.recover(i);
                return;
            }
            Restore(i) => {
                self.restore_suspended(i);
                return;
            }
            ConflictCancel => {
                self.ui.conflict = None;
                self.status.clear();
                return;
            }
            ConflictReplace => {
                if let Some(c) = self.ui.conflict.take() {
                    self.save_to(c.path, true);
                }
                return;
            }
            ConflictSaveCopy => {
                self.ui.conflict = None;
                let dlg = cx.prompt_for_new_path(
                    &PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Documents"),
                    Some("Untitled Copy.deck"),
                );
                let source = self.ui.recovery.id;
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(p))) = dlg.await {
                        let _ = this.update(cx, |a, cx| {
                            if a.ui.recovery.id == source {
                                a.save_to(p, true);
                            } else {
                                a.status = "Document changed. Choose Save As again.".into();
                            }
                            cx.notify()
                        });
                    }
                })
                .detach();
                return;
            }
            RetryDraft => {
                self.flush_draft();
                if !self.ui.recovery.failed {
                    self.status = if self.ui.recovery.dirty {
                        "Edited".into()
                    } else {
                        String::new()
                    };
                    if let Some(issues) = &mut self.ui.quit_guard {
                        issues.retain(|item| item.suspended.is_some());
                        if issues.is_empty() {
                            self.ui.quit_guard = None;
                        }
                    }
                }
                return;
            }
            RetrySuspendedDraft(i) => {
                if let Some(doc) = self.ui.suspended.get_mut(i)
                    && self.ui.recovery.flush_suspended(doc)
                    && let Some(issues) = &mut self.ui.quit_guard
                {
                    issues.retain(|item| item.suspended != Some(i));
                    if issues.is_empty() {
                        self.ui.quit_guard = None;
                    }
                }
                return;
            }
            SaveSuspendedAs(i) => {
                let Some(default_name) = self
                    .ui
                    .suspended
                    .get(i)
                    .map(|d| format!("{}.deck", d.title(i)))
                else {
                    return;
                };
                let draft_id = self.ui.suspended[i].draft_id;
                let dlg = cx.prompt_for_new_path(
                    &PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Documents"),
                    Some(&default_name),
                );
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(mut p))) = dlg.await {
                        let _ = this.update(cx, |a, cx| {
                            if let Err(reason) = deck_destination(&mut p) {
                                a.status = reason.into();
                                cx.notify();
                                return;
                            }
                            if let Some(pos) =
                                a.ui.suspended.iter().position(|d| d.draft_id == draft_id)
                            {
                                let save_res = a.ui.suspended[pos].state.doc.save(&p);
                                match save_res {
                                    Ok(()) => {
                                        let doc = a.ui.suspended.remove(pos);
                                        a.ui.recovery.remove_draft(doc.draft_id, &p);
                                        a.ui.remember(p);
                                        a.status = "Saved".into();
                                        if a.ui.quit_guard.is_some() {
                                            let issues = a.flush_all_drafts();
                                            a.ui.quit_guard =
                                                (!issues.is_empty()).then_some(issues);
                                        }
                                    }
                                    Err(e) => {
                                        a.ui.suspended[pos].draft_error = Some(e.clone());
                                        a.ui.suspended[pos].draft_failed = true;
                                        a.status = e;
                                    }
                                }
                            }
                            cx.notify()
                        });
                    }
                })
                .detach();
                return;
            }
            RetryAllDrafts => {
                let issues = self.flush_all_drafts();
                self.ui.quit_guard = (!issues.is_empty()).then_some(issues);
                return;
            }
            FocusValidationError => {
                if let Some(err) = self.ui.validation_error.clone() {
                    if let Some(si) = err.slide {
                        self.s.i = si.min(self.s.doc.slides.len().saturating_sub(1));
                        self.ui.slide_sel = vec![self.s.i];
                        self.ui.slide_grid = false;
                        self.s.sel = err.node.into_iter().collect();
                        self.ui.home = false;
                        self.ui.settings = false;
                    }
                }
                return;
            }
            DismissValidationError => {
                self.ui.validation_error = None;
                return;
            }
            RequestQuit => {
                let issues = self.flush_all_drafts();
                if issues.is_empty() {
                    cx.quit();
                } else {
                    self.ui.quit_guard = Some(issues);
                }
                return;
            }
            CancelQuit => {
                self.ui.quit_guard = None;
                return;
            }
            ForceQuit => {
                cx.quit();
                return;
            }
            AgentSettings => {
                self.ui.settings = true;
                self.ui.search.clear();
                self.ui.category = 4;
                self.ui.searching = false;
                return;
            }
            AgentStop => {
                self.ui.agent = None;
                self.ui.agent_message.clear();
                return;
            }
            AgentShare(read_only) => {
                self.ui.agent_message.clear();
                if self.ui.agent.is_none() && !self.ui.home {
                    match mcp::start(w, cx, read_only) {
                        Ok(s) => self.ui.agent = Some(s),
                        Err(e) => self.ui.agent_message = e.to_string(),
                    }
                }
                return;
            }
            AgentCopy(codex) => {
                self.ui.agent_message = match mcp::config(codex) {
                    Ok(config) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(config));
                        if codex {
                            "Codex configuration copied".into()
                        } else {
                            "JSON configuration copied".into()
                        }
                    }
                    Err(e) => e.to_string(),
                };
                return;
            }
            Home => {
                self.ui.agent = None;
                self.ui.agent_message.clear();
                self.ui.home = true;
                self.ui.settings = false
            }
            Resume => {
                self.ui.home = false;
                self.ui.settings = false
            }
            Settings => {
                self.ui.settings = !self.ui.settings;
                self.ui.search.clear();
                self.ui.searching = false;
                self.ui.category = 0
            }
            Category(i) => {
                self.ui.category = i;
                self.ui.search.clear();
                self.ui.searching = false
            }
            PaletteList => self.ui.palettes_open = !self.ui.palettes_open,
            Search => self.ui.searching = true,
            ClearSearch => {
                self.ui.search.clear();
                self.ui.searching = true
            }
            FocusSlide => return,
            EditSlide(i) => {
                self.ui.slide_sel = vec![i];
                self.ui.home = false;
                if self.s.i != i {
                    self.s.sel.clear();
                    self.s.i = i;
                    self.ui.camera = None;
                    self.zoom = 1.;
                    self.pan = [0.; 2]
                }
            }
            Pref(i) => {
                let p = &mut self.ui.prefs;
                match i {
                    0 => p.solid = !p.solid,
                    1 => p.direct = !p.direct,
                    2 => p.sticky = !p.sticky,

                    5 => p.no_wrap = !p.no_wrap,
                    _ => p.reduce = !p.reduce,
                }
                self.ui.pref_error = p.store().is_err()
            }
            Blank | Sample => {
                let mut d = if matches!(cmd, Sample) {
                    showcase::build()
                } else {
                    demo()
                };
                if matches!(cmd, Blank) {
                    d.slides.truncate(1);
                    d.slides[0].nodes.clear()
                }
                self.switch(d, None, None);
                return;
            }
            Recent(i) => {
                if let Some(p) = self.ui.prefs.recent.get(i).cloned() {
                    self.load_file(p)
                }
                return;
            }
            Hand => {
                self.ui.tool = None;
                self.ui.hand = true
            }
            Parent => {
                if let Some(p) = old.selected().and_then(|n| n.parent) {
                    self.s.sel = vec![p]
                }
            }
            Visible(id) | Lock(id) => {
                let n = self
                    .s
                    .slide_mut()
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == id)
                    .unwrap();
                if matches!(cmd, Visible(_)) {
                    n.hidden = !n.hidden
                } else {
                    n.locked = !n.locked
                }
                let slide = &self.s.doc.slides[self.s.i];
                self.s.sel.retain(|&sel| !slide.blocked(sel, true));
            }
            Fold(id) => {
                if !self.ui.folded.remove(&id) {
                    self.ui.folded.insert(id);
                }
            }
            Preset(i) => self.s.doc.recolor(i),
            Picker => {
                self.ui.picker = !self.ui.picker;
                self.ui.end = false
            }
            Gradient(on) => {
                let (_, fill) = self.s.paint_mut();
                fill.credit = None;
                fill.image = None;
                fill.placement = Default::default();
                fill.end = on.then_some(0x5782ff);
                fill.angle = 120.;
                self.ui.end = false
            }
            Stop(end) => self.ui.end = end,
            Picture => {
                self.picture(cx);
                return;
            }
            Sides => {
                if let Some(n) = self.s.node() {
                    if let Some(p) = n.padding.take() {
                        n.pad = p[0]
                    } else {
                        n.padding = Some([n.pad; 4])
                    }
                }
            }
            Anchor(i) => {
                if let Some(n) = self.s.node() {
                    n.anchor = i
                }
            }
            FocusSelection | Zoom(_) | Fit | Scale(_) => unreachable!(),
            Transition(v) => {
                self.s.slide_mut().transition = v;
                if v != 0 && self.previous_visible().is_some() && !self.ui.prefs.reduce {
                    self.ui.preview = Some(std::time::Instant::now());
                }
            }
            Save(as_new) => {
                if !as_new && let Some(p) = self.path.clone() {
                    self.save_to(p, false);
                    return;
                }
                let dlg = cx.prompt_for_new_path(
                    &PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Documents"),
                    Some("Untitled.deck"),
                );
                let source = self.ui.recovery.id;
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(p))) = dlg.await {
                        let _ = this.update(cx, |a, cx| {
                            if a.ui.recovery.id == source {
                                a.save_to(p, true);
                            } else {
                                a.status = "Document changed. Choose Save As again.".into();
                            }
                            cx.notify()
                        });
                    }
                })
                .detach();
                return;
            }
            Review => {
                self.ui.layouts.resize(self.s.doc.slides.len(), None);
                for (s, key) in self.s.doc.slides.iter_mut().zip(&mut self.ui.layouts) {
                    s.layout_if_changed(key, |n| view::measure(n, w));
                }
                let selection = selected_only.then(|| self.active_slides());
                self.ui.finder = Some(pro::Finder::review(
                    &self.s.doc,
                    selection.as_deref(),
                    |n| view::measure(n, w),
                ));
                return;
            }
            Find(replace) => {
                self.open_finder(replace);
                return;
            }
            Columns => {
                self.ui.columns = !self.ui.columns;
                return;
            }
            SetColumns(count) => {
                self.s.doc.grid.count = count;
                self.ui.columns = true;
            }
            SetGutter(gap) => {
                self.s.doc.grid.gutter = gap;
                self.ui.columns = true;
            }
            CopyStyle => {
                if ids.len() == 1
                    && let Some(n) = old.selected()
                {
                    self.ui.appearance = Some(pro::Appearance::capture(n));
                    self.status = "Style copied".into();
                } else {
                    self.status = "Select one layer to copy its style".into();
                }
                return;
            }
            PasteStyle => {
                if let Some(style) = self.ui.appearance.as_ref() {
                    let changed = style.paste(self.s.slide_mut(), &ids);
                    if changed == 0 {
                        self.status = "Select compatible unlocked layers".into();
                    } else if self.s.doc != old.doc {
                        self.record(old);
                        self.status = format!("Style applied to {changed}");
                    }
                } else {
                    self.status = "Copy a style first".into();
                }
                return;
            }
            ExportMenu => {
                let mut p = palette::Palette::new(false);
                p.export = true;
                self.ui.palette = Some(p);
                cx.notify();
                return;
            }
            ExportPdf | PowerPoint(_) => {
                if self.ui.exporting {
                    self.status = "Export already in progress".into();
                    cx.notify();
                    return;
                }
                if self.s.doc.slides.iter().all(|s| s.hidden) {
                    self.status = "Unhide a slide to export".into();
                    cx.notify();
                    return;
                }
                let (ext, format, suffix) = match cmd {
                    PowerPoint(true) => ("pptx", "PowerPoint", " - Editable"),
                    PowerPoint(false) => ("pptx", "PowerPoint", " - Visual"),
                    _ => ("pdf", "PDF", ""),
                };
                self.ui.layouts.resize(self.s.doc.slides.len(), None);
                for (s, key) in self.s.doc.slides.iter_mut().zip(&mut self.ui.layouts) {
                    s.layout_if_changed(key, |n| view::measure(n, w));
                }
                if let Err(err) = self.s.doc.validate_detailed() {
                    if let Some(si) = err.slide {
                        self.s.i = si.min(self.s.doc.slides.len().saturating_sub(1));
                        self.ui.slide_sel = vec![self.s.i];
                        self.ui.slide_grid = false;
                        self.s.sel = err.node.into_iter().collect();
                        self.ui.home = false;
                        self.ui.settings = false;
                    }
                    self.status = err.message.clone();
                    self.ui.validation_error = Some(err);
                    return;
                }
                let ids = selected_only.then(|| self.active_slides());
                let deck = self.s.doc.for_export(ids.as_deref());
                if deck.slides.is_empty() {
                    self.status = "No visible slides selected".into();
                    cx.notify();
                    return;
                }
                let suffix = if selected_only {
                    format!(" - Selection{suffix}")
                } else {
                    suffix.to_string()
                };
                let title = self.doc_title().replace(['/', ':', '\\', '\n', '\r'], "-");
                let default_name = format!("{title}{suffix}.{ext}");
                let source_id = self.ui.recovery.id;
                let dlg = cx.prompt_for_new_path(
                    &PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Documents"),
                    Some(&default_name),
                );
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(mut p))) = dlg.await {
                        if p.extension().is_none() {
                            p.set_extension(ext);
                            if p.exists() {
                                let _ = this.update(cx, |a, cx| {
                                    a.status = format!(
                                        "File exists. Include .{ext} to confirm replacement"
                                    );
                                    cx.notify();
                                });
                                return;
                            }
                        }
                        if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
                            let _ = this.update(cx, |a, cx| {
                                a.status = format!("Choose a .{ext} filename");
                                cx.notify();
                            });
                            return;
                        }
                        let _ = this.update(cx, |a, cx| {
                            a.ui.exporting = true;
                            a.status = format!("Exporting {format}…");
                            cx.notify();
                        });
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                if let PowerPoint(editable) = cmd {
                                    pptx::export(&deck, &p, editable)
                                } else {
                                    export::export_pdf(&deck, &p)
                                }
                            })
                            .await;
                        let _ = this.update(cx, |a, cx| {
                            a.ui.exporting = false;
                            a.status = match result {
                                Ok(pages) => format!(
                                    "Exported {format} ({pages} {})",
                                    if pages == 1 { "page" } else { "pages" }
                                ),
                                Err(e) => {
                                    if a.ui.recovery.id == source_id
                                        && a.ui.palette.is_none()
                                        && a.ui.finder.is_none()
                                        && a.ui.draft.is_none()
                                        && !a.ui.home
                                        && !a.ui.settings
                                        && !a.editing
                                    {
                                        let mut p = palette::Palette::new(false);
                                        p.export = true;
                                        p.selection = selected_only;
                                        p.warning = Some(e.clone());
                                        p.index = match cmd {
                                            PowerPoint(false) => 1,
                                            PowerPoint(true) => 2,
                                            _ => 0,
                                        };
                                        a.ui.palette = Some(p);
                                    }
                                    e
                                }
                            };
                            cx.notify();
                        });
                    }
                })
                .detach();
                return;
            }
            Open => {
                let dlg = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Open deck".into()),
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(ps))) = dlg.await
                        && let Some(p) = ps.first()
                    {
                        let _ = this.update(cx, |a, cx| {
                            a.load_file(p.clone());
                            cx.notify()
                        });
                    }
                })
                .detach();
                return;
            }
            Undo | Redo => {
                let (from, to) = if matches!(cmd, Undo) {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                if let Some(s) = from.pop() {
                    let resume = self.editing
                        && s.sel.last() == old.sel.last()
                        && s.selected().is_some_and(|n| n.kind == Kind::Text);
                    self.ui.deleted_slides = None;
                    to.push(old);
                    self.s = s;
                    self.editing = resume;
                    if resume {
                        let text = &self.s.selected().unwrap().text;
                        self.cursor = self.cursor.min(text.len());
                        while !text.is_char_boundary(self.cursor) {
                            self.cursor -= 1
                        }
                        self.ui.typing.anchor = self.cursor;
                        self.ui.typing.mark = None;
                        self.ui.typing.next_flags = None;
                        self.ui.typing.last = None;
                    }
                    if self.ui.validation_error.is_some() && self.s.doc.validate_detailed().is_ok()
                    {
                        self.ui.validation_error = None;
                    }
                    self.ui.slide_sel = vec![self.s.i.min(self.s.doc.slides.len() - 1)];
                    self.ui.layouts.clear();
                    self.ui.recovery.touch();
                    self.status = "Edited".into()
                }
                return;
            }
            Play | PlayFromStart => {
                self.ui.anim = None;
                self.ui.queued = false;
                if matches!(cmd, Play) && self.play {
                    self.play = false;
                    self.ui.blackout = None;
                    self.ui.jump_buf.clear();
                    self.ui.present_hud = None;
                    if !self.ui.was_fullscreen && w.is_fullscreen() {
                        w.toggle_fullscreen();
                    }
                    return;
                }
                if self.s.doc.slides.iter().all(|s| s.hidden) {
                    self.status = "All slides hidden".into();
                    return;
                }
                if matches!(cmd, PlayFromStart) {
                    if let Some(first) = self.s.doc.slides.iter().position(|s| !s.hidden) {
                        self.s.i = first;
                    } else {
                        self.s.i = 0;
                    }
                } else if self.s.slide().hidden
                    && let Some(next_vis) = self
                        .s
                        .doc
                        .slides
                        .iter()
                        .enumerate()
                        .skip(self.s.i)
                        .find(|(_, s)| !s.hidden)
                        .or_else(|| {
                            self.s
                                .doc
                                .slides
                                .iter()
                                .enumerate()
                                .rev()
                                .find(|(_, s)| !s.hidden)
                        })
                        .map(|(i, _)| i)
                {
                    self.s.i = next_vis;
                }
                self.ui.slide_sel = vec![self.s.i];
                self.s.sel.clear();
                self.ui.slide_grid = false;
                self.ui.blackout = None;
                self.ui.jump_buf.clear();
                let now = std::time::Instant::now();
                self.ui.present_hud = Some(now);
                self.ui.words = Some(now);
                self.ui.was_fullscreen = w.is_fullscreen();
                self.play = true;
                if !self.ui.was_fullscreen {
                    w.toggle_fullscreen();
                }
                return;
            }
            CopyLayers => {
                if !self.s.sel.is_empty() && self.copy_selection(cx) {
                    self.status = "Copied".into();
                }
                return;
            }
            CutLayers => {
                if !self.s.sel.is_empty() && self.copy_selection(cx) {
                    let dead = old.slide().descendants(&ids);
                    self.s.slide_mut().nodes.retain(|n| !dead.contains(&n.id));
                    self.s.sel.clear();
                }
            }
            PasteLayers(at) => {
                if !self.paste_layers(at, cx) && at.is_none() {
                    self.paste_images(cx);
                }
                return;
            }
            Distribute(axis) => {
                self.s.slide_mut().distribute(&ids, axis);
            }
            ToggleSlideHidden(target) => {
                let targets = target.map_or_else(|| self.active_slides(), |i| vec![i]);
                let valid: Vec<usize> = targets.into_iter().filter(|&i| i < count).collect();
                if valid.is_empty() {
                    return;
                }
                let hide_all = valid.iter().any(|&i| !self.s.doc.slides[i].hidden);
                for i in valid {
                    self.s.doc.slides[i].hidden = hide_all;
                }
            }
            GridRow(down) => {
                let cols = overview_columns(w.viewport_size().width.into());
                let dst = if down {
                    (self.s.i + cols).min(count - 1)
                } else {
                    self.s.i.saturating_sub(cols)
                };
                self.select_slide_click(dst, false, false);
                self.ui.slide_sel = vec![dst];
            }
            ToggleSlideGrid => {
                self.ui.slide_grid = !self.ui.slide_grid;
                self.ui.last_grid = None;
                self.ui.last_thumb = None;
                if self.ui.slide_grid {
                    self.s.sel.clear();
                }
                self.ui.slide_drop = None;
                self.ui.slide_menu = None;
                return;
            }
            Hide => self.hide = !self.hide,
            Layers(show) => {
                self.ui.tree.revealed = None;
                self.hide = false;
                self.layers = show
            }
            SelectTool => (),
            Clear => self.s.sel.clear(),
            ChooseLayer => unreachable!(),
            ToggleLayer(id) => {
                if !self.s.slide().blocked(id, true) {
                    if self.s.sel.contains(&id) {
                        self.s.sel.retain(|p| *p != id);
                    } else {
                        self.s.sel.retain(|p| {
                            !old.slide().chain(id).contains(p)
                                && !old.slide().chain(*p).contains(&id)
                        });
                        self.s.sel.push(id);
                    }
                }
            }
            Pick(id) => {
                if !old.slide().blocked(id, true) {
                    self.s.sel = vec![id]
                }
            }
            Next(d) => self.navigate(d, std::time::Instant::now()),
            DupSlide if self.active_slides().len() > 1 => {
                let indices = self.active_slides();
                let start = indices[indices.len() - 1] + 1;
                let copies: Vec<_> = indices
                    .iter()
                    .map(|&idx| {
                        let mut slide = old.doc.slides[idx].clone();
                        for node in &mut slide.nodes {
                            node.origin = Some(node.origin.unwrap_or(node.id));
                        }
                        remap(&mut slide.nodes);
                        slide
                    })
                    .collect();
                self.s.doc.slides.splice(start..start, copies);
                self.ui.slide_sel = (start..start + indices.len()).collect();
                self.s.i = start;
                self.s.sel.clear();
                self.ui.layouts.clear();
                self.layers = false;
            }
            New | DupSlide | SmartCopy => {
                let mut slide = if matches!(cmd, New) {
                    Slide {
                        hidden: false,
                        fill: Default::default(),
                        transition: 0,
                        inset: old.slide().inset,
                        duration: old.slide().duration,
                        bg: old.slide().bg,
                        nodes: vec![],
                    }
                } else {
                    old.slide().clone()
                };
                for n in &mut slide.nodes {
                    n.origin = Some(n.origin.unwrap_or(n.id))
                }
                remap(&mut slide.nodes);
                if matches!(cmd, SmartCopy) {
                    slide.transition = 3;
                    slide.duration = 0.8
                }
                self.s.i += 1;
                self.s.doc.slides.insert(self.s.i, slide);
                self.ui.slide_sel = vec![self.s.i];
                self.ui.layouts.clear();
                self.s.sel.clear();
                self.layers = false
            }
            DelSlide => {
                let active = self.active_slides();
                if active.len() < count {
                    let first = active[0];
                    for &idx in active.iter().rev() {
                        self.s.doc.slides.remove(idx);
                    }
                    self.s.i = first.min(self.s.doc.slides.len() - 1);
                    self.ui.slide_sel = vec![self.s.i];
                    self.ui.layouts.clear();
                    self.s.sel.clear()
                }
            }
            ClearSlide => {
                self.s.slide_mut().nodes.clear();
                self.s.sel.clear()
            }
            Insert(kind) => {
                self.ui.tool = Some(kind);
                self.ui.hand = false;
                self.s.sel.clear()
            }
            Delete => {
                let dead = old.slide().descendants(&ids);
                self.s.slide_mut().nodes.retain(|n| !dead.contains(&n.id));
                self.s.sel.clear()
            }
            Copy => {
                let all = old.slide().descendants(&ids);
                let mut ns: Vec<_> = old
                    .slide()
                    .nodes
                    .iter()
                    .filter(|n| all.contains(&n.id))
                    .cloned()
                    .collect();
                let mut picks = vec![];
                for (i, n) in ns.iter_mut().enumerate() {
                    if ids.contains(&n.id) {
                        picks.push(i);
                        n.rect[0] += 24.;
                        n.rect[1] += 24.
                    }
                }
                for n in &mut ns {
                    n.origin = None
                }
                remap(&mut ns);
                self.s.sel = picks.iter().map(|i| ns[*i].id).collect();
                self.s.slide_mut().nodes.extend(ns)
            }
            Group => {
                if let Some(frame) = old
                    .selected()
                    .filter(|n| ids.len() == 1 && n.kind == Kind::Frame)
                {
                    if frame.flow == Flow::Free && old.editable_frame().is_some() {
                        self.s.node().unwrap().flow = Flow::Row;
                    }
                } else if let Some(id) = self.s.slide_mut().group(&ids) {
                    self.s.sel = vec![id]
                } else {
                    self.status = "Select sibling layers".into()
                }
            }
            Ungroup => {
                if let Some(id) = old.ungroupable_frame() {
                    self.s.sel = self.s.slide_mut().ungroup_frame(id);
                }
            }
            Layout(flow) => {
                if let Some(n) = self.s.node() {
                    n.flow = flow;
                    if flow == Flow::Free {
                        n.modes = [model::Mode::Fixed; 2]
                    }
                }
            }
            Mode(i, m) => {
                if let Some(n) = self.s.node() {
                    n.modes[i] = m;
                    if m == model::Mode::Fill
                        && let Some(parent) = n.parent
                        && let Some(p) =
                            self.s.slide_mut().nodes.iter_mut().find(|x| x.id == parent)
                        && p.modes[i] == model::Mode::Hug
                    {
                        p.modes[i] = model::Mode::Fixed
                    }
                }
            }
            Paint(c) => {
                let r = self.range();
                if self.editing && !r.is_empty() {
                    self.s.node().unwrap().color_range(r, c)
                } else {
                    self.s.color(c, self.ui.end)
                }
            }
            Step(axis @ 0..=1, d) => {
                if let [id] = old.sel.as_slice() {
                    self.s.slide_mut().nudge_layout(*id, axis, d > 0.);
                }
                let roots = old.slide().movable_roots(&old.sel);
                for n in &mut self.s.slide_mut().nodes {
                    if roots.contains(&n.id) {
                        n.rect[axis] += d;
                    }
                }
            }
            Step(i, d) => {
                if let Some(n) = self.s.node() {
                    match i {
                        2 | 3 => {
                            n.rect[i] = (n.rect[i] + d).max(4.);
                            n.modes[i - 2] = model::Mode::Fixed
                        }
                        4 => n.gap = (n.gap + d).max(0.),
                        5 => n.pad = (n.pad + d).max(0.),
                        6 => n.radius = (n.radius + d).max(0.),
                        _ => {
                            if n.kind == Kind::Text && n.role.is_some() {
                                n.role_overrides |= 2;
                            }
                            n.font = (n.font + d).clamp(6., 400.)
                        }
                    }
                }
            }
            Format(bit) => {
                let range = if self.editing { self.range() } else { 0..0 };
                if self.editing && range.is_empty() {
                    let bits = self.ui.typing.next_flags.unwrap_or_else(|| {
                        self.s
                            .selected()
                            .unwrap()
                            .flags_at(self.cursor.saturating_sub(1))
                    });
                    self.ui.typing.next_flags = Some(bits ^ bit);
                } else if let Some(n) = self.s.node().filter(|n| n.kind == Kind::Text) {
                    if bit == 1 && !self.editing && n.role.is_some() {
                        n.role_overrides |= 4;
                    }
                    n.format_text(range, bit)
                }
                self.ui.typing.last = None;
            }
            FontMenu => {
                self.ui.font_role = None;
                self.ui.typing.open_fonts(cx);
            }
            RoleFonts(role) => {
                if self.ui.font_role != Some(role) {
                    self.ui.typing.menu = false;
                }
                self.ui.font_role = Some(role);
                self.ui.typing.open_fonts(cx);
                let styles = self.s.doc.resolved_styles();
                self.ui.typing.index = self
                    .ui
                    .typing
                    .fonts
                    .iter()
                    .position(|f| *f == styles.get(role).family)
                    .unwrap_or(0);
            }
            Family(i) => {
                if let Some(role) = self.ui.font_role.take().filter(|_| self.s.sel.is_empty()) {
                    let mut token = self.s.doc.resolved_styles().get(role).clone();
                    token.family = self.ui.typing.fonts[i].clone();
                    self.s.doc.update_role_style(role, token);
                } else if let Some(n) = self.s.node() {
                    n.serif = false;
                    n.family = self.ui.typing.fonts[i].clone();
                    if n.kind == Kind::Text && n.role.is_some() {
                        n.role_overrides |= 1;
                    }
                }
            }
            AssignRole(role) => {
                if let Some(id) = self.s.sel.last().copied() {
                    self.s.doc.assign_role(self.s.i, id, role);
                }
            }
            PushStyleToRole => {
                if let Some(n) = self.s.selected().filter(|n| n.kind == Kind::Text).cloned()
                    && let Some(role) = n.role
                {
                    let tok = TextToken {
                        family: n.family_name().to_string(),
                        size: n.font,
                        bold: n.bold,
                        color: n.color,
                    };
                    self.s.doc.update_role_style(role, tok);
                    if let Some(node) = self.s.node() {
                        node.role_overrides = 0;
                    }
                    self.status = format!("Updated {} across deck", role.label());
                }
            }
            ResetRoleOverrides => {
                if let Some(id) = self.s.sel.last().copied() {
                    self.s.doc.reset_node_overrides(self.s.i, id);
                }
            }
            Justify(i) => {
                if let Some(n) = self.s.node() {
                    n.justify = i
                }
            }
            Edit => {
                if self.s.selected().is_some_and(|n| n.kind == Kind::Text) {
                    self.begin_text();
                    return;
                }
            }
            Order(forward) => {
                if let Some(n) = old.selected() {
                    let siblings: Vec<_> = old
                        .slide()
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(_, x)| x.parent == n.parent)
                        .map(|(i, _)| i)
                        .collect();
                    let i = siblings
                        .iter()
                        .position(|&i| old.slide().nodes[i].id == n.id)
                        .unwrap();
                    let j = if forward { i + 1 } else { i.wrapping_sub(1) };
                    if j < siblings.len() {
                        let mut roots: Vec<_> =
                            siblings.iter().map(|&i| old.slide().nodes[i].id).collect();
                        roots.swap(i, j);
                        let mut result = vec![];
                        let mut seen = vec![];
                        for node in &old.slide().nodes {
                            if roots.contains(&node.id) {
                                if seen.is_empty() {
                                    for &id in &roots {
                                        let family = old.slide().descendants(&[id]);
                                        result.extend(
                                            old.slide()
                                                .nodes
                                                .iter()
                                                .filter(|x| family.contains(&x.id))
                                                .cloned(),
                                        );
                                        seen.extend(family)
                                    }
                                }
                            } else if !seen.contains(&node.id) {
                                result.push(node.clone())
                            }
                        }
                        self.s.slide_mut().nodes = result
                    }
                }
            }
        }
        if self.s.doc != old.doc {
            self.record(old);
            if matches!(cmd, DelSlide) {
                let shown_at = std::time::Instant::now();
                self.ui.deleted_slides = Some((count - self.s.doc.slides.len(), shown_at));
                cx.spawn(async move |editor, cx| {
                    Timer::after(std::time::Duration::from_secs(5)).await;
                    let _ = editor.update(cx, |a, cx| {
                        if a.ui.deleted_slides.is_some_and(|(_, at)| at == shown_at) {
                            a.ui.deleted_slides = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        use Cmd::*;
        let k = &e.keystroke;
        let m = k.modifiers;
        let key = k.key.as_str();
        if self.ui.zoom_menu || self.ui.slide_menu.is_some() || self.ui.menu.is_some() {
            self.ui.zoom_menu = false;
            self.ui.tree.picking = false;
            self.ui.tree.hovered = None;
            self.ui.menu = None;
            self.ui.slide_menu = None;
            cx.notify();
            if key == "escape" {
                return;
            }
        }
        if self.ui.conflict.is_some() {
            if key == "escape" {
                self.run(ConflictCancel, w, cx);
            }
            return;
        }
        if self.ui.quit_guard.is_some() {
            if key == "escape" {
                self.run(CancelQuit, w, cx);
            }
            return;
        }
        if self.ui.crop.is_some() {
            if m.platform && key == "v" {
                self.paste_images(cx);
                return;
            }
            self.crop_key(k, w, cx);
            return;
        }
        if self.drag.is_some() || self.ui.drop_preview {
            if key == "escape" {
                self.cancel_drag();
                cx.notify();
            }
            return;
        }
        if self.ui.photos.is_some() {
            self.photo_key(k, cx);
            return;
        }
        if self.ui.library.is_some() {
            self.library_key(k, w, cx);
            return;
        }
        if self.ui.draft.is_some() {
            self.draft_key(k, cx);
            return;
        }
        if self.ui.tree.rename.is_some() {
            self.rename_key(k, cx);
            return;
        }
        if key == "enter" && self.ui.pending.is_some() && self.drag.is_none() {
            self.ui.draft = self.ui.pending.take();
            self.ui.tool = None;
            cx.notify();
            return;
        }
        if self.ui.finder.is_some() {
            self.finder_key(k, w, cx);
            return;
        }
        if self.ui.palette.is_some() {
            self.palette_key(k, w, cx);
            return;
        }
        if !self.play && m.platform && (key == "k" || key == "p" && m.shift) {
            self.run(Commands(false), w, cx);
            return;
        }
        if m.platform && key == "," && !self.play {
            self.run(Settings, w, cx);
            return;
        }
        if self.ui.settings {
            match key {
                "escape" if !self.ui.search.is_empty() => self.ui.search.clear(),
                "escape" => self.run(Settings, w, cx),
                "f" if m.platform => self.ui.searching = true,
                "q" if m.platform => self.run(RequestQuit, w, cx),
                "v" if m.platform => {
                    if let Some(v) = cx.read_from_clipboard().and_then(|v| v.text()) {
                        self.ui.search = v.chars().take(64).collect();
                        self.ui.searching = true
                    }
                }
                "backspace" => {
                    self.ui.search.pop();
                }
                _ if !m.platform && !m.control => {
                    let printable = k.key_char.as_deref().or_else(|| match key {
                        "space" => Some(" "),
                        v if v.chars().count() == 1 => Some(v),
                        _ => None,
                    });
                    if let Some(t) = printable
                        && self.ui.search.chars().count() < 64
                        && !t.contains(char::is_control)
                    {
                        self.ui.searching = true;
                        self.ui.search.push_str(t)
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }
        if self.ui.entry.is_some() {
            if m.platform && matches!(key, "s" | "z" | "q" | "o" | "n") {
                self.finish_number(true);
            } else {
                self.input(k, cx);
                cx.stop_propagation();
                return;
            }
        }
        if self.ui.home {
            match key {
                "escape" => self.run(Resume, w, cx),
                "o" if m.platform => self.run(Open, w, cx),
                "n" if m.platform => self.run(Blank, w, cx),
                "q" if m.platform => self.run(RequestQuit, w, cx),
                _ => {}
            }
            return;
        }
        if self.play {
            match key {
                "escape" if self.ui.blackout.is_some() => {
                    self.ui.blackout = None;
                    self.ui.present_hud = Some(std::time::Instant::now());
                    cx.notify();
                }
                "escape" => self.run(Play, w, cx),
                "b" => {
                    self.ui.blackout = if self.ui.blackout == Some(false) {
                        None
                    } else {
                        Some(false)
                    };
                    self.ui.present_hud = Some(std::time::Instant::now());
                    cx.notify();
                }
                "w" => {
                    self.ui.blackout = if self.ui.blackout == Some(true) {
                        None
                    } else {
                        Some(true)
                    };
                    self.ui.present_hud = Some(std::time::Instant::now());
                    cx.notify();
                }
                "backspace" if !self.ui.jump_buf.is_empty() => {
                    self.ui.jump_buf.pop();
                    self.ui.present_hud = Some(std::time::Instant::now());
                    cx.notify();
                }
                "enter" if !self.ui.jump_buf.is_empty() => {
                    if let Ok(num) = self.ui.jump_buf.parse::<usize>() {
                        let target = num.clamp(1, self.s.doc.slides.len()) - 1;
                        if self.s.doc.slides[target].hidden {
                            self.ui.jump_buf.clear();
                            cx.notify();
                            return;
                        }
                        self.s.i = target;
                        self.ui.slide_sel = vec![target];
                        self.s.sel.clear();
                        self.ui.anim = None;
                        self.ui.queued = false;
                        self.ui.blackout = None;
                        self.ui.words = Some(std::time::Instant::now());
                    }
                    self.ui.jump_buf.clear();
                    self.ui.present_hud = Some(std::time::Instant::now());
                    cx.notify();
                }
                d if !m.platform
                    && !m.control
                    && d.len() == 1
                    && d.chars().all(|c| c.is_ascii_digit()) =>
                {
                    if self.ui.jump_buf.len() < 3 {
                        self.ui.jump_buf.push_str(d);
                    }
                    self.ui.present_hud = Some(std::time::Instant::now());
                    cx.notify();
                }
                "left" | "up" | "pageup" | "backspace" => self.run(Next(-1), w, cx),
                "right" | "down" | "pagedown" | "space" | "enter" => self.run(Next(1), w, cx),
                _ => {}
            }
            return;
        }
        if self.ui.typing.menu {
            let t = &mut self.ui.typing;
            let ids = t.matches();
            match key {
                "escape" => t.menu = false,
                "enter" => {
                    if let Some(&id) = ids.get(t.index) {
                        self.run(Family(id), w, cx)
                    }
                }
                "down" => t.index = (t.index + 1).min(ids.len().saturating_sub(1)),
                "up" => t.index = t.index.saturating_sub(1),
                "backspace" => {
                    t.query.pop();
                    t.index = 0
                }
                _ => {
                    if let Some(v) = blocks::typed(k, cx) {
                        t.query.extend(v.chars().take(48));
                        t.index = 0
                    }
                }
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.s.selected().is_some_and(|n| n.kind == Kind::Text)
            && m.platform
            && matches!(key, "b" | "i" | "u")
        {
            self.run(
                Format(match key {
                    "b" => 1,
                    "i" => 2,
                    _ => 4,
                }),
                w,
                cx,
            );
            cx.stop_propagation();
            return;
        }
        if m.platform && key == "f" {
            self.run(Find(m.alt), w, cx);
            cx.stop_propagation();
            return;
        }
        if self.editing {
            if self.type_key(k, cx) || !m.platform {
                return;
            }
        }
        if key == "space" && !m.platform && !m.control && !self.ui.slide_grid && !self.editing {
            self.ui.space_pan = true;
            self.ui.hot_grip = None;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let d = if m.shift { 10. } else { 1. };
        let cmd = if m.platform {
            match key {
                "a" if !self.editing && !self.ui.slide_grid => {
                    self.run(SelectTool, w, cx);
                    self.s.sel = self
                        .s
                        .slide()
                        .nodes
                        .iter()
                        .filter(|n| n.parent.is_none() && !n.hidden && !n.locked)
                        .map(|n| n.id)
                        .collect();
                    return;
                }
                "c" if m.alt && !self.editing => CopyStyle,
                "v" if m.alt && !self.editing => PasteStyle,
                "g" if m.alt && !self.editing && !self.ui.slide_grid => Ungroup,
                "g" if m.shift && !self.editing => Columns,
                "c" if !self.editing && !self.s.sel.is_empty() => CopyLayers,
                "x" if !self.editing && !self.s.sel.is_empty() => CutLayers,
                "v" if !self.editing && !self.ui.slide_grid => PasteLayers(None),
                "r" if !self.editing && self.s.sel.len() == 1 => {
                    Rename(*self.s.sel.last().unwrap())
                }
                "e" if m.shift => ExportPdf,
                "s" => Save(m.shift),
                "v" | "x" | "c" if self.ui.slide_grid => return,
                "o" => Open,
                "d" => {
                    if self.s.sel.is_empty() {
                        DupSlide
                    } else {
                        Copy
                    }
                }
                "n" => New,
                "z" => {
                    if m.shift {
                        Redo
                    } else {
                        Undo
                    }
                }
                "0" => Fit,
                "1" => Scale(100),
                "=" | "+" => Zoom(1.25),
                "-" => Zoom(0.8),
                "q" => {
                    self.run(RequestQuit, w, cx);
                    return;
                }
                _ => return,
            }
        } else {
            match key {
                "escape" | "enter" if self.ui.slide_grid => ToggleSlideGrid,
                "left" if self.ui.slide_grid => Next(-1),
                "right" if self.ui.slide_grid => Next(1),
                "up" if self.ui.slide_grid => GridRow(false),
                "down" if self.ui.slide_grid => GridRow(true),
                "up" | "down" if self.ui.slide_focus && self.s.sel.is_empty() => {
                    Next(if key == "up" { -1 } else { 1 })
                }
                "backspace" | "delete" if self.targets_slides(w, w.mouse_position()) => {
                    if e.is_held || self.s.doc.slides.len() < 2 {
                        return;
                    }
                    DelSlide
                }
                "g" if !m.shift => ToggleSlideGrid,
                _ if self.ui.slide_grid => return,
                "a" if m.shift => Group,
                "1" | "!" if m.shift => Fit,
                "pagedown" => Next(1),
                "pageup" => Next(-1),
                "t" => Insert(Kind::Text),
                "l" if m.shift => Insert(Kind::Arrow),
                "l" => Insert(Kind::Line),
                "p" if m.shift => Photos(false),
                "i" if m.shift => IconsPanel(false),
                "i" => More,
                "2" | "@" if m.shift => FocusSelection,
                "s" if m.shift => Pref(4),
                "s" => Commands(true),
                "r" => Insert(Kind::Rectangle),
                "o" => Insert(Kind::Ellipse),
                "f" => Insert(Kind::Frame),
                "f2" if self.s.sel.len() == 1 => Rename(*self.s.sel.last().unwrap()),
                "enter" if !m.shift && self.s.selected().is_some_and(|n| n.kind.block()) => {
                    EditBlock
                }
                "enter" if !m.shift => Edit,
                "escape" if self.ui.hand || self.ui.tool.is_some() => SelectTool,
                "v" => SelectTool,
                "escape" => Clear,
                "h" => Hand,
                "enter" if m.shift => Parent,
                "tab" => Hide,
                "backspace" | "delete" => Delete,
                "left" => Step(0, -d),
                "right" => Step(0, d),
                "up" => Step(1, -d),
                "down" => Step(1, d),
                _ => return,
            }
        };
        self.run(cmd, w, cx)
    }
}
fn run_smoke_test(editor: Entity<Editor>, w: &mut Window, cx: &mut App) {
    let wait = |ms| Timer::after(std::time::Duration::from_millis(ms));
    w.spawn(cx, async move |cx| {
        let tmp = tempfile::tempdir().expect("smoke tempdir");
        let tmp_path = tmp.path().to_path_buf();
        let step = |label: &'static str| {
            eprintln!("SMOKE: {label}");
        };

        macro_rules! tick {
            ($body:expr) => {{
                cx.update(|w, cx| {
                    editor.update(cx, |a, cx| {
                        let f: &mut dyn FnMut(&mut Editor, &mut Window, &mut Cx) = &mut $body;
                        f(a, w, cx);
                        cx.notify();
                    });
                })
                .expect("smoke update");
                wait(70).await;
            }};
        }

        // Isolate drafts from user data
        tick!(|a, _, _| {
            a.ui.recovery = recovery::Recovery::with_root(tmp_path.clone());
            // 1. Home with failed suspended doc
            a.ui.home = true;
            a.ui.suspended.push(SuspendedDoc {
                state: State {
                    doc: demo(),
                    i: 0,
                    sel: vec![],
                },
                path: Some(tmp_path.join("SmokeA.deck")),
                disk_stamp: None,
                draft_id: Id::new_v4(),
                draft_name: Some("SmokeA".into()),
                dirty: true,
                draft_failed: true,
                draft_error: Some("Disk read-only".into()),
                draft_pending: true,
            });
        });
        step("1 home + failed suspended");

        tick!(|a, w, cx| {
            a.run(Cmd::Settings, w, cx);
            a.ui.search = "snap".into();
        });
        step("2 settings + search");

        tick!(|a, w, cx| {
            a.ui.suspended.clear();
            a.run(Cmd::Blank, w, cx);
            // Put one node then verify DelSlide does NOT wipe single slide
            let n = Node::new(Kind::Rectangle, [100., 100., 180., 110.], 0x551100);
            a.s.slide_mut().nodes.push(n);
            a.run(Cmd::DelSlide, w, cx);
            assert_eq!(
                a.s.slide().nodes.len(),
                1,
                "DelSlide must not clear single slide"
            );
            a.s.slide_mut().nodes.clear();
        });
        step("3 blank new deck + empty hint + trash-disabled");

        tick!(|a, w, cx| {
            a.run(Cmd::Sample, w, cx);
        });
        step("4 studio demo 13 slides");
        tick!(|a, w, cx| {
            let before = a.s.doc.clone();
            a.run(Cmd::Find(true), w, cx);
            let f = a.ui.finder.as_mut().unwrap();
            f.query = "Smart".into();
            f.replacement = "Fluid".into();
            f.update(&a.s.doc);
            assert!(f.total() >= 2);
            a.replace_hits(true, w, cx);
            assert!(a.s.doc == before);
            a.replace_hits(true, w, cx);
            assert!(a.s.doc != before);
            a.ui.finder = None;
            a.run(Cmd::Undo, w, cx);
            assert!(a.s.doc == before);
            a.run(Cmd::Review, w, cx);
            assert!(a.ui.finder.as_ref().unwrap().pages == 13);
        });
        tick!(|a, w, cx| {
            a.ui.finder = None;
            a.run(Cmd::Sample, w, cx);
        });
        tick!(|a, w, cx| {
            a.run(Cmd::ExportMenu, w, cx);
            assert!(a.ui.palette.as_ref().unwrap().export);
        });
        tick!(|a, w, cx| {
            a.palette_key(&Keystroke::parse("escape").unwrap(), w, cx);
            assert!(a.ui.palette.is_none());
        });
        tick!(|a, w, cx| {
            a.s.i = 1;
            let n = &a.s.slide().nodes;
            let (parent, child) = (n[2].id, n[9].id);
            a.ui.folded.insert(parent);
            a.run(Cmd::Pick(child), w, cx);
            a.run(Cmd::Layers(true), w, cx);
            a.run(Cmd::Scale(100), w, cx);
            a.run(Cmd::Fit, w, cx);
            assert_eq!(a.s.sel, vec![child]);
        });
        tick!(|a, w, cx| {
            assert!(!a.ui.folded.contains(&a.s.slide().nodes[2].id));
            let width = a.s.selected().unwrap().rect[2];
            a.ui.entry = Some(inspector_input::Entry {
                index: 2,
                text: Some("+16".into()),
            });
            a.input(&Keystroke::parse("tab").unwrap(), cx);
            assert_eq!(a.s.selected().unwrap().rect[2], width + 16.);
            assert_eq!(a.ui.entry.as_ref().unwrap().index, 3);
            a.run(Cmd::Undo, w, cx);
            a.run(Cmd::ToggleLayer(a.s.slide().nodes[10].id), w, cx);
            assert_eq!(a.s.sel.len(), 2);
        });
        tick!(|a, w, cx| {
            a.ui.entry = Some(inspector_input::Entry {
                index: 2,
                text: Some("90".into()),
            });
            assert!(a.finish_number(false));
            assert!(a.s.sel.iter().all(|&id| a.s.slide().get(id).rect[2] == 90.));
            a.run(Cmd::Undo, w, cx);
            a.run(Cmd::Pick(a.s.slide().nodes[9].id), w, cx);
            a.run(Cmd::Parent, w, cx);
            assert_eq!(a.s.selected().unwrap().name(), "Shape");
            a.run(Cmd::Step(0, 1.), w, cx);
            assert_eq!(a.s.slide().nodes[3].name(), "Scale");
            a.run(Cmd::Undo, w, cx);
            a.run(Cmd::Layers(false), w, cx);
            a.run(Cmd::EditSlide(0), w, cx);
        });
        step("4a nested layers, field editing, selection changes and auto layout");
        tick!(|a, w, cx| {
            a.run(Cmd::EditSlide(1), w, cx);
            let frame = a.s.slide().nodes[2].id;
            a.run(Cmd::Pick(frame), w, cx);
            for flow in [Flow::Column, Flow::Grid] {
                a.run(Cmd::Layout(flow), w, cx);
                let before = a.s.doc.clone();
                let history = a.undo.len();
                a.run(Cmd::Group, w, cx);
                assert!(a.s.doc == before);
                assert_eq!(a.undo.len(), history);
                a.run(Cmd::Undo, w, cx);
            }
            let before = a.s.doc.clone();
            a.run(Cmd::Ungroup, w, cx);
            assert!(!a.s.slide().nodes.iter().any(|n| n.id == frame));
            a.run(Cmd::Undo, w, cx);
            assert!(a.s.doc == before);
            a.run(Cmd::EditSlide(0), w, cx);
        });
        tick!(|a, w, cx| {
            let id = a.s.slide().nodes[0].id;
            a.run(Cmd::Pick(id), w, cx);
            a.ui.slide_sel = vec![0, 1];
            let y = px(a.canvas_top() + 1.);
            assert!(a.slide_delete_preview(w, point(px(1.), y)));
            assert!(!a.slide_delete_preview(w, point(px(LEFT + 1.), y)));
            a.run(Cmd::DelSlide, w, cx);
            assert_eq!(a.ui.deleted_slides.map(|(count, _)| count), Some(2));
            assert_eq!(a.s.doc.slides.len(), 11);
        });
        tick!(|a, w, cx| {
            a.run(Cmd::Undo, w, cx);
            assert!(a.ui.deleted_slides.is_none());
            assert_eq!(a.s.doc.slides.len(), 13);
        });
        tick!(|a, w, cx| {
            let id =
                a.s.slide()
                    .nodes
                    .iter()
                    .find(|n| n.kind == Kind::Text && !n.text.is_empty())
                    .unwrap()
                    .id;
            a.s.sel = vec![id];
            a.begin_text();
            assert!(!a.range().is_empty());
            a.slide_pointer(
                1,
                &MouseDownEvent {
                    button: MouseButton::Left,
                    ..Default::default()
                },
                w,
                cx,
            );
            a.finish(cx);
            assert!(!a.editing && a.s.sel.is_empty());
            assert_eq!(a.s.i, 1);
        });
        tick!(|a, w, cx| {
            a.ui.slide_sel = vec![0, 1];
            a.slide_pointer(
                0,
                &MouseDownEvent {
                    button: MouseButton::Right,
                    ..Default::default()
                },
                w,
                cx,
            );
            a.run(Cmd::ClearSlide, w, cx);
            assert!(a.s.doc.slides[0].nodes.is_empty());
            assert!(!a.s.doc.slides[1].nodes.is_empty());
            a.run(Cmd::Undo, w, cx);
            a.ui.slide_sel = vec![0, 1];
            a.run(Cmd::DupSlide, w, cx);
            assert_eq!(a.active_slides(), vec![2, 3]);
            assert_eq!(a.s.doc.slides.len(), 15);
            a.run(Cmd::Undo, w, cx);
            a.s.doc.slides[1].hidden = true;
            a.s.i = 2;
            assert_eq!(a.previous_visible(), Some(0));
            a.ui.prefs.reduce = true;
            a.run(Cmd::Transition(4), w, cx);
            assert!(a.ui.preview.is_none());
            a.run(Cmd::Scale(100), w, cx);
            assert!(a.ui.camera.is_none());
            a.run(Cmd::Fit, w, cx);
            a.ui.prefs.reduce = false;
            for kind in 4..=7 {
                a.run(Cmd::Transition(kind), w, cx);
                assert!(a.ui.preview.is_some());
            }
            a.ui.preview = None;
            a.s.i = 0;
            a.play = true;
            a.ui.prefs.reduce = false;
            let now = std::time::Instant::now();
            a.navigate(1, now);
            let f = a.ui.anim.unwrap();
            assert_eq!((f.lower, f.upper), (0, 2));
            a.navigate(-1, now + std::time::Duration::from_millis(10));
            assert_eq!(a.s.i, 0);
            a.play = false;
            a.ui.anim = None;
            a.s.doc.slides[1].hidden = false;
        });
        tick!(|a, w, cx| {
            let path = tmp_path.join("reload.deck");
            a.s.doc.save(&path).unwrap();
            a.path = Some(path.clone());
            a.ui.disk_stamp = DiskStamp::read(&path);
            a.ui.recovery.dirty = false;
            a.undo.push(a.s.clone());
            demo().save(&path).unwrap();
            a.load_file(path);
            assert!(a.undo.is_empty() && a.redo.is_empty());
            assert_eq!(a.s.doc.slides.len(), 3);
            a.run(Cmd::Sample, w, cx);
            a.run(Cmd::RoleFonts(StyleRole::Heading), w, cx);
            assert!(a.ui.typing.menu);
        });
        tick!(|a, w, cx| {
            a.run(Cmd::Family(0), w, cx);
            assert_eq!(
                a.s.doc.resolved_styles().get(StyleRole::Heading).family,
                a.ui.typing.fonts[0]
            );
            a.run(Cmd::Undo, w, cx);
        });
        step("4b slide focus, batch duplicate, hidden transition, reload and font picker");

        tick!(|a, w, cx| {
            a.run(Cmd::Layers(true), w, cx);
        });
        step("5 layers tab");

        tick!(|a, w, cx| {
            a.run(Cmd::Layers(false), w, cx);
            a.run(Cmd::ToggleSlideGrid, w, cx);
            a.ui.slide_sel = vec![0, 1, 2];
            a.ui.slide_drop = Some(5);
        });
        step("6 grid view + multi-select + smart-break banner");

        tick!(|a, w, cx| {
            a.ui.slide_drop = None;
            a.run(Cmd::ToggleSlideGrid, w, cx);
            // 7. 3+ free layers for Distribute H/V
            a.run(Cmd::Blank, w, cx);
            let n1 = Node::new(Kind::Rectangle, [40., 100., 100., 60.], 0xff0000);
            let n2 = Node::new(Kind::Rectangle, [200., 100., 100., 60.], 0x00ff00);
            let n3 = Node::new(Kind::Rectangle, [500., 100., 100., 60.], 0x0000ff);
            let ids = vec![n1.id, n2.id, n3.id];
            a.s.slide_mut().nodes.extend([n1, n2, n3]);
            a.s.sel = ids;
        });
        step("7 3-layer distribute inspector");

        tick!(|a, w, cx| {
            // Auto layout child + Fill tooltip with Hug parent
            let mut f = Node::new(Kind::Frame, [50., 250., 400., 140.], 0);
            f.flow = Flow::Row;
            f.modes = [Mode::Hug, Mode::Fixed];
            let fid = f.id;
            let mut c = Node::new(Kind::Rectangle, [0., 0., 100., 60.], 0x3366ff);
            c.parent = Some(fid);
            let cid = c.id;
            a.s.slide_mut().nodes.extend([f, c]);
            a.s.sel = vec![cid];
            a.run(Cmd::CopyLayers, w, cx);
            a.run(Cmd::PasteLayers(None), w, cx);
            a.run(Cmd::CutLayers, w, cx);
            a.run(Cmd::Undo, w, cx);
            a.run(Cmd::Redo, w, cx);
        });
        step("8 auto-layout child + copy/paste/cut/undo/redo");

        tick!(|a, w, cx| {
            a.run(Cmd::ToggleSlideHidden(None), w, cx);
            a.run(Cmd::ClearSlide, w, cx);
            a.run(Cmd::Undo, w, cx);
        });
        step("9 hide slide + clear slide + undo");

        tick!(|a, w, cx| {
            a.run(Cmd::Commands(false), w, cx);
        });
        step("10a command palette");

        tick!(|a, _, _| {
            a.ui.palette = None;
            a.ui.menu = Some((300., 300.));
        });
        step("10b canvas context menu");

        tick!(|a, _, _| {
            a.ui.menu = None;
            a.ui.slide_menu = Some((120., 200., 0));
        });
        step("10c slide context menu");

        tick!(|a, _, _| {
            a.ui.slide_menu = None;
            a.ui.validation_error = Some(ValidationError {
                message: "Invalid layer \"Box\": geometry out of bounds on slide 1".into(),
                slide: Some(0),
                node: None,
                layer_name: Some("Box".into()),
            });
        });
        step("11a validation error banner");

        tick!(|a, _, _| {
            a.ui.validation_error = None;
            a.ui.recovery.failed = true;
            a.ui.recovery.error = Some("Permission denied".into());
        });
        step("11b recovery error banner");

        tick!(|a, _, _| {
            a.ui.recovery.failed = false;
            a.ui.recovery.error = None;
            a.ui.conflict = Some(SaveConflict {
                path: tmp_path.join("Deck.deck"),
                disk_modified: Some(std::time::SystemTime::now()),
                lines: vec!["Slide 1: changed (current 2 layers, disk 3 layers)".into()],
            });
        });
        step("12 conflict modal");

        tick!(|a, w, cx| {
            a.run(Cmd::ConflictCancel, w, cx);
            a.ui.quit_guard = Some(vec![UnsavedIssue {
                suspended: None,
                title: "SmokeDoc".into(),
                reason: "Disk full".into(),
            }]);
        });
        step("13 quit guard modal");

        tick!(|a, w, cx| {
            a.run(Cmd::CancelQuit, w, cx);
            a.play = true;
            a.ui.present_hud = Some(std::time::Instant::now());
        });
        step("14a present HUD");

        tick!(|a, _, _| {
            a.ui.jump_buf = "5".into();
        });
        step("14b present jump pill");

        tick!(|a, _, _| {
            a.ui.jump_buf.clear();
            a.ui.blackout = Some(false);
        });
        step("14c present blackout");

        tick!(|a, _, _| {
            a.ui.blackout = Some(true);
        });
        step("14d present whiteout");

        tick!(|a, w, cx| {
            a.play = false;
            a.ui.blackout = None;
            a.ui.present_hud = None;
            a.run(Cmd::Blank, w, cx);
            let n = Node::new(Kind::Rectangle, [100., 100., 180., 110.], 0x551100);
            let id = n.id;
            a.s.slide_mut().nodes.push(n);
            a.s.sel = vec![id];
            a.undo.clear();
            a.ui.recovery.dirty = false;
            a.drag = Some((Drag::Move, 150., 150., a.s.clone()));
            a.s.node().unwrap().rect = [160., 140., 180., 110.];
            a.key(
                &KeyDownEvent {
                    keystroke: Keystroke::parse("escape").unwrap(),
                    is_held: false,
                },
                w,
                cx,
            );
            assert_eq!(a.s.slide().nodes[0].rect[0], 100., "Esc must revert Move");
            assert_eq!(a.undo.len(), 0, "Cancelled Move must not push undo");
            assert!(!a.ui.recovery.dirty, "Cancelled Move must not mark dirty");
        });
        step("15 drag move cancel via Esc");

        tick!(|a, w, cx| {
            a.run(Cmd::Block(Kind::Code), w, cx);
        });
        step("16 code modal with local undo/redo");

        tick!(|a, w, cx| {
            a.ui.draft = None;
            a.run(Cmd::Block(Kind::Table), w, cx);
        });
        step("17 table modal with paste at cell / replace table");

        tick!(|a, _, _| {
            a.ui.draft = None;
            let pdf_attempt = tmp_path.join("oops.pdf");
            assert!(
                !a.save_to(pdf_attempt.clone(), true),
                "Save must refuse .pdf extension"
            );
            assert!(!pdf_attempt.exists(), "Must not write JSON to .pdf");
            let ppt = tmp_path.join("example.PPTX");
            std::fs::write(&ppt, b"original").unwrap();
            assert!(!a.save_to(ppt.clone(), true));
            assert_eq!(std::fs::read(ppt).unwrap(), b"original");
        });
        step("18 save refuses .pdf extension");

        tick!(|_, _, _| {
            let mut d = showcase::build();
            for s in &mut d.slides {
                s.layout(|n| [n.rect[2].max(80.), n.rect[3].max(32.)]);
            }
            let out = tmp_path.join("smoke.pdf");
            let pages = export::export_pdf(&d, &out).expect("export smoke PDF");
            assert_eq!(pages, 13, "Studio Demo PDF must have 13 pages");
        });
        step("19 export Studio Demo 13-page vector PDF");

        tick!(|a, w, cx| {
            a.run(Cmd::Blank, w, cx);
            let mut t = Node::new(Kind::Text, [80., 80., 400., 90.], 0x20201f);
            t.text = "Styled Heading".into();
            let tid = t.id;
            a.s.slide_mut().nodes.push(t);
            a.s.sel = vec![tid];
            a.run(Cmd::AssignRole(Some(StyleRole::Heading)), w, cx);
            a.run(Cmd::Paint(0x1122aa), w, cx);
            assert_ne!(a.s.selected().unwrap().role_overrides, 0);
        });
        step("20 linked text style + override UI");

        tick!(|a, w, cx| {
            a.run(Cmd::PushStyleToRole, w, cx);
            assert_eq!(a.s.selected().unwrap().role_overrides, 0);
            a.s.sel.clear();
        });
        step("21 slide inspector Deck styles");

        tick!(|a, w, cx| {
            a.run(Cmd::Block(Kind::Chart), w, cx);
            if let Some(d) = a.ui.draft.as_mut() {
                d.paste("Month\tPlan\tActual\nJan\t10\t12\nFeb\t20\tbad");
                d.node.unit = "$".into();
            }
        });
        step("22 multi-series chart modal + error cell + unit");

        tick!(|_, _, _| {
            let mut d = demo();
            let mut c = Node::new(Kind::Chart, [80., 120., 640., 360.], 0xf4512a);
            c.init_block();
            c.text = "Month\tPlan\tActual\nJan\t10\t14\nFeb\t22\t19\nMar\t30\t36".into();
            c.unit = "$".into();
            d.slides[0].nodes.push(c);
            let out = tmp_path.join("multi-chart.pdf");
            let pages = export::export_pdf(&d, &out).expect("multi-series chart PDF");
            assert_eq!(pages, 3);
        });
        step("23 multi-series chart PDF export");

        eprintln!("DECK_SMOKE_TEST: PASS (23 UI states & PDF verified)");
        std::process::exit(0);
    })
    .detach();
}
static PENDING_OPENS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
fn queue_open_path(p: PathBuf) {
    if p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("deck"))
        && let Ok(mut q) = PENDING_OPENS.lock()
    {
        if !q.contains(&p) {
            q.push(p);
        }
    }
}
pub(crate) fn take_pending_open() -> Option<PathBuf> {
    let mut q = PENDING_OPENS.lock().ok()?;
    (!q.is_empty()).then(|| q.remove(0))
}
#[::core::prelude::v1::test]
fn finder_open_preserves_queue() {
    let root = tempfile::tempdir().unwrap();
    let paths = ["one.deck", "two.deck"].map(|s| root.path().join(s));
    for p in &paths {
        std::fs::write(p, b"").unwrap();
        queue_open_path(p.clone());
        queue_open_path(p.clone());
    }
    for p in paths {
        assert_eq!(take_pending_open(), Some(p))
    }
    assert_eq!(take_pending_open(), None);
}
fn deck_destination(p: &mut PathBuf) -> Result<(), &'static str> {
    if p.extension().is_none() {
        p.set_extension("deck");
        if p.try_exists().unwrap_or(true) {
            return Err("Include .deck to confirm replacing an existing file");
        }
    }
    if !p
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("deck"))
    {
        return Err("Save as .deck or use Export for PDF and PowerPoint");
    }
    Ok(())
}
#[::core::prelude::v1::test]
fn refuses_implicit_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("existing.deck"), b"prior").unwrap();
    assert!(deck_destination(&mut dir.path().join("existing")).is_err());
    assert!(deck_destination(&mut dir.path().join("existing.PPTX")).is_err());
    let mut new = dir.path().join("new");
    assert!(deck_destination(&mut new).is_ok());
    assert_eq!(new, dir.path().join("new.deck"));
}
fn main() {
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--mcp") {
        if let Err(e) = mcp::serve() {
            eprintln!("MCP: {e}");
            std::process::exit(1)
        }
        return;
    }
    for arg in std::env::args_os().skip(1) {
        queue_open_path(PathBuf::from(arg));
    }
    let app = Application::new().with_assets(Icons);
    app.on_open_urls(|urls| {
        for raw in urls {
            let path = url::Url::parse(&raw)
                .ok()
                .and_then(|u| u.to_file_path().ok())
                .unwrap_or_else(|| PathBuf::from(raw));
            queue_open_path(path);
        }
    });
    app.run(|cx| {
        let bounds = Bounds::centered(None, size(px(1260.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.), px(540.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Deck".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(14.), px(SIGNAL_Y))),
                }),
                window_background: WindowBackgroundAppearance::Blurred,
                ..Default::default()
            },
            |w, cx| {
                let editor = cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(w);
                    Editor::watch(cx);
                    cx.observe_window_activation(w, |a, w, cx| {
                        if !w.is_window_active() {
                            a.ui.space_pan = false;
                            if matches!(a.drag, Some((Drag::Pan, ..))) {
                                a.drag = None;
                            }
                            cx.notify();
                        }
                    })
                    .detach();
                    let mut ed = Editor {
                        ui: Studio::default(),
                        focus,
                        s: State {
                            doc: demo(),
                            i: 0,
                            sel: vec![],
                        },
                        undo: vec![],
                        redo: vec![],
                        drag: None,
                        zoom: 1.,
                        pan: [0.; 2],
                        layers: false,
                        hide: false,
                        play: false,
                        path: None,
                        status: "".into(),
                        editing: false,

                        cursor: 0,
                    };
                    if let Some(p) = take_pending_open() {
                        ed.load_file(p);
                    }
                    ed
                });
                if std::env::var_os("DECK_SMOKE_TEST").is_some() {
                    run_smoke_test(editor.clone(), w, cx);
                }
                editor
            },
        )
        .unwrap();
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}
