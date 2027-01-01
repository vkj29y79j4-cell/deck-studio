mod document;
mod protocol;
use crate::{Cx, Editor, export, model::*, pptx, pro, view};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use document::{Call, Format};
use gpui::Window;
pub use protocol::serve;
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{BufReader, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
type Job = Box<dyn FnOnce() -> Result<V> + Send>;
type Reply = std::result::Result<V, String>;
struct Request {
    call: Call,
    reply: mpsc::Sender<Result<Job>>,
}
const OFFLINE: &str =
    "Open a deck and choose Read only or Share this deck in Settings → Agentic Core.";
fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("Missing home directory")?,
    ))
}
fn socket() -> Result<PathBuf> {
    Ok(home()?.join("Library/Caches/DeckStudio/mcp.sock"))
}
fn forward(v: V) -> Reply {
    let mut stream = UnixStream::connect(socket().map_err(|e| e.to_string())?)
        .map_err(|_| OFFLINE.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(180)))
        .map_err(|e| e.to_string())?;
    let mut frame = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
    frame.push(b'\n');
    stream.write_all(&frame).map_err(|e| e.to_string())?;
    serde_json::from_reader::<_, Reply>(stream.take(32 * 1024 * 1024))
        .map_err(|_| "Deck Studio closed the connection".to_string())?
}
fn dispatch(stream: &mut UnixStream, tx: &async_channel::Sender<Request>) -> Result<V> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let line = protocol::frame(&mut BufReader::new(stream))?.context("Disconnected")?;
    let call = serde_json::from_slice(&line)?;
    let (reply, rx) = mpsc::channel();
    tx.try_send(Request { call, reply })
        .map_err(|_| anyhow::anyhow!("Session closed"))?;
    let job = rx.recv().context("Session ended")??;
    job()
}
pub struct Session {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    id: Id,
    revision: Id,
    snapshot: Option<Deck>,
    pub calls: usize,
    pub read_only: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = UnixStream::connect(&self.path);
        let _ = fs::remove_file(&self.path);
    }
}
pub fn start(w: &Window, cx: &mut Cx, read_only: bool) -> Result<Session> {
    let path = socket()?;
    let dir = path.parent().context("Invalid socket path")?;
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(dir)?;
    let meta = fs::symlink_metadata(dir)?;
    ensure!(
        meta.is_dir() && meta.permissions().mode() & 0o077 == 0,
        "MCP needs a private cache directory"
    );
    if let Ok(meta) = path.symlink_metadata() {
        ensure!(meta.file_type().is_socket(), "Socket path is occupied");
        match UnixStream::connect(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => fs::remove_file(&path)?,
            _ => bail!("A different Deck Studio window is sharing a deck"),
        }
    }
    let listener = UnixListener::bind(&path)?;
    let stop = Arc::new(AtomicBool::new(false));
    let id = Id::new_v4();
    let session = Session {
        path,
        stop: stop.clone(),
        id,
        revision: Id::new_v4(),
        snapshot: None,
        calls: 0,
        read_only,
    };
    let (tx, rx) = async_channel::bounded::<Request>(1);
    std::thread::Builder::new()
        .name("Deck MCP".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let Ok(mut stream) = incoming else { break };
                let response: Reply = dispatch(&mut stream, &tx).map_err(|e| e.to_string());
                let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
                let _ = stream.write_all(&serde_json::to_vec(&response).unwrap_or_default());
            }
        })?;
    cx.spawn_in(w, async move |weak, cx| {
        while let Ok(req) = rx.recv().await {
            let result = weak.update_in(cx, |editor, w, cx| {
                ensure!(
                    editor.ui.agent.as_ref().is_some_and(|s| s.id == id),
                    "Session ended"
                );
                let result = editor.agent_request(req.call, w);
                cx.notify();
                result
            });
            let _ = req.reply.send(result.and_then(|v| v));
        }
    })
    .detach();
    Ok(session)
}
pub fn config(codex: bool) -> Result<String> {
    let path = std::env::current_exe()?.to_string_lossy().to_string();
    Ok(if codex {
        format!(
            "[mcp_servers.deck_studio]\ncommand = {}\nargs = [\"--mcp\"]\n",
            json!(path)
        )
    } else {
        serde_json::to_string_pretty(
            &json!({"mcpServers":{"deck_studio":{"command":path,"args":["--mcp"]}}}),
        )?
    })
}
fn text(value: V) -> V {
    json!({"content":[{"type":"text","text":value.to_string()}]})
}
fn ready(value: V) -> Result<Job> {
    Ok(Box::new(move || Ok(text(value))))
}
fn export_copy(deck: Deck, fmt: Format) -> Result<V> {
    let root = home()?.join("Documents/Deck Studio Exports");
    fs::create_dir_all(&root)?;
    let ext = match fmt {
        Format::Deck => "deck",
        Format::Pdf => "pdf",
        _ => "pptx",
    };
    let name = deck
        .title()
        .unwrap_or_else(|| "Deck".into())
        .chars()
        .take(52)
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let path = root.join(format!("{}-{}.{}", name.trim(), Id::new_v4(), ext));
    let pages = match fmt {
        Format::Deck => {
            deck.save(&path).map_err(anyhow::Error::msg)?;
            deck.slides.len()
        }
        Format::Pdf => export::export_pdf(&deck, &path).map_err(anyhow::Error::msg)?,
        _ => pptx::export(&deck, &path, matches!(fmt, Format::PptxEditable))
            .map_err(anyhow::Error::msg)?,
    };
    Ok(text(json!({"path":path,"slides":pages})))
}
impl Call {
    fn check_access(&self, read_only: bool) -> Result<()> {
        ensure!(
            !read_only
                || matches!(
                    self,
                    Self::DeckInspect {}
                        | Self::DeckSlide { .. }
                        | Self::DeckPreview { .. }
                        | Self::DeckCheck {}
                ),
            "Read-only session. Editing and exporting are disabled."
        );
        Ok(())
    }

    fn check_revision(&self, current: Id) -> Result<()> {
        let requested = match self {
            Self::DeckUpdate { revision, .. }
            | Self::DeckCompose { revision, .. }
            | Self::DeckExport { revision, .. } => Some(*revision),
            Self::DeckPreview { revision, .. } => *revision,
            _ => None,
        };
        ensure!(
            requested.is_none_or(|r| r == current),
            "Deck changed. Call deck_inspect and reconcile your changes."
        );
        Ok(())
    }
}

impl Editor {
    fn agent_revision(&mut self) -> Id {
        let session = self.ui.agent.as_mut().unwrap();
        if session.snapshot.as_ref() != Some(&self.s.doc) {
            session.snapshot = Some(self.s.doc.clone());
            session.revision = Id::new_v4();
        }
        session.revision
    }
    fn agent_request(&mut self, call: Call, w: &Window) -> Result<Job> {
        ensure!(
            !self.ui.home
                && !self.play
                && self.drag.is_none()
                && !self.editing
                && self.ui.entry.is_none()
                && self.ui.draft.is_none()
                && self.ui.crop.is_none()
                && self.ui.pending.is_none()
                && self.ui.conflict.is_none()
                && self.ui.quit_guard.is_none()
                && self.ui.tree.rename.is_none(),
            "Editor busy. Finish the active edit or presentation first."
        );
        let read_only = self.ui.agent.as_ref().context("Session ended")?.read_only;
        call.check_access(read_only)?;
        let writing = matches!(call, Call::DeckUpdate { .. } | Call::DeckCompose { .. });
        if writing {
            ensure!(
                self.ui.palette.is_none()
                    && self.ui.finder.is_none()
                    && self.ui.menu.is_none()
                    && self.ui.slide_menu.is_none()
                    && self.ui.photos.is_none()
                    && self.ui.library.is_none()
                    && !self.ui.picker,
                "Close open menus before editing"
            );
        }
        self.ui.layouts.resize(self.s.doc.slides.len(), None);
        for (slide, key) in self.s.doc.slides.iter_mut().zip(&mut self.ui.layouts) {
            slide.layout_if_changed(key, |n| view::measure(n, w));
        }
        let revision = self.agent_revision();
        self.ui.agent.as_mut().unwrap().calls += 1;
        call.check_revision(revision)?;
        let deck = &self.s.doc;
        match call {
            Call::DeckInspect {} => ready(
                json!({"read_only":read_only,"title":self.doc_title(),"revision":revision,"active":self.s.i+1,"selected":self.s.sel,"theme":PALETTES[deck.preset].0,"slides":deck.slides.iter().enumerate().map(|(i,s)|json!({"slide":i+1,"hidden":s.hidden,"layers":s.nodes.len(),"title":s.nodes.iter().find(|n|n.kind==Kind::Text&&!s.blocked(n.id,false)).map(|n|n.text.chars().take(100).collect::<String>())})).collect::<Vec<_>>()}),
            ),
            Call::DeckSlide { slide } => {
                let s = deck
                    .slides
                    .get(slide.wrapping_sub(1))
                    .context("Slide not found")?;
                ready(
                    json!({"slide":slide,"revision":revision,"background":format!("#{:06X}",s.bg),"inset":s.inset,"layers":s.nodes.iter().map(|n|json!({"id":n.id,"kind":n.kind,"name":n.name(),"locked":s.blocked(n.id,true),"hidden":s.blocked(n.id,false),"parent":n.parent,"rect":if n.parent.is_some(){n.rect}else{s.world(n)},"color":format!("#{:06X}",n.color),"font":n.font,"bold":n.bold,"text":if matches!(n.kind,Kind::Text|Kind::Code|Kind::Table|Kind::Chart){&n.text}else{""},"unit":n.unit,"image":n.fill.image.is_some(),"gap":n.gap,"padding":n.padding.unwrap_or([n.pad;4]),"rows":matches!(n.kind,Kind::Table|Kind::Chart).then(||crate::blocks::stored_grid(&n.text)),"flow":n.flow})).collect::<Vec<_>>()}),
                )
            }
            Call::DeckPreview { slide, .. } => {
                let s = deck
                    .slides
                    .get(slide.wrapping_sub(1))
                    .context("Slide not found")?
                    .clone();
                let preset = deck.preset;
                Ok(Box::new(move || {
                    let png = export::mac_pdf::raster(
                        &s,
                        preset,
                        export::mac_pdf::Part::Slide,
                        [0., 0., 1280., 720.],
                    )
                    .map_err(anyhow::Error::msg)?;
                    Ok(json!({"content":[
                        {"type":"image","mimeType":"image/png","data":STANDARD.encode(png)},
                        {"type":"text","text":json!({"revision":revision,"slide":slide}).to_string()},
                    ]}))
                }))
            }
            Call::DeckCheck {} => {
                let report = pro::Finder::review(deck, None, |n| view::measure(n, w));
                ready(
                    json!({"revision":revision,"pages":report.pages,"issues":report.hits.iter().map(|h|json!({"slide":h.page+1,"id":h.id,"label":h.label,"issue":h.kind})).collect::<Vec<_>>()}),
                )
            }
            Call::DeckExport { format, .. } => {
                let d = deck.clone();
                Ok(Box::new(move || export_copy(d, format)))
            }
            _ => {
                let mut next = self.s.clone();
                next.i = match call {
                    Call::DeckCompose { slides, theme, .. } => {
                        document::compose(&mut next.doc, slides, theme)?
                    }
                    Call::DeckUpdate { changes, .. } => document::edit(&mut next.doc, changes)?,
                    _ => unreachable!(),
                };
                next.doc.validate().map_err(anyhow::Error::msg)?;
                let mut layouts = vec![None; next.doc.slides.len()];
                for (s, key) in next.doc.slides.iter_mut().zip(&mut layouts) {
                    s.layout_if_changed(key, |n| view::measure(n, w));
                }
                next.doc.validate().map_err(anyhow::Error::msg)?;
                if next.doc != self.s.doc {
                    next.sel.clear();
                    let before = std::mem::replace(&mut self.s, next);
                    self.record(before);
                    self.ui.layouts = layouts;
                    self.ui.slide_sel = vec![self.s.i];
                    self.ui.camera = None;
                    self.ui.preview = None;
                    self.ui.slide_grid = false;
                    self.ui.slide_focus = false;
                    self.ui.tree = Default::default();
                    self.ui.tool = None;
                    self.pan = [0.; 2];
                    self.zoom = 1.;
                    self.status = "Agent edit · ⌘Z".into();
                }
                let revision = self.agent_revision();
                ready(
                    json!({"revision":revision,"slide":self.s.i+1,"count":self.s.doc.slides.len()}),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(tool: &str, args: V) -> Call {
        serde_json::from_value(json!({"tool":tool,"args":args})).unwrap()
    }

    #[test]
    fn preview_accepts_only_the_current_revision_when_supplied() {
        let current = Id::new_v4();
        let stale = Id::new_v4();
        for args in [json!({"slide":1}), json!({"slide":1,"revision":current})] {
            assert!(call("deck_preview", args).check_revision(current).is_ok());
        }
        assert!(
            call("deck_preview", json!({"slide":1,"revision":stale}))
                .check_revision(current)
                .unwrap_err()
                .to_string()
                .contains("Deck changed")
        );
    }

    #[test]
    fn read_only_sharing_allows_all_reads_and_rejects_all_writes() {
        let revision = Id::new_v4();
        for (tool, args) in [
            ("deck_inspect", json!({})),
            ("deck_slide", json!({"slide":1})),
            ("deck_check", json!({})),
            ("deck_preview", json!({"slide":1,"revision":revision})),
        ] {
            assert!(call(tool, args).check_access(true).is_ok(), "{tool}");
        }
        for (tool, args) in [
            (
                "deck_compose",
                json!({"revision":revision,"slides":[{"title":"Test"}]}),
            ),
            (
                "deck_update",
                json!({"revision":revision,"changes":[{"id":Id::new_v4(),"slide":1,"text":"Changed"}]}),
            ),
            ("deck_export", json!({"revision":revision,"format":"deck"})),
            ("deck_export", json!({"revision":revision,"format":"pdf"})),
            (
                "deck_export",
                json!({"revision":revision,"format":"pptx_visual"}),
            ),
            (
                "deck_export",
                json!({"revision":revision,"format":"pptx_editable"}),
            ),
        ] {
            let request = call(tool, args);
            assert!(request.check_access(false).is_ok(), "{tool}");
            assert!(request.check_access(true).is_err(), "{tool}");
        }
    }
}
