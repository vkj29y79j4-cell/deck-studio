use super::*;
use std::{
    io::{Read, Seek, SeekFrom},
    sync::{LazyLock, Mutex},
};
pub const PAGE: usize = 48;
pub struct Set {
    pub id: String,
    pub title: String,
    pub start: usize,
    pub end: usize,
    pub license: String,
    color: bool,
}
pub struct Catalog {
    pub sets: Vec<Set>,
    pub names: Vec<&'static str>,
    offsets: Vec<u64>,
    pack: PathBuf,
}
pub static LIB: LazyLock<Catalog> = LazyLock::new(|| {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.parent()?.join("Resources/assets")))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| {
            // Use a source checkout for cargo run and tests. Packaged release
            // builds should never depend on the build machine's home directory.
            if cfg!(debug_assertions) || cfg!(test) {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
            } else {
                std::env::current_exe()
                    .ok()
                    .and_then(|path| {
                        path.ancestors()
                            .skip(1)
                            .map(|dir| dir.join("assets"))
                            .find(|dir| dir.join("collections.tsv").is_file())
                    })
                    .unwrap_or_else(|| PathBuf::from("assets"))
            }
        });
    let names = std::fs::read_to_string(dir.join("names.txt"))
        .unwrap_or_default()
        .leak()
        .lines()
        .collect::<Vec<_>>();
    let sets = std::fs::read_to_string(dir.join("collections.tsv"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let set = Set {
                id: f.next()?.into(),
                title: f.next()?.into(),
                color: f.next()? == "1",
                start: f.next()?.parse().ok()?,
                end: f.next()?.parse().ok()?,
                license: f.next()?.into(),
            };
            (set.start < set.end && set.end <= names.len()).then_some(set)
        })
        .collect();
    let offsets = std::fs::read(dir.join("offsets.bin"))
        .unwrap_or_default()
        .chunks_exact(8)
        .map(|a| u64::from_le_bytes(a.try_into().unwrap()))
        .collect();
    Catalog {
        names,
        sets,
        offsets,
        pack: dir.join("icons.pack"),
    }
});
fn find(key: &str) -> Option<(&'static Set, usize)> {
    let prefix = key.split_once('/')?.0;
    let set = LIB.sets.iter().find(|s| s.id == prefix)?;
    let i = LIB.names[set.start..set.end].binary_search(&key).ok()?;
    Some((set, set.start + i))
}
pub fn missing(key: &str) -> bool {
    find(key).is_none()
}
pub const FALLBACK_SVG: &[u8] = include_bytes!("../lucide/shapes.svg");

pub fn colored(key: &str) -> bool {
    find(key).is_some_and(|(s, _)| s.color)
}
// Only read one block of 64 neighboring icons. Document keys never become file paths.
static CACHE: Mutex<(usize, Vec<u8>)> = Mutex::new((usize::MAX, Vec::new()));
pub fn svg_bytes(key: &str) -> Option<Vec<u8>> {
    let (_, i) = find(key)?;
    let block = i / 64;
    let mut cache = CACHE.lock().ok()?;
    if cache.0 != block {
        let off = *LIB.offsets.get(block)?;
        let size = LIB.offsets.get(block + 1)?.checked_sub(off)?;
        let mut file = std::fs::File::open(&LIB.pack).ok()?;
        file.seek(SeekFrom::Start(off)).ok()?;
        let mut data = Vec::new();
        flate2::read::ZlibDecoder::new(file.take(size))
            .take(32 << 20)
            .read_to_end(&mut data)
            .ok()?;
        *cache = (block, data)
    }
    cache.1.split(|b| *b == 0).nth(i % 64).map(Vec::from)
}
pub fn glyph(key: &str, size: f32, color: u32) -> AnyElement {
    let path = format!("library/{key}");
    match find(key) {
        Some((s, _)) if s.color => img(path)
            .size(px(size))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        Some(_) => svg()
            .path(path)
            .size(px(size))
            .text_color(rgb(color))
            .into_any_element(),
        None => icon("shapes")
            .size(px(size))
            .text_color(rgb(color))
            .into_any_element(),
    }
}
pub fn assign(n: &mut Node, i: usize) {
    let Some(key) = LIB.names.get(i) else { return };
    if n.label.is_empty() || n.label == label(&n.text) {
        n.label = label(key)
    }
    n.text = key.to_string();
    n.radius = 0.;
}
pub fn label(key: &str) -> String {
    key.split_once('/')
        .map_or(key, |(_, l)| l)
        .replace('-', " ")
}
pub struct Browser {
    pub query: String,
    pub set: Option<usize>,
    pub index: usize,
    pub results: Vec<usize>,
    pub replace: bool,
    pub scroll: f32,
}
impl Browser {
    pub fn new(replace: bool) -> Self {
        let mut b = Self {
            query: String::new(),
            set: None,
            index: 0,
            results: vec![],
            replace,
            scroll: 0.,
        };
        b.search();
        b
    }
    pub fn search(&mut self) {
        self.index = 0;
        self.scroll = 0.;
        let range = self
            .set
            .map(|i| {
                let s = &LIB.sets[i];
                s.start..s.end
            })
            .unwrap_or(0..LIB.names.len());
        let q = self.query.to_lowercase().replace(['/', ':'], " ");
        let terms: Vec<_> = q
            .split_whitespace()
            .map(|t| match t {
                "дом" => "house",
                "сердце" => "heart",
                "поиск" => "search",
                "звезда" => "star",
                "стрелка" => "arrow",
                "почта" => "mail",
                "часы" => "clock",
                "папка" => "folder",
                "огонь" => "flame",
                _ => t,
            })
            .collect();
        self.results.clear();
        if terms.is_empty() {
            if self.set.is_none() {
                let pinned:Vec<_>="house search heart star bolt rocket sun moon globe compass map-pin flag mountain cloud tree-pine flower-2 user users message-circle mail phone camera mic music play circle-check plus x arrow-right arrow-up-right external-link download pencil palette layers shapes layout-grid image chart-pie presentation code list-checks clock calendar folder file-text lock settings share-2".split_whitespace().filter_map(|n|find(&format!("lucide/{n}")).map(|(_,i)|i)).collect();
                self.results.extend_from_slice(&pinned);
                self.results.extend(range.filter(|i| {
                    *i >= LIB.sets.first().map_or(0, |s| s.end) || !pinned.contains(i)
                }));
            } else {
                self.results.extend(range)
            }
            return;
        }
        let mut other = vec![];
        // A leading set name scopes the query, so "eva" won't match "elevator".
        let scoped = if self.set.is_none() {
            LIB.sets.iter().find(|s| s.id == terms[0])
        } else {
            None
        };
        for s in &LIB.sets {
            if !range.contains(&s.start) || scoped.is_some_and(|set| set.id != s.id) {
                continue;
            }
            let title = s.title.to_lowercase();
            let filter: Vec<_> = terms
                .iter()
                .copied()
                .filter(|t| *t != s.id && !title.split_whitespace().any(|a| a == *t))
                .collect();
            if filter.is_empty() {
                self.results.extend(s.start..s.end);
                continue;
            }
            let exact = filter.join("-");
            for i in s.start..s.end {
                let name = &LIB.names[i][s.id.len() + 1..];
                if name == exact {
                    self.results.push(i)
                } else if filter.iter().all(|t| name.contains(t)) {
                    other.push(i)
                }
            }
        }
        self.results.extend(other);
    }
    pub fn step(&mut self, d: isize) {
        self.index = self
            .index
            .saturating_add_signed(d)
            .min(self.results.len().saturating_sub(1))
    }
}
impl Editor {
    pub fn library_key(&mut self, k: &Keystroke, w: &mut Window, cx: &mut Cx) {
        let b = self.ui.library.as_mut().unwrap();
        cx.notify();
        match k.key.as_str() {
            "escape" => self.ui.library = None,
            "enter" => {
                if let Some(&i) = b.results.get(b.index) {
                    let r = b.replace;
                    self.run(Cmd::ChooseIcon(i, r), w, cx)
                }
            }
            "left" => b.step(-1),
            "right" => b.step(1),
            "up" => b.step(-8),
            "down" => b.step(8),
            "pageup" => b.step(-(PAGE as isize)),
            "pagedown" => b.step(PAGE as isize),
            "backspace" => {
                if k.modifiers.platform {
                    b.query.clear()
                } else {
                    b.query.pop();
                }
                b.search()
            }
            "v" if k.modifiers.platform => {
                if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    b.query = s.chars().filter(|c| !c.is_control()).take(60).collect();
                    b.search()
                }
            }
            key if !k.modifiers.platform && !k.modifiers.control => {
                let t = k
                    .key_char
                    .as_deref()
                    .unwrap_or(if key == "space" { " " } else { key });
                if t.chars().count() == 1 && !t.contains(char::is_control) && b.query.len() < 120 {
                    b.query.push_str(t);
                    b.search()
                }
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Browser, LIB, svg_bytes};
    #[test]
    fn catalog() {
        assert!(LIB.names.len() > 500000);
        for s in &LIB.sets {
            for i in [s.start, s.end - 1] {
                assert!(svg_bytes(LIB.names[i]).unwrap().starts_with(b"<svg"))
            }
        }
        assert!(svg_bytes("../secret").is_none());
        let mut b = Browser::new(false);
        assert_eq!(b.results.len(), LIB.names.len());
        b.query = "eva".into();
        b.search();
        assert_eq!(b.results.len(), 490);
        assert!(b.results.iter().all(|i| LIB.names[*i].starts_with("eva/")));
        b.query = "eva heart".into();
        b.search();
        assert_eq!(LIB.names[b.results[0]], "eva/heart-fill");
    }
}
