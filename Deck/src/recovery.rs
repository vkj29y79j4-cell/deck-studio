use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::Path,
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

#[derive(Serialize, Deserialize)]
struct Snapshot {
    #[serde(flatten)]
    doc: Deck,
    active_slide: usize,
    draft_name: String,
}
pub struct Entry {
    pub id: Id,
    pub name: String,
    pub count: usize,
    pub slide: usize,
    pub modified: SystemTime,
}
fn file(root: &Path, id: Id) -> PathBuf {
    root.join(format!("{id}.deck"))
}
fn write(root: &Path, id: Id, data: &Snapshot) -> Result<(), String> {
    data.doc.validate_detailed().map_err(|e| e.message)?;
    if data.active_slide >= data.doc.slides.len() {
        return Err("Invalid recovery slide".into());
    }
    let commit = || -> std::io::Result<()> {
        fs::create_dir_all(root)?;
        let mut f = tempfile::NamedTempFile::new_in(root)?;
        {
            let mut out = std::io::BufWriter::new(f.as_file_mut());
            crate::storage::write(
                &mut out,
                &data.doc,
                Some((data.active_slide, &data.draft_name)),
            )
            .map_err(std::io::Error::other)?;
            out.flush()?;
        }
        f.as_file().sync_all()?;
        f.persist(file(root, id))?;
        Ok(())
    };
    commit().map_err(|e| e.to_string())
}
fn load(path: &Path) -> Result<Snapshot, String> {
    let (doc, meta) = crate::storage::read(path)?;
    let (active_slide, draft_name) = meta.ok_or("Missing draft metadata")?;
    let s = Snapshot {
        doc,
        active_slide,
        draft_name,
    };
    if s.active_slide >= s.doc.slides.len() {
        return Err("Invalid recovery slide".into());
    }
    Ok(s)
}
fn scan(root: &Path) -> (Vec<Entry>, usize) {
    let mut list = vec![];
    let mut bad = 0;
    let Ok(items) = fs::read_dir(root) else {
        return (list, bad);
    };
    for e in items.flatten() {
        let path = e.path();
        if path.extension().and_then(|v| v.to_str()) != Some("deck") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|v| v.to_str())
            .and_then(|v| Id::parse_str(v).ok())
        else {
            continue;
        };
        if let Ok(s) = load(&path) {
            list.push(Entry {
                id,
                name: s.draft_name,
                slide: s.active_slide,
                count: s.doc.slides.len(),
                modified: e
                    .metadata()
                    .and_then(|v| v.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH),
            })
        } else {
            bad += 1
        }
    }
    list.sort_by_key(|e| std::cmp::Reverse(e.modified));
    (list, bad)
}
pub struct Recovery {
    root: PathBuf,
    pub id: Id,
    pub name: Option<String>,
    pub list: Vec<Entry>,
    pub damaged: usize,
    pub dirty: bool,
    pub failed: bool,
    pub error: Option<String>,
    pub pending: Option<Instant>,
    job: Option<JoinHandle<Result<(), String>>>,
}
impl Default for Recovery {
    fn default() -> Self {
        let root = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library/Application Support/Deck Studio/Drafts");
        Self::with_root(root)
    }
}
impl Deck {
    pub fn title(&self) -> Option<String> {
        self.slides
            .first()?
            .nodes
            .iter()
            .filter(|n| n.kind == Kind::Text && !n.hidden && !n.text.trim().is_empty())
            .max_by(|a, b| a.font.total_cmp(&b.font))
            .map(|n| {
                n.text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(50)
                    .collect()
            })
    }
}
impl Recovery {
    pub fn with_root(root: PathBuf) -> Self {
        let (list, damaged) = scan(&root);
        Self {
            root,
            id: Id::new_v4(),
            name: None,
            list,
            damaged,
            dirty: false,
            failed: false,
            error: None,
            pending: None,
            job: None,
        }
    }
    #[cfg(test)]
    pub fn set_root(&mut self, root: PathBuf) {
        self.root = root;
    }
    pub fn touch(&mut self) {
        self.dirty = true;
        self.pending.get_or_insert_with(Instant::now);
    }
    pub fn status(&self) -> &'static str {
        if self.failed {
            "Draft save failed"
        } else if self.pending.is_some() || self.job.is_some() {
            "Saving…"
        } else {
            "Draft saved"
        }
    }
    fn join(&mut self) {
        if let Some(job) = self.job.take() {
            match job.join() {
                Ok(Ok(())) => {
                    self.failed = false;
                    self.error = None;
                }
                Ok(Err(e)) => {
                    self.failed = true;
                    self.error = Some(e);
                    self.pending = Some(Instant::now());
                }
                Err(_) => {
                    self.failed = true;
                    self.error = Some("Draft writer failed".into());
                    self.pending = Some(Instant::now());
                }
            }
        }
    }
    pub fn reset(&mut self) {
        self.join();
        self.pending = None;
        self.dirty = false;
        self.failed = false;
        self.error = None;
        self.name = None;
        self.id = Id::new_v4();
    }
    pub fn remove_draft(&self, id: Id, saved_path: &Path) {
        if saved_path != file(&self.root, id) {
            let _ = fs::remove_file(file(&self.root, id));
        }
    }
    pub fn saved(&mut self, path: &Path) {
        self.join();
        if self.dirty {
            self.remove_draft(self.id, path);
        }
        self.reset()
    }
    fn snapshot(&self, s: &State, path: Option<&Path>) -> Snapshot {
        let name = path
            .and_then(|p| p.file_stem())
            .and_then(|v| v.to_str())
            .map(str::to_owned)
            .or_else(|| self.name.clone())
            .or_else(|| s.doc.title())
            .unwrap_or_else(|| "Untitled".into());
        Snapshot {
            doc: s.doc.clone(),
            active_slide: s.i,
            draft_name: name,
        }
    }
    pub fn flush(&mut self, s: &State, path: Option<&Path>) -> bool {
        self.join();
        if self.pending.is_some() || (self.dirty && self.failed) {
            match write(&self.root, self.id, &self.snapshot(s, path)) {
                Ok(()) => {
                    self.failed = false;
                    self.error = None;
                    self.pending = None;
                }
                Err(e) => {
                    self.failed = true;
                    self.error = Some(e);
                    self.pending = Some(Instant::now());
                }
            }
        }
        !self.failed
    }
    pub fn flush_suspended(&self, doc: &mut SuspendedDoc) -> bool {
        if !doc.dirty || (!doc.draft_pending && !doc.draft_failed) {
            return true;
        }
        let name = doc
            .path
            .as_deref()
            .and_then(|p| p.file_stem())
            .and_then(|v| v.to_str())
            .map(str::to_owned)
            .or_else(|| doc.draft_name.clone())
            .or_else(|| doc.state.doc.title())
            .unwrap_or_else(|| "Untitled".into());
        let snap = Snapshot {
            doc: doc.state.doc.clone(),
            active_slide: doc.state.i,
            draft_name: name,
        };
        match write(&self.root, doc.draft_id, &snap) {
            Ok(()) => {
                doc.draft_failed = false;
                doc.draft_error = None;
                doc.draft_pending = false;
                true
            }
            Err(e) => {
                doc.draft_failed = true;
                doc.draft_error = Some(e);
                doc.draft_pending = true;
                false
            }
        }
    }
}
impl Editor {
    pub fn flush_draft(&mut self) -> bool {
        let s = self.drag.as_ref().map_or(&self.s, |d| &d.3);
        self.ui.recovery.flush(s, self.path.as_deref())
    }
    pub fn flush_all_drafts(&mut self) -> Vec<UnsavedIssue> {
        self.flush_draft();
        let mut issues = vec![];
        if self.ui.recovery.dirty && self.ui.recovery.failed {
            issues.push(UnsavedIssue {
                suspended: None,
                title: self.doc_title(),
                reason: self
                    .ui
                    .recovery
                    .error
                    .clone()
                    .unwrap_or_else(|| "Draft save failed".into()),
            });
        }
        for (i, doc) in self.ui.suspended.iter_mut().enumerate() {
            if doc.dirty && !self.ui.recovery.flush_suspended(doc) {
                issues.push(UnsavedIssue {
                    suspended: Some(i),
                    title: doc.title(i),
                    reason: doc
                        .draft_error
                        .clone()
                        .unwrap_or_else(|| "Draft save failed".into()),
                });
            }
        }
        issues
    }
    pub fn recover(&mut self, i: usize) {
        let Some(e) = self.ui.recovery.list.get(i) else {
            return;
        };
        let id = e.id;
        match load(&file(&self.ui.recovery.root, id)) {
            Ok(data) => {
                self.switch(data.doc, None, None);
                self.s.i = data.active_slide;
                self.ui.recovery.list.remove(i);
                self.ui.recovery.id = id;
                self.ui.recovery.name = Some(data.draft_name);
                self.ui.recovery.dirty = true;
                self.status = "Edited".into();
            }
            Err(_) => self.status = "Could not open this draft".into(),
        }
    }
    pub fn watch(cx: &mut Cx) {
        cx.on_release(|a, _| {
            a.flush_all_drafts();
        })
        .detach();
        cx.on_app_quit(|a, _| {
            a.flush_all_drafts();
            async {}
        })
        .detach();
        cx.spawn(async move |weak, cx| {
            loop {
                Timer::after(Duration::from_millis(240)).await;
                if weak
                    .update(cx, |a, cx| {
                        if !a.play
                            && a.drag.is_none()
                            && a.ui.finder.is_none()
                            && a.ui.palette.is_none()
                            && a.ui.draft.is_none()
                            && a.ui.conflict.is_none()
                            && a.ui.quit_guard.is_none()
                            && a.ui.pending.is_none()
                            && let Some(path) = crate::take_pending_open()
                        {
                            a.load_file(path);
                            cx.activate(true);
                            cx.notify();
                        }
                        if a.editing && a.range().is_empty() {
                            let t = &mut a.ui.typing;
                            let visible = t
                                .blink_start
                                .is_none_or(|v| v.elapsed().as_millis() / 520 % 2 == 0);
                            if t.blink != visible {
                                t.blink = visible;
                                cx.notify()
                            }
                        }
                        let r = &mut a.ui.recovery;
                        if r.job.as_ref().is_some_and(|j| j.is_finished()) {
                            r.join();
                            cx.notify()
                        }
                        if r.job.is_none()
                            && a.drag.is_none()
                            && r.pending.is_some_and(|start| {
                                start.elapsed()
                                    >= Duration::from_millis(if r.failed { 5000 } else { 600 })
                            })
                        {
                            let snap = r.snapshot(&a.s, a.path.as_deref());
                            let (root, id) = (r.root.clone(), r.id);
                            r.pending = None;
                            r.job = Some(std::thread::spawn(move || write(&root, id, &snap)));
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach()
    }
}
#[cfg(test)]
mod tests {
    use super::{Deck, Id, Recovery, Snapshot, State, demo, file, fs, load, scan, write};
    #[test]
    fn restart_from_atomic_snapshot() {
        let folder = tempfile::tempdir().unwrap();
        let id = Id::new_v4();
        let mut s = Snapshot {
            doc: demo(),
            active_slide: 1,
            draft_name: "Пример".into(),
        };
        write(folder.path(), id, &s).unwrap();
        s.doc.slides[1].nodes[0].text = "Unsaved edits".into();
        let image = std::sync::Arc::new("shared-image-test".to_string());
        s.doc.slides[0].fill.image = Some(image.clone());
        s.doc.slides[1].fill.image = Some(image);
        write(folder.path(), id, &s).unwrap();
        fs::write(file(folder.path(), Id::new_v4()), b"{").unwrap();
        let (list, bad) = scan(folder.path());
        assert_eq!((list.len(), bad, list[0].slide), (1, 1, 1));
        assert_eq!(Deck::load(&file(folder.path(), id)).unwrap(), s.doc);
        assert_eq!(load(&file(folder.path(), id)).unwrap().doc, s.doc);
    }
    #[test]
    fn write_rejects_invalid_doc_and_preserves_existing_draft() {
        let folder = tempfile::tempdir().unwrap();
        let id = Id::new_v4();
        let valid = Snapshot {
            doc: demo(),
            active_slide: 0,
            draft_name: "Valid".into(),
        };
        write(folder.path(), id, &valid).unwrap();

        let mut broken = Snapshot {
            doc: valid.doc.clone(),
            active_slide: 0,
            draft_name: "Broken".into(),
        };
        broken.doc.slides[0].nodes[0].rect[0] = 1_100_673.;
        assert!(write(folder.path(), id, &broken).is_err());
        assert_eq!(load(&file(folder.path(), id)).unwrap().doc, valid.doc);
    }
    #[test]
    fn flush_tracks_error_when_root_unwritable_and_recovers() {
        let holder = tempfile::tempdir().unwrap();
        let blocker = holder.path().join("blocked");
        fs::write(&blocker, b"file").unwrap();
        let state = State {
            doc: demo(),
            i: 0,
            sel: vec![],
        };
        let mut r = Recovery::with_root(blocker.join("drafts"));
        r.touch();
        assert!(!r.flush(&state, None));
        assert!(r.failed);
        assert!(r.error.is_some());

        let good = tempfile::tempdir().unwrap();
        r.set_root(good.path().to_path_buf());
        assert!(r.flush(&state, None));
        assert!(!r.failed);
        assert!(r.error.is_none());
        assert!(load(&file(good.path(), r.id)).is_ok());
    }
}
