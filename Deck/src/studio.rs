use super::*;

use std::{
    collections::HashSet,
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::Path,
    time::{Instant, SystemTime},
};
#[derive(Clone, Debug)]
pub struct DiskStamp {
    pub hash: u64,
    pub len: u64,
    pub modified: Option<SystemTime>,
}
impl PartialEq for DiskStamp {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && self.len == other.len
    }
}
impl Eq for DiskStamp {}
impl DiskStamp {
    pub fn read(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let modified = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        Some(Self {
            hash: h.finish(),
            len: bytes.len() as u64,
            modified,
        })
    }
}
pub fn same_path(a: &Path, b: &Path) -> bool {
    let ca = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let cb = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    ca == cb
}
pub fn diff_summary(current: &Deck, disk: &Deck) -> Vec<String> {
    let mut lines = vec![];
    if current.slides.len() != disk.slides.len() {
        lines.push(format!(
            "Slide count: current {} · disk {}",
            current.slides.len(),
            disk.slides.len()
        ));
    }
    if current.preset != disk.preset {
        lines.push(format!(
            "Theme preset: current {} · disk {}",
            PALETTES.get(current.preset).map_or("Custom", |p| p.0),
            PALETTES.get(disk.preset).map_or("Custom", |p| p.0)
        ));
    }
    if current.grid != disk.grid {
        lines.push("Layout grid changed".to_owned());
    }
    let common = current.slides.len().min(disk.slides.len());
    let mut changed_slides = 0usize;
    for i in 0..common {
        let a = &current.slides[i];
        let b = &disk.slides[i];
        if a != b {
            changed_slides += 1;
            if lines.len() < 4 {
                lines.push(format!(
                    "Slide {}: changed (current {} layers, disk {} layers)",
                    i + 1,
                    a.nodes.len(),
                    b.nodes.len()
                ));
            }
        }
    }
    let shown_changed = lines
        .iter()
        .filter(|l| l.starts_with("Slide ") && l.contains("changed"))
        .count();
    if changed_slides > shown_changed {
        lines.push(format!(
            "+ {} more changed slides",
            changed_slides - shown_changed
        ));
    }
    if lines.is_empty() {
        lines.push("File formatting or metadata changed on disk.".into());
    }
    lines
}
pub struct SaveConflict {
    pub path: PathBuf,
    pub disk_modified: Option<SystemTime>,
    pub lines: Vec<String>,
}
pub struct UnsavedIssue {
    pub suspended: Option<usize>,
    pub title: String,
    pub reason: String,
}
#[derive(Clone)]
pub struct LayerClipboard {
    pub token: String,
    pub source_doc: Id,
    pub source_slide: usize,
    pub paste_step: usize,
    pub nodes: Vec<Node>,
    pub root_ids: Vec<Id>,
    pub bounds: [f32; 4],
}
pub fn extract_clipboard(
    slide: &Slide,
    sel: &[Id],
    doc_id: Id,
    slide_idx: usize,
) -> Option<LayerClipboard> {
    let sel_set: HashSet<Id> = sel.iter().copied().collect();
    // Only keep top-most selected roots (drop nodes whose ancestor is also selected).
    let root_ids: Vec<Id> = slide
        .nodes
        .iter()
        .filter(|n| sel_set.contains(&n.id))
        .filter(|n| {
            let mut p = n.parent;
            while let Some(pid) = p {
                if sel_set.contains(&pid) {
                    return false;
                }
                p = slide.get(pid).parent;
            }
            true
        })
        .map(|n| n.id)
        .collect();
    if root_ids.is_empty() {
        return None;
    }
    let all: HashSet<Id> = slide.descendants(&root_ids).into_iter().collect();
    let mut nodes: Vec<Node> = slide
        .nodes
        .iter()
        .filter(|n| all.contains(&n.id))
        .cloned()
        .collect();
    // Clipboard roots use slide coordinates, descendants keep their local coordinates.
    for node in &mut nodes {
        if root_ids.contains(&node.id) {
            node.rect = slide.world(node);
        }
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &id in &root_ids {
        let vb = slide.visible_bounds(slide.get(id));
        min_x = min_x.min(vb[0]);
        min_y = min_y.min(vb[1]);
        max_x = max_x.max(vb[0] + vb[2]);
        max_y = max_y.max(vb[1] + vb[3]);
    }
    let token = format!("deck-studio-layers:{}", Id::new_v4());
    Some(LayerClipboard {
        token,
        source_doc: doc_id,
        source_slide: slide_idx,
        paste_step: 0,
        nodes,
        root_ids,
        bounds: [
            min_x,
            min_y,
            (max_x - min_x).max(1.),
            (max_y - min_y).max(1.),
        ],
    })
}
pub fn paste_into_slide(
    slide: &mut Slide,
    clip: &mut LayerClipboard,
    at_world: Option<[f32; 2]>,
    same_slide: bool,
    parent: Option<Id>,
) -> Vec<Id> {
    let mut cloned = clip.nodes.clone();
    let root_set: HashSet<Id> = clip.root_ids.iter().copied().collect();
    let old_to_new: std::collections::HashMap<Id, Id> =
        cloned.iter().map(|n| (n.id, Id::new_v4())).collect();
    let frame = parent.map(|id| slide.get(id));
    let content = frame.map_or_else(|| slide.content(), |n| slide.world(n));
    let [bx, by, bw, bh] = clip.bounds;
    let (dx, dy) = if let Some([wx, wy]) = at_world {
        (wx - (bx + bw * 0.5), wy - (by + bh * 0.5))
    } else if frame.is_some() {
        (content[0] - bx, content[1] - by)
    } else if same_slide {
        clip.paste_step += 1;
        let offset = 24. * clip.paste_step as f32;
        (offset, offset)
    } else {
        (0., 0.)
    };
    let mut new_roots = vec![];
    for n in &mut cloned {
        let old_id = n.id;
        n.id = old_to_new[&old_id];
        n.origin = None;
        if root_set.contains(&old_id) {
            n.parent = parent;
            n.rect[0] += dx - content[0];
            n.rect[1] += dy - content[1];
            for (axis, mode) in n.modes.iter_mut().enumerate() {
                if *mode == Mode::Fill && frame.is_none_or(|p| p.modes[axis] == Mode::Hug) {
                    *mode = Mode::Fixed;
                }
            }
            new_roots.push(n.id);
        } else {
            n.parent = n.parent.map(|p| old_to_new[&p]);
        }
    }
    let at = if let Some(id) = parent {
        let branch = slide.descendants(&[id]);
        slide
            .nodes
            .iter()
            .rposition(|n| branch.contains(&n.id))
            .unwrap()
            + 1
    } else {
        slide.nodes.len()
    };
    slide.nodes.splice(at..at, cloned);
    new_roots
}
pub struct SuspendedDoc {
    pub state: State,
    pub path: Option<PathBuf>,
    pub disk_stamp: Option<DiskStamp>,
    pub draft_id: Id,
    pub draft_name: Option<String>,
    pub dirty: bool,
    pub draft_failed: bool,
    pub draft_error: Option<String>,
    pub draft_pending: bool,
}
impl SuspendedDoc {
    pub fn title(&self, fallback_idx: usize) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .or_else(|| self.draft_name.clone())
            .or_else(|| self.state.doc.title())
            .unwrap_or_else(|| format!("Untitled {}", fallback_idx + 1))
    }
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub recent: Vec<PathBuf>,
    pub solid: bool,
    pub direct: bool,
    pub sticky: bool,
    pub reduce: bool,
    pub no_snap: bool,
    pub no_wrap: bool,
}
impl Prefs {
    fn path() -> PathBuf {
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
            .join("Library/Application Support/Deck Studio/preferences.json")
    }
    pub fn store(&self) -> std::io::Result<()> {
        let path = Self::path();
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(path, serde_json::to_vec(self)?)
    }
}
pub struct Studio {
    pub agent: Option<crate::mcp::Session>,
    pub agent_message: String,
    pub camera: Option<motion::Camera>,
    pub tab: motion::TabSlide,
    pub drop_count: usize,
    pub crop: Option<framing::Session>,
    pub pictures: crate::view::Pictures,
    pub layouts: Vec<Option<u64>>,
    pub slide_scroll: UniformListScrollHandle,
    pub last_thumb: Option<usize>,
    pub photos: Option<photos::Browser>,
    pub photo_tool: Option<photos::Photo>,
    pub edge_cursor: Option<CursorStyle>,
    pub hot_grip: Option<spacing::Grip>,
    pub drop_preview: bool,
    pub typing: typekit::Typing,
    pub font_role: Option<StyleRole>,
    pub grid_scroll: ScrollHandle,
    pub last_grid: Option<(usize, usize)>,
    pub recovery: recovery::Recovery,
    pub snap_lines: snap::Guides,
    pub wrap_offset: f32,
    pub tree: crate::layers::Tree,
    pub pending: Option<blocks::Draft>,
    pub draft: Option<crate::blocks::Draft>,
    pub words: Option<Instant>,

    pub palette: Option<crate::palette::Palette>,
    pub finder: Option<pro::Finder>,
    pub appearance: Option<pro::Appearance>,
    pub columns: bool,
    pub guides: bool,
    pub slide_sides: bool,
    pub preview: Option<Instant>,
    pub search: String,
    pub searching: bool,
    pub category: usize,
    pub palettes_open: bool,
    pub pref_error: bool,
    pub hue: f32,
    pub tool: Option<Kind>,
    pub hand: bool,
    pub space_pan: bool,
    pub exporting: bool,
    pub zoom_menu: bool,
    pub home: bool,
    pub settings: bool,
    pub prefs: Prefs,
    pub picker: bool,
    pub end: bool,
    pub library: Option<library::Browser>,
    pub chosen_icon: usize,
    pub slide_focus: bool,
    pub deleted_slides: Option<(usize, Instant)>,
    pub entry: Option<inspector_input::Entry>,
    pub fields: std::cell::RefCell<Vec<(usize, f32)>>,
    pub field_bounds:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, Bounds<Pixels>>>>,
    pub inspector_scroll: ScrollHandle,
    pub inspect_kind: Option<(Kind, bool)>,
    pub align_parent: bool,
    pub menu: Option<(f32, f32)>,
    pub folded: HashSet<Id>,
    pub marquee: Option<[f32; 4]>,
    pub anim: Option<motion::Flight>,
    pub queued: bool,

    pub disk_stamp: Option<DiskStamp>,
    pub conflict: Option<SaveConflict>,
    pub validation_error: Option<ValidationError>,
    pub quit_guard: Option<Vec<UnsavedIssue>>,
    pub suspended: Vec<SuspendedDoc>,
    pub clipboard: Option<LayerClipboard>,
    pub slide_sel: Vec<usize>,
    pub slide_bounds:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, Bounds<Pixels>>>>,
    pub slide_drop: Option<usize>,
    pub slide_menu: Option<(f32, f32, usize)>,
    pub slide_grid: bool,
    pub drop_notice: Option<String>,
    pub was_fullscreen: bool,
    pub blackout: Option<bool>,
    pub jump_buf: String,
    pub present_hud: Option<Instant>,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            agent: None,
            agent_message: String::new(),
            camera: None,
            tab: Default::default(),
            photos: None,
            photo_tool: None,
            edge_cursor: None,
            hot_grip: None,
            drop_preview: false,
            typing: Default::default(),
            font_role: None,
            grid_scroll: Default::default(),
            last_grid: None,
            recovery: Default::default(),
            snap_lines: [None; 2],
            wrap_offset: 0.,
            tree: Default::default(),
            pending: None,
            draft: None,
            words: None,
            palette: None,
            finder: None,
            appearance: None,
            columns: false,
            guides: true,
            slide_sides: false,
            preview: None,
            search: String::new(),
            searching: false,
            category: 0,
            palettes_open: false,
            pref_error: false,
            hue: 0.,
            tool: None,
            hand: false,
            space_pan: false,
            exporting: false,
            zoom_menu: false,
            home: true,
            settings: false,
            prefs: std::fs::read(Prefs::path())
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            picker: false,
            end: false,
            library: None,
            chosen_icon: 0,
            slide_focus: false,
            deleted_slides: None,
            entry: None,
            fields: Default::default(),
            field_bounds: Default::default(),
            inspector_scroll: Default::default(),
            inspect_kind: None,
            align_parent: false,
            menu: None,
            folded: Default::default(),
            marquee: None,
            anim: None,
            queued: false,
            drop_count: 0,
            crop: None,
            pictures: Default::default(),
            slide_scroll: Default::default(),
            last_thumb: None,
            layouts: vec![],

            disk_stamp: None,
            conflict: None,
            validation_error: None,
            quit_guard: None,
            suspended: vec![],
            clipboard: None,
            slide_sel: vec![0],
            slide_bounds: Default::default(),
            slide_drop: None,
            slide_menu: None,
            slide_grid: false,
            drop_notice: None,
            was_fullscreen: false,
            blackout: None,
            jump_buf: String::new(),
            present_hud: None,
        }
    }
}
impl Studio {
    pub fn remember(&mut self, p: PathBuf) {
        let a = &mut self.prefs.recent;
        a.retain(|v| v != &p);
        a.insert(0, p);
        self.pref_error = self.prefs.store().is_err()
    }
}
impl State {
    pub fn paint_mut(&mut self) -> (&mut u32, &mut PaintStyle) {
        if let Some(id) = self.sel.last().copied() {
            let n = self
                .slide_mut()
                .nodes
                .iter_mut()
                .find(|n| n.id == id)
                .unwrap();
            (&mut n.color, &mut n.fill)
        } else {
            let s = self.slide_mut();
            (&mut s.bg, &mut s.fill)
        }
    }
    pub fn paint(&self) -> (u32, &PaintStyle) {
        self.selected()
            .map_or((self.slide().bg, &self.slide().fill), |n| {
                (n.color, &n.fill)
            })
    }
    pub fn color(&mut self, v: u32, end: bool) {
        if let Some(n) = self.node().filter(|n| n.kind == Kind::Text) {
            for span in &mut n.spans {
                span.color = None
            }
            if n.role.is_some() {
                n.role_overrides |= 8;
            }
        }
        let (c, f) = self.paint_mut();
        f.credit = None;
        f.image = None;
        f.placement = Default::default();
        if end && f.end.is_some() {
            f.end = Some(v)
        } else {
            *c = v
        }
    }
    pub fn adjust(&mut self, i: usize, v: f32, end: bool) {
        if (20..=24).contains(&i) {
            self.slide_mut().set_padding(i - 20, v);
            return;
        }
        if i == 25 {
            self.slide_mut().duration = (v / 1000.).clamp(0.1, 5.);
            return;
        }
        if i == 29 {
            let ids = self.sel.clone();
            for n in &mut self.slide_mut().nodes {
                if ids.contains(&n.id) {
                    n.opacity = v.clamp(0., 100.) / 100.
                }
            }
            return;
        }
        if i == 31 {
            if let Some(n) = self.node() {
                n.rotation = edges::angle(v)
            }
            return;
        }
        if i == 30 {
            if let Some(n) = self.node() {
                n.columns = v.round().clamp(1., 24.) as u8
            }
            return;
        }
        if i == 28 {
            if let Some(n) = self.node() {
                n.line_pct = v.clamp(80., 250.) as u16
            }
            return;
        }
        if i == 27 {
            if let Some(n) = self.node() {
                n.highlight = (v as usize).min(n.text.lines().count())
            }
            return;
        }
        if i == 26 {
            if let Some(n) = self.node() {
                n.stroke = v.clamp(1., 64.)
            }
            return;
        }
        if i == 12 {
            self.paint_mut().1.angle = v.rem_euclid(360.)
        } else if i == 16 {
            self.color(v as u32, end)
        } else if i >= 13 {
            let (c, f) = self.paint();
            let c = if end { f.end.unwrap_or(c) } else { c };
            let shift = (15 - i) * 8;
            self.color(
                (c & !(255 << shift)) | ((v.clamp(0., 255.) as u32) << shift),
                end,
            )
        } else if let Some(n) = self.node() {
            if i == 7 && n.kind == Kind::Text && n.role.is_some() {
                n.role_overrides |= 2;
            }
            n.set_value(i, v)
        }
    }
}
impl Editor {
    pub fn doc_title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .or_else(|| self.ui.recovery.name.clone())
            .or_else(|| self.s.doc.title())
            .unwrap_or_else(|| "Untitled".into())
    }
    pub fn switch(&mut self, doc: Deck, p: Option<PathBuf>, stamp: Option<DiskStamp>) {
        if self.ui.recovery.dirty {
            self.flush_draft();
            self.ui.suspended.push(SuspendedDoc {
                state: self.s.clone(),
                path: self.path.clone(),
                disk_stamp: self.ui.disk_stamp.clone(),
                draft_id: self.ui.recovery.id,
                draft_name: self.ui.recovery.name.clone(),
                dirty: true,
                draft_failed: self.ui.recovery.failed,
                draft_error: self.ui.recovery.error.clone(),
                draft_pending: self.ui.recovery.pending.is_some() || self.ui.recovery.failed,
            })
        }
        self.ui.finder = None;
        self.ui.columns = false;
        self.ui.palette = None;
        self.ui.agent = None;
        self.ui.agent_message.clear();
        self.ui.recovery.reset();
        self.s = State {
            doc,
            i: 0,
            sel: vec![],
        };
        self.path = p.clone();
        self.ui.disk_stamp = stamp;
        self.ui.conflict = None;
        self.ui.validation_error = None;
        self.ui.quit_guard = None;
        if let Some(p) = p {
            self.ui.remember(p)
        }
        self.ui.home = false;
        self.ui.settings = false;
        self.ui.folded.clear();
        self.ui.layouts.clear();
        self.ui.tree = Default::default();
        self.ui.inspector_scroll = Default::default();
        self.ui.space_pan = false;
        self.ui.zoom_menu = false;
        self.ui.slide_scroll = Default::default();
        self.ui.last_thumb = None;
        self.ui.last_grid = None;
        self.ui.grid_scroll = Default::default();
        self.ui.font_role = None;
        self.ui.typing.menu = false;
        self.ui.entry = None;
        self.ui.preview = None;
        self.ui.slide_focus = false;
        self.ui.crop = None;
        self.ui.photo_tool = None;
        self.ui.photos = None;
        self.ui.hot_grip = None;
        self.ui.drop_preview = false;
        self.ui.drop_notice = None;
        self.ui.slide_sel = vec![0];
        self.ui.slide_drop = None;
        self.ui.slide_menu = None;
        self.ui.slide_grid = false;
        self.ui.anim = None;
        self.ui.picker = false;
        self.ui.end = false;
        self.status.clear();
        self.layers = false;
        self.hide = false;
        self.ui.deleted_slides = None;
        self.undo.clear();
        self.redo.clear();
        self.drag = None;
        self.editing = false;
        self.ui.camera = None;
        self.pan = [0.; 2];
        self.zoom = 1.;
    }
    pub fn restore_suspended(&mut self, i: usize) {
        if i >= self.ui.suspended.len() {
            return;
        }
        let entry = self.ui.suspended.remove(i);
        self.switch(
            entry.state.doc.clone(),
            entry.path.clone(),
            entry.disk_stamp.clone(),
        );
        self.s = entry.state;
        self.ui.slide_sel = vec![self.s.i];
        self.ui.recovery.id = entry.draft_id;
        self.ui.recovery.name = entry.draft_name;
        self.ui.recovery.dirty = entry.dirty;
        self.ui.recovery.failed = entry.draft_failed;
        self.ui.recovery.error = entry.draft_error;
        self.ui.recovery.pending = (entry.draft_pending || entry.draft_failed).then(Instant::now);
        self.status = if self.ui.recovery.failed {
            "Draft save failed".into()
        } else if self.ui.recovery.dirty {
            "Edited".into()
        } else {
            String::new()
        };
    }
    pub fn load_file(&mut self, p: PathBuf) {
        if self.path.as_ref().is_some_and(|cur| same_path(cur, &p)) {
            self.ui.home = false;
            self.ui.settings = false;
            let disk = DiskStamp::read(&p);
            if !self.ui.recovery.dirty {
                if disk != self.ui.disk_stamp
                    && let Ok(doc) = Deck::load(&p)
                {
                    let keep_i = self.s.i.min(doc.slides.len().saturating_sub(1));
                    self.switch(doc, Some(p), disk);
                    self.s.i = keep_i;
                    self.ui.slide_sel = vec![keep_i];
                }
            } else if disk != self.ui.disk_stamp {
                self.status = "File changed on disk".into();
            }
            return;
        }
        if let Some(i) = self
            .ui
            .suspended
            .iter()
            .position(|d| d.path.as_ref().is_some_and(|cur| same_path(cur, &p)))
        {
            self.restore_suspended(i);
            return;
        }
        match Deck::load(&p) {
            Ok(doc) => {
                let stamp = DiskStamp::read(&p);
                self.switch(doc, Some(p), stamp);
            }
            Err(e) => self.status = e,
        }
    }
    pub fn active_slides(&self) -> Vec<usize> {
        let len = self.s.doc.slides.len();
        let mut out: Vec<usize> = self
            .ui
            .slide_sel
            .iter()
            .copied()
            .filter(|&i| i < len)
            .collect();
        out.sort_unstable();
        out.dedup();
        if out.is_empty() && len > 0 {
            out.push(self.s.i.min(len - 1));
        }
        out
    }
    pub fn slide_pointer(&mut self, i: usize, e: &MouseDownEvent, w: &mut Window, cx: &mut Cx) {
        let context = e.button == MouseButton::Right;
        let extend = !context && (e.modifiers.shift || e.modifiers.platform);
        // Run the same cleanup as a keyboard command before changing the active slide.
        self.run(Cmd::FocusSlide, w, cx);
        self.select_slide_click(
            i,
            !context && e.modifiers.shift,
            !context && e.modifiers.platform,
        );
        if context {
            self.ui.slide_menu = Some((e.position.x.into(), e.position.y.into(), i));
        } else if self.ui.slide_grid && e.click_count >= 2 {
            self.ui.slide_sel = vec![i];
            self.run(Cmd::ToggleSlideGrid, w, cx);
        } else {
            self.drag = Some((
                Drag::Slide(!extend),
                e.position.x.into(),
                e.position.y.into(),
                self.s.clone(),
            ));
        }
        cx.notify();
    }
    pub fn select_slide_click(&mut self, i: usize, shift: bool, platform: bool) {
        let len = self.s.doc.slides.len();
        if i >= len {
            return;
        }
        self.ui.slide_menu = None;
        if shift {
            let anchor = self.s.i.min(len - 1);
            let (lo, hi) = (anchor.min(i), anchor.max(i));
            self.ui.slide_sel = (lo..=hi).collect();
        } else if platform {
            let mut cur = self.active_slides();
            if let Some(pos) = cur.iter().position(|&v| v == i) {
                if cur.len() > 1 {
                    cur.remove(pos);
                }
            } else {
                cur.push(i);
                cur.sort_unstable();
            }
            self.ui.slide_sel = cur;
        } else if !self.ui.slide_sel.contains(&i) {
            self.ui.slide_sel = vec![i];
        }
        self.s.i = if self.ui.slide_sel.contains(&i) {
            i
        } else {
            self.ui.slide_sel.last().copied().unwrap_or(i)
        };
        self.s.sel.clear();
        self.ui.slide_focus = true;
    }
    pub fn locate_slide_drop(&self, mx: f32, my: f32) -> Option<usize> {
        let map = self.ui.slide_bounds.borrow();
        let mut entries: Vec<(usize, Bounds<Pixels>)> = map
            .iter()
            .filter(|(i, _)| **i < self.s.doc.slides.len())
            .map(|(i, b)| (*i, *b))
            .collect();
        if entries.is_empty() {
            return None;
        }
        entries.sort_by_key(|(i, _)| *i);
        if !self.ui.slide_grid {
            for (idx, b) in &entries {
                let mid_y = f32::from(b.top()) + f32::from(b.size.height) * 0.5;
                if my < mid_y {
                    return Some(*idx);
                }
            }
            return entries.last().map(|(idx, _)| idx + 1);
        }
        // Grid view: pick closest card by vertical row band, then left/right half.
        let mut best: Option<(usize, f32, bool)> = None;
        for (idx, b) in &entries {
            let top = f32::from(b.top());
            let bottom = f32::from(b.bottom());
            let left = f32::from(b.left());
            let right = f32::from(b.right());
            let dy = if my < top {
                top - my
            } else if my > bottom {
                my - bottom
            } else {
                0.
            };
            let dx = if mx < left {
                left - mx
            } else if mx > right {
                mx - right
            } else {
                0.
            };
            let dist = dy * 10. + dx;
            let after = mx > (left + right) * 0.5;
            if best.is_none_or(|(_, d, _)| dist < d) {
                best = Some((*idx, dist, after));
            }
        }
        best.map(|(idx, _, after)| if after { idx + 1 } else { idx })
    }
    pub fn copy_selection(&mut self, cx: &mut Cx) -> bool {
        let Some(clip) =
            extract_clipboard(self.s.slide(), &self.s.sel, self.ui.recovery.id, self.s.i)
        else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(clip.token.clone()));
        self.ui.clipboard = Some(clip);
        true
    }
    pub fn paste_layers(&mut self, at_world: Option<[f32; 2]>, cx: &mut Cx) -> bool {
        let Some(token) = self.ui.clipboard.as_ref().map(|c| c.token.clone()) else {
            return false;
        };
        let sys_text = cx.read_from_clipboard().and_then(|v| v.text());
        if at_world.is_none() && sys_text.as_deref() != Some(token.as_str()) {
            return false;
        }
        let old = self.s.clone();
        let same_slide = self
            .ui
            .clipboard
            .as_ref()
            .is_some_and(|c| c.source_doc == self.ui.recovery.id && c.source_slide == self.s.i);
        let Some(clip) = self.ui.clipboard.as_mut() else {
            return false;
        };
        let parent = old.editable_frame();
        let new_roots = paste_into_slide(self.s.slide_mut(), clip, at_world, same_slide, parent);
        if new_roots.is_empty() {
            return false;
        }
        self.s.sel = new_roots;
        self.ui.slide_focus = false;
        self.record(old);
        true
    }
    pub fn down(&mut self, e: &MouseDownEvent, ox: f32, oy: f32, z: f32, cx: &mut Cx) {
        self.ui.camera = None;
        self.ui.preview = None;
        cx.notify();
        if self.ui.crop.is_none()
            && (e.button == MouseButton::Middle
                || (self.ui.space_pan || self.ui.hand) && e.button == MouseButton::Left)
        {
            self.drag = Some((
                Drag::Pan,
                f32::from(e.position.x) - self.pan[0],
                f32::from(e.position.y) - self.pan[1],
                self.s.clone(),
            ));
            return;
        }
        self.ui.slide_focus = false;
        self.ui.slide_sel = vec![self.s.i];
        self.ui.tree.hovered = None;
        self.ui.tree.picking = false;
        self.ui.typing.menu = false;
        if self.editing
            && e.button == MouseButton::Left
            && let Some(n) = self.s.selected()
        {
            let (x, y) = (
                (f32::from(e.position.x) - ox) / z,
                (f32::from(e.position.y) - oy) / z,
            );
            let [l, t, w, h] = self.s.slide().world(n);
            if x >= l - 3. && x <= l + w + 3. && y >= t && y <= t + h {
                self.text_click(x, y, e.click_count as usize, e.modifiers.shift);
                return;
            }
        }
        self.editing = false;
        self.ui.entry = None;
        self.ui.tree.rename = None;
        self.ui.words = None;
        self.ui.preview = None;
        self.ui.picker = false;
        self.ui.end = false;
        if self.ui.menu.take().is_some() && e.button == MouseButton::Left {
            return;
        }
        let mx = f32::from(e.position.x);
        let my = f32::from(e.position.y);
        let x = (mx - ox) / z;
        let y = (my - oy) / z;
        if self.crop_down(e, x, y, z, cx) {
            return;
        }
        let slide = self.s.slide();
        let old = self.s.clone();
        if e.button == MouseButton::Right {
            if let Some(id) = slide.hit(x, y) {
                if !slide.chain(id).iter().any(|id| self.s.sel.contains(id)) {
                    self.s.sel = vec![id]
                }
            } else {
                self.s.sel.clear()
            }
            self.ui.menu = Some((mx, my));
            return;
        }
        if let Some(k) = self.ui.tool {
            if !(0. ..=1280.).contains(&x) || !(0. ..=720.).contains(&y) {
                return;
            }
            let mut start = [None; 2];
            let [ax, ay] = if !self.ui.prefs.no_snap && !e.modifiers.alt && !matches!(k, Kind::Text)
            {
                snap::align(
                    self.ui.columns.then_some(old.doc.grid),
                    slide,
                    &[],
                    [&[x], &[y]],
                    z,
                    &mut start,
                )
            } else {
                [0.; 2]
            };
            let (mx, my, x, y) = (mx + ax * z, my + ay * z, x + ax, y + ay);
            let pal = PALETTES[old.doc.preset.min(11)].1;
            let mut n = Node::new(
                k,
                [x, y, 1., 1.],
                match k {
                    Kind::Text | Kind::Icon => {
                        if slide.bg == pal[1] {
                            pal[0]
                        } else {
                            pal[1]
                        }
                    }
                    Kind::Frame => 0,
                    _ => pal[2],
                },
            );
            if k == Kind::Icon {
                library::assign(&mut n, self.ui.chosen_icon)
            }
            if let Some(p) = slide.hit(x, y).and_then(|id| {
                slide
                    .chain(id)
                    .into_iter()
                    .rev()
                    .find(|i| slide.get(*i).kind == Kind::Frame)
            }) {
                let r = slide.world(slide.get(p));
                n.parent = Some(p);
                n.rect[0] -= r[0];
                n.rect[1] -= r[1]
            }
            if n.parent.is_none() {
                n.rect[0] -= slide.inset[0];
                n.rect[1] -= slide.inset[1];
            }
            if let Some(photo) = self.ui.photo_tool.as_ref().filter(|_| k == Kind::Rectangle) {
                n.fill = photo.paint();
                n.radius = 0.;
                n.label = photo.title();
            } else if let Some(d) = self.ui.pending.as_ref().filter(|d| d.node.kind == k) {
                let (parent, rect) = (n.parent, n.rect);
                n = d.node.clone();
                n.parent = parent;
                n.rect = rect;
            } else if k.block() {
                n.init_block()
            }
            let id = n.id;
            self.s.slide_mut().nodes.push(n);
            self.s.sel = vec![id];
            if self.ui.photo_tool.is_some() || k == Kind::Text || k.block() || !self.ui.prefs.sticky
            {
                self.ui.tool = None
            }
            self.drag = Some((Drag::Draw(id), mx, my, old));
            return;
        }
        if e.button == MouseButton::Left
            && let Some(grip) = self
                .s
                .grips(z)
                .into_iter()
                .find(|g| g.hit(mx - ox, my - oy))
        {
            self.drag = Some((Drag::Spacing(grip), mx, my, old));
            self.ui.hot_grip = None;
            return;
        }
        if let Some(n) = self.s.selected().filter(|n| !slide.blocked(n.id, true)) {
            if let Some(grip) = n.grip(slide.world(n), z, [mx - ox, my - oy]) {
                self.drag = Some((grip, mx, my, old));
                return;
            }
        }
        if let Some(hit) = slide.hit(x, y) {
            let id = slide.pick(
                hit,
                &self.s.sel,
                self.ui.prefs.direct || e.modifiers.platform,
                e.click_count >= 2,
            );
            if slide.get(id).kind.block() && e.click_count >= 2 {
                self.s.sel = vec![id];
                self.edit_block();
                return;
            }
            let edit = slide.get(id).kind == Kind::Text && e.click_count >= 2;
            if e.modifiers.shift {
                if self.s.sel.contains(&id) {
                    self.s.sel.retain(|v| *v != id)
                } else {
                    self.s.sel.push(id)
                }
            } else if !self.s.sel.contains(&id) || e.click_count >= 2 {
                self.s.sel = vec![id]
            }
            if edit && !e.modifiers.shift {
                self.begin_text();
                self.text_click(x, y, e.click_count as usize, false)
            } else {
                self.drag = Some((Drag::Move, mx, my, self.s.clone()))
            }
        } else {
            self.s.sel.clear();
            self.drag = Some((Drag::Marquee, mx, my, old))
        }
    }
    pub fn motion(&mut self, e: &MouseMoveEvent, z: f32, ox: f32, oy: f32, cx: &mut Cx) {
        if self.ui.crop.is_some() {
            if e.pressed_button == Some(MouseButton::Left) {
                self.crop_motion(e, z, cx)
            }
            return;
        }
        if e.pressed_button.is_none() {
            let hot = if self.editing
                || self.play
                || self.ui.home
                || self.ui.settings
                || self.ui.tool.is_some()
                || self.ui.space_pan
                || self.ui.hand
                || self.ui.photos.is_some()
                || self.ui.library.is_some()
                || self.ui.finder.is_some()
                || self.ui.palette.is_some()
            {
                None
            } else {
                self.s
                    .grips(z)
                    .into_iter()
                    .find(|g| g.hit(f32::from(e.position.x) - ox, f32::from(e.position.y) - oy))
            };
            let cursor = self
                .s
                .selected()
                .filter(|n| !self.s.slide().blocked(n.id, true))
                .and_then(|n| {
                    n.grip(
                        self.s.slide().world(n),
                        z,
                        [f32::from(e.position.x) - ox, f32::from(e.position.y) - oy],
                    )
                    .map(|g| edges::cursor(g, n.rotation))
                });
            if cursor != self.ui.edge_cursor {
                self.ui.edge_cursor = cursor;
                cx.notify()
            }
            if self.ui.hot_grip != hot {
                self.ui.hot_grip = hot;
                cx.notify()
            }
            return;
        }
        if self.editing && self.ui.typing.drag {
            self.cursor = self.text_hit(
                (f32::from(e.position.x) - ox) / z,
                (f32::from(e.position.y) - oy) / z,
            );
            cx.notify();
            return;
        }
        let Some((kind, sx, sy, old)) = &self.drag else {
            return;
        };
        let mx = f32::from(e.position.x);
        let my = f32::from(e.position.y);
        let mut dx = (mx - sx) / z;
        let mut dy = (my - sy) / z;
        let snapping = !self.ui.prefs.no_snap && !e.modifiers.alt;
        self.ui.snap_lines = [None; 2];
        cx.notify();
        match *kind {
            Drag::Spacing(g) => {
                if let Some(n) = self.s.node() {
                    n.padding = old.selected().unwrap().padding;
                    n.pad = old.selected().unwrap().pad;
                    g.apply(n, [dx, dy], e.modifiers.shift, e.modifiers.alt)
                }
            }
            Drag::Slide(_) => {
                self.ui.slide_drop = if (mx - sx).hypot(my - sy) > 4. {
                    self.locate_slide_drop(mx, my)
                } else {
                    None
                };
            }
            Drag::Layer(id) => {
                self.ui.tree.target = if (mx - sx).hypot(my - sy) > 4. {
                    self.ui.tree.locate(old.slide(), id, mx, my)
                } else {
                    None
                }
            }

            Drag::Spectrum(strip, h, s, v) => {
                self.spectrum(strip, (mx - sx) / 216., (my - sy) / 106., h, s, v)
            }
            Drag::Slider(i) => self
                .s
                .adjust(i, ((mx - sx) * 255. / 125.).round(), self.ui.end),
            Drag::Pan => self.pan = [mx - sx, my - sy],
            Drag::Scrub(i, v) => {
                let movement = mx - sx + self.ui.wrap_offset;
                if movement.abs() > 1. || self.ui.entry.is_none() {
                    if !self.ui.prefs.no_wrap && e.pressed_button == Some(MouseButton::Left) {
                        self.ui.wrap_offset += wrap::wrap_x()
                    }
                    self.ui.entry = None;
                    if (20..=24).contains(&i) {
                        *self.s.slide_mut() = old.slide().clone()
                    }
                    let delta = movement
                        * if e.modifiers.shift {
                            10.
                        } else if e.modifiers.alt {
                            0.1
                        } else {
                            1.
                        };
                    self.s
                        .adjust_from(old, i, v, self.ui.end, |base| Some(base + delta));
                }
            }
            Drag::Draw(id) => {
                if e.modifiers.shift && self.s.selected().is_some_and(|n| n.kind.linear()) {
                    let len = dx.hypot(dy);
                    let step = std::f32::consts::FRAC_PI_4;
                    let angle = (dy.atan2(dx) / step).round() * step;
                    dx = len * angle.cos();
                    dy = len * angle.sin()
                } else if e.modifiers.shift {
                    let m = dx.abs().max(dy.abs());
                    dx = m * dx.signum();
                    dy = m * dy.signum()
                }
                if snapping && !e.modifiers.shift {
                    let [a, b] = snap::align(
                        self.ui.columns.then_some(old.doc.grid),
                        old.slide(),
                        &[],
                        [&[(mx - ox) / z], &[(my - oy) / z]],
                        z,
                        &mut self.ui.snap_lines,
                    );
                    dx += a;
                    dy += b;
                }
                let n = self.s.selected().unwrap();
                let (a, b) = if let Some(p) = n.parent {
                    let r = old.slide().world(old.slide().get(p));
                    (r[0], r[1])
                } else {
                    (old.slide().inset[0], old.slide().inset[1])
                };
                if let Some(n) = self.s.node()
                    && n.id == id
                {
                    if n.kind == Kind::Text && dx.abs() * z > 5. {
                        n.modes[0] = model::Mode::Fixed
                    }
                    if n.kind.linear() {
                        n.flip = [dx < 0., dy < 0.]
                    }
                    n.rect = [
                        (sx - ox) / z + dx.min(0.) - a,
                        (sy - oy) / z + dy.min(0.) - b,
                        dx.abs().max(1.),
                        dy.abs().max(1.),
                    ]
                }
            }
            Drag::Rotate => {
                if let Some(n) = self.s.node() {
                    let original = old.slide().get(n.id);
                    let [x, y, w, h] = old.slide().world(original);
                    let (cx, cy) = (ox + (x + w / 2.) * z, oy + (y + h / 2.) * z);
                    let delta = ((my - cy).atan2(mx - cx) - (sy - cy).atan2(sx - cx)).to_degrees();
                    let v = original.rotation + delta;
                    n.rotation = edges::angle(if e.modifiers.shift {
                        (v / 15.).round() * 15.
                    } else {
                        v
                    });
                }
            }
            Drag::Size(i, j) => {
                if let Some(n) = self.s.node() {
                    let r = old.slide().get(n.id).rect;
                    n.modes = old.slide().get(n.id).modes;
                    let (mut x, mut y) = (dx, dy);
                    if snapping && !e.modifiers.shift && n.rotation == 0. {
                        let world = old.slide().world(old.slide().get(n.id));
                        let a = world[0] + if i > 0 { r[2] } else { 0. } + x;
                        let b = world[1] + if j > 0 { r[3] } else { 0. } + y;
                        let [u, v] = snap::align(
                            self.ui.columns.then_some(old.doc.grid),
                            old.slide(),
                            &[n.id],
                            [
                                if i == 0 {
                                    &[]
                                } else {
                                    std::slice::from_ref(&a)
                                },
                                if j == 0 {
                                    &[]
                                } else {
                                    std::slice::from_ref(&b)
                                },
                            ],
                            z,
                            &mut self.ui.snap_lines,
                        );
                        x += u;
                        y += v;
                    }
                    n.stretch(r, i, j, x, y, e.modifiers.shift);
                }
            }
            Drag::Move => {
                if let Some(n) = old.selected()
                    && old.sel.len() == 1
                {
                    let reset = self.ui.drop_preview;
                    self.ui.drop_preview = false;
                    if reset {
                        self.s = old.clone()
                    }
                    if !e.modifiers.alt && (dx.abs() + dy.abs()) * z > 5. && n.fill.image.is_some()
                    {
                        let mut preview = old.clone();
                        if preview.transfer_photo(
                            n.id,
                            [(sx - ox) / z, (sy - oy) / z],
                            [(mx - ox) / z, (my - oy) / z],
                        ) {
                            self.s = preview;
                            self.ui.drop_preview = true;
                            return;
                        }
                    }
                    let slide = self.s.slide_mut();
                    if (dx.abs() + dy.abs()) * z > 3. {
                        let (moved, notice) =
                            slide.move_in_layout_with_notice(n.id, (mx - ox) / z, (my - oy) / z);
                        if moved {
                            self.ui.drop_preview = true;
                            self.ui.drop_notice = notice;
                            return;
                        }
                    }
                    self.ui.drop_notice = None;
                    if n.parent
                        .is_some_and(|p| old.slide().get(p).flow != Flow::Free)
                    {
                        return;
                    }
                }
                if e.modifiers.shift {
                    if dx.abs() > dy.abs() {
                        dy = 0.
                    } else {
                        dx = 0.
                    }
                }
                let (mut x, mut y) = (dx.round(), dy.round());
                if snapping
                    && (dx.abs() + dy.abs()) * z > 1.
                    && let Some([xs, ys]) = snap::bounds(old.slide(), &old.sel)
                {
                    let xs = xs.map(|p| p + x);
                    let ys = ys.map(|p| p + y);
                    let [u, v] = snap::align(
                        self.ui.columns.then_some(old.doc.grid),
                        old.slide(),
                        &old.sel,
                        [
                            if e.modifiers.shift && dx == 0. {
                                &[]
                            } else {
                                &xs
                            },
                            if e.modifiers.shift && dy == 0. {
                                &[]
                            } else {
                                &ys
                            },
                        ],
                        z,
                        &mut self.ui.snap_lines,
                    );
                    x += u;
                    y += v;
                }
                let roots = old.slide().movable_roots(&old.sel);
                for n in &mut self.s.slide_mut().nodes {
                    if roots.contains(&n.id) {
                        let r = old.slide().get(n.id).rect;
                        n.rect[0] = r[0] + x;
                        n.rect[1] = r[1] + y
                    }
                }
            }
            Drag::Marquee => {
                let x = (mx.min(*sx) - ox) / z;
                let y = (my.min(*sy) - oy) / z;
                let mw = dx.abs();
                let mh = dy.abs();
                self.ui.marquee = Some([x, y, mw, mh]);
                self.s.sel = old
                    .slide()
                    .nodes
                    .iter()
                    .filter(|n| {
                        if n.parent.is_some() || n.hidden || n.locked {
                            return false;
                        }
                        let [bx, by, bw, bh] = old.slide().visible_bounds(n);
                        bx < x + mw && by < y + mh && bx + bw > x && by + bh > y
                    })
                    .map(|n| n.id)
                    .collect()
            }
        }
    }
    pub fn finish(&mut self, cx: &mut Cx) {
        if let Some(edit) = &mut self.ui.crop {
            edit.gesture = None;
            cx.notify();
            return;
        }
        self.ui.drop_preview = false;
        let commit_notice = self.ui.drop_notice.take();
        self.ui.hot_grip = None;
        self.ui.typing.drag = false;
        self.ui.marquee = None;
        self.ui.snap_lines = [None; 2];
        self.ui.wrap_offset = 0.;
        if let Some((kind, _, _, old)) = self.drag.take() {
            if let Drag::Slide(collapse) = kind {
                if let Some(slot) = self.ui.slide_drop.take() {
                    let active = self.active_slides();
                    let (new_i, new_sel) = self.s.doc.move_slides(&active, slot);
                    if old.doc != self.s.doc {
                        self.s.i = new_i;
                        self.ui.slide_sel = new_sel;
                        self.s.sel.clear();
                        self.ui.layouts.clear();
                        self.record(old);
                    }
                } else {
                    if collapse {
                        self.ui.slide_sel = vec![self.s.i];
                    }
                }
                cx.notify();
                return;
            }
            if let Drag::Layer(id) = kind
                && let Some(target) = self.ui.tree.target.take()
            {
                if let Some(notice) = self.s.slide_mut().drop_layer_with_notice(id, target) {
                    self.ui.folded.remove(&target.0);
                    self.s.sel = vec![id];
                    if let Some(msg) = notice {
                        self.status = msg;
                    }
                }
            }
            if let Some(msg) = commit_notice {
                self.status = msg;
            }
            let [_, _, width, height] = self.s.slide().content();
            if matches!(kind, Drag::Draw(_))
                && let Some(photo) = self.ui.photo_tool.take()
                && let Some(n) = self.s.node()
                && n.rect[2] < 4.
                && n.rect[3] < 4.
            {
                let ratio = photo.ratio;
                n.rect[2] = 480_f32.min(360. * ratio).min(width).min(height * ratio);
                n.rect[3] = n.rect[2] / ratio;
                if n.parent.is_none() {
                    n.rect[0] = n.rect[0].clamp(0., (width - n.rect[2]).max(0.));
                    n.rect[1] = n.rect[1].clamp(0., (height - n.rect[3]).max(0.));
                }
            }
            if matches!(kind, Drag::Draw(_))
                && let Some(n) = self.s.node()
                && n.kind.block()
                && (n.rect[2] < 5. && n.rect[3] < 5.)
            {
                n.rect[2] = 560_f32.min(width);
                n.rect[3] = 320_f32.min(height);
                if n.parent.is_none() {
                    n.rect[0] = n.rect[0].clamp(0., width - n.rect[2]);
                    n.rect[1] = n.rect[1].clamp(0., height - n.rect[3])
                }
            }
            if matches!(kind, Drag::Draw(_))
                && let Some(n) = self.s.node()
                && n.rect[2] < 3.
                && n.rect[3] < 3.
            {
                n.rect[2] = if n.kind == Kind::Icon { 72. } else { 160. };
                n.rect[3] = n.rect[2]
            }
            if matches!(kind, Drag::Draw(_)) {
                self.ui.pending = None;
                if self.s.selected().is_some_and(|n| n.kind == Kind::Text) {
                    self.begin_text()
                }
            }
            if old.doc != self.s.doc {
                self.record(old)
            }
            cx.notify()
        }
    }
}
#[cfg(test)]
mod safety_tests {
    use super::{
        DiskStamp, Id, Kind, Node, State, SuspendedDoc, demo, diff_summary, recovery, same_path,
    };
    #[test]
    fn disk_stamp_same_path_and_diff_summary() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("deck.deck");
        let d1 = demo();
        d1.save(&a).unwrap();
        let s1 = DiskStamp::read(&a).unwrap();
        let s1_again = DiskStamp::read(&a).unwrap();
        assert_eq!(s1, s1_again);
        assert!(same_path(&a, &dir.path().join(".").join("deck.deck")));

        let mut d2 = d1.clone();
        d2.slides[0].nodes[0].text = "Updated externally".into();
        d2.save(&a).unwrap();
        let s2 = DiskStamp::read(&a).unwrap();
        assert_ne!(s1, s2);

        let lines = diff_summary(&d1, &d2);
        assert!(lines.iter().any(|l| l.contains("Slide 1")));
    }
    #[test]
    fn suspended_doc_preserves_draft_error_across_flush() {
        let holder = tempfile::tempdir().unwrap();
        let blocker = holder.path().join("blocker");
        std::fs::write(&blocker, b"not a dir").unwrap();
        let r = recovery::Recovery::with_root(blocker.join("drafts"));
        let mut doc = SuspendedDoc {
            state: State {
                doc: demo(),
                i: 0,
                sel: vec![],
            },
            path: None,
            disk_stamp: None,
            draft_id: Id::new_v4(),
            draft_name: Some("Doc A".into()),
            dirty: true,
            draft_failed: false,
            draft_error: None,
            draft_pending: true,
        };
        assert!(!r.flush_suspended(&mut doc));
        assert!(doc.draft_failed);
        assert!(doc.draft_error.is_some());
        assert_eq!(doc.title(0), "Doc A");

        let good = tempfile::tempdir().unwrap();
        let r_ok = recovery::Recovery::with_root(good.path().to_path_buf());
        assert!(r_ok.flush_suspended(&mut doc));
        assert!(!doc.draft_failed);
        assert!(doc.draft_error.is_none());
        assert!(!doc.draft_pending);
    }
    #[test]
    fn marquee_matches_rotated_visible_bounds() {
        let mut s = demo().slides.remove(0);
        s.inset = [40., 20., 40., 20.];
        let mut r = Node::new(Kind::Rectangle, [100., 100., 300., 40.], 0);
        r.rotation = 90.;
        let rid = r.id;
        s.nodes = vec![r];
        let vb = s.visible_bounds(s.get(rid));
        // Probe near the top visible end of the 90°-rotated rect (above its unrotated box).
        let (mx, my, mw, mh) = (vb[0] + 5., vb[1] + 5., 10., 10.);
        assert!(vb[0] < mx + mw && vb[1] < my + mh && vb[0] + vb[2] > mx && vb[1] + vb[3] > my);
        let unrotated = s.world(s.get(rid));
        assert!(
            !(unrotated[0] < mx + mw
                && unrotated[1] < my + mh
                && unrotated[0] + unrotated[2] > mx
                && unrotated[1] + unrotated[3] > my)
        );
    }
    #[test]
    fn copy_paste_preserves_nested_subtree_and_remaps_ids() {
        use super::{Flow, Mode, extract_clipboard, paste_into_slide};
        let mut d = demo();
        let mut frame = Node::new(Kind::Frame, [100., 120., 400., 220.], 0);
        frame.flow = Flow::Row;
        let fid = frame.id;
        let mut title = Node::new(Kind::Text, [0., 0., 120., 32.], 0);
        title.parent = Some(fid);
        title.text = "Card Title".into();
        let mut photo = Node::new(Kind::Rectangle, [0., 0., 180., 120.], 0);
        photo.parent = Some(fid);
        photo.modes = [Mode::Fill, Mode::Fixed];
        photo.fill.image = Some(std::sync::Arc::new("AAAA".into()));
        let old_ids = [fid, title.id, photo.id];
        d.slides[0].nodes = vec![frame, title, photo];

        let doc_id = Id::new_v4();
        let mut clip = extract_clipboard(&d.slides[0], &[fid], doc_id, 0).unwrap();
        assert_eq!(clip.nodes.len(), 3);
        assert_eq!(clip.root_ids, vec![fid]);

        // Paste onto another slide
        let roots = paste_into_slide(&mut d.slides[2], &mut clip, None, false, None);
        assert_eq!(roots.len(), 1);
        let new_fid = roots[0];
        assert!(!old_ids.contains(&new_fid));
        let children: Vec<_> = d.slides[2]
            .nodes
            .iter()
            .filter(|n| n.parent == Some(new_fid))
            .collect();
        assert_eq!(children.len(), 2);
        assert!(children.iter().all(|c| !old_ids.contains(&c.id)));
        assert!(children.iter().any(|c| c.text == "Card Title"));
        assert!(children.iter().any(|c| c.fill.image.is_some()));
        d.validate().unwrap();

        // Paste centered at explicit world coordinate ("Paste here")
        let roots2 = paste_into_slide(&mut d.slides[2], &mut clip, Some([640., 360.]), false, None);
        let pasted = d.slides[2].get(roots2[0]);
        let [x, y, w, h] = d.slides[2].visible_bounds(pasted);
        assert!((x + w * 0.5 - 640.).abs() < 1e-2);
        assert!((y + h * 0.5 - 360.).abs() < 1e-2);
    }
}

#[cfg(test)]
mod paste_tests {
    use super::{Flow, Id, Kind, Mode, Node, demo, extract_clipboard, paste_into_slide};

    #[test]
    fn paste_into_selected_frame_preserves_compatible_fill_axes() {
        let mut d = demo();
        let mut child = Node::new(Kind::Frame, [10., 20., 80., 60.], 0);
        child.modes = [Mode::Fill; 2];
        let mut leaf = Node::new(Kind::Rectangle, [10., 20., 15., 25.], 0);
        leaf.parent = Some(child.id);
        let root = child.id;
        let old_leaf = leaf.id;
        d.slides[0].nodes = vec![child, leaf];
        let mut clip = extract_clipboard(&d.slides[0], &[root], Id::new_v4(), 0).unwrap();

        for flow in [Flow::Free, Flow::Row, Flow::Column, Flow::Grid] {
            let dst = &mut d.slides[1];
            dst.inset = [12.; 4];
            let mut parent = Node::new(Kind::Frame, [70., 95., 300., 200.], 0);
            parent.flow = flow;
            let expected = if flow == Flow::Free {
                [Mode::Fill; 2]
            } else {
                parent.modes[1] = Mode::Hug;
                [Mode::Fill, Mode::Fixed]
            };
            let target = parent.id;
            let sibling = Node::new(Kind::Rectangle, [120., 60., 10., 10.], 0);
            let sibling_id = sibling.id;
            dst.nodes = vec![parent, sibling];
            let pasted = paste_into_slide(dst, &mut clip, None, false, Some(target))[0];
            assert_ne!(pasted, root);
            assert_eq!(dst.get(pasted).modes, expected);
            assert_eq!(dst.get(pasted).parent, Some(target));
            assert_eq!(dst.nodes[2].parent, Some(pasted));
            assert_ne!(dst.nodes[2].id, old_leaf);
            assert_eq!(dst.nodes[3].id, sibling_id);
            dst.layout(|_| [10., 10.]);
            if flow == Flow::Free {
                assert_eq!(dst.world(dst.get(pasted)), [82., 107., 300., 200.]);
            }
        }
        d.validate().unwrap();
    }

    #[test]
    fn paste_retains_spacing_across_parents_and_slide_insets() {
        let mut d = demo();
        let f = Node::new(Kind::Frame, [100., 100., 300., 220.], 0);
        let mut a = Node::new(Kind::Rectangle, [20., 10., 40., 40.], 0);
        a.parent = Some(f.id);
        let b = Node::new(Kind::Rectangle, [320., 170., 40., 40.], 0);
        let ids = [a.id, b.id];
        d.slides[0].nodes = vec![f, a, b];
        d.slides[0].inset = [10.; 4];
        d.slides[1].inset = [30.; 4];
        let mut clip = extract_clipboard(&d.slides[0], &ids, Id::new_v4(), 0).unwrap();
        for at in [None, Some([640., 360.])] {
            let dst = &mut d.slides[1];
            let roots = paste_into_slide(dst, &mut clip, at, false, None);
            let a = dst.world(dst.get(roots[0]));
            let b = dst.world(dst.get(roots[1]));
            assert_eq!([b[0] - a[0], b[1] - a[1]], [200., 60.]);
            assert_eq!(
                [a[0], a[1]],
                if at.is_some() {
                    [520., 310.]
                } else {
                    [130., 120.]
                }
            );
        }
    }
}
