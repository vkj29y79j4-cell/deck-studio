use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Credit {
    pub title: Option<String>,
    pub creator: Option<String>,
    pub foreign_landing_url: String,
    pub license: String,
    pub license_url: String,
    pub url: String,
}
#[derive(Clone)]
pub struct Photo {
    pub credit: Credit,
    pub ratio: f32,
    pub preview: Arc<Image>,
    bytes: Arc<Vec<u8>>,
}
impl Photo {
    pub fn title(&self) -> String {
        self.credit
            .title
            .as_deref()
            .unwrap_or("Photo")
            .chars()
            .take(80)
            .collect()
    }
    pub fn paint(&self) -> PaintStyle {
        PaintStyle {
            image: Some(Arc::new(STANDARD.encode(self.bytes.as_slice()))),
            credit: Some(self.credit.clone()),
            ..Default::default()
        }
    }
    fn read(credit: Credit, bytes: Vec<u8>) -> Option<Self> {
        if !bytes.starts_with(&[255, 216]) || bytes.len() > 10_000_000 {
            return None;
        }
        let (w, h) = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?;
        if w < 64 || h < 64 || w.max(h) > 8000 || w.saturating_mul(h) > 16_000_000 {
            return None;
        }
        Some(Self {
            credit,
            ratio: w as f32 / h as f32,
            preview: Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.clone())),
            bytes: Arc::new(bytes),
        })
    }
}
fn starter() -> Vec<Photo> {
    let images: [&[u8]; 8] = [
        include_bytes!("../assets/photos/0.jpg"),
        include_bytes!("../assets/photos/1.jpg"),
        include_bytes!("../assets/photos/2.jpg"),
        include_bytes!("../assets/photos/3.jpg"),
        include_bytes!("../assets/photos/4.jpg"),
        include_bytes!("../assets/photos/5.jpg"),
        include_bytes!("../assets/photos/6.jpg"),
        include_bytes!("../assets/photos/7.jpg"),
    ];
    serde_json::from_str::<Vec<Credit>>(include_str!("../assets/photos/photos.json"))
        .unwrap_or_default()
        .into_iter()
        .zip(images)
        .filter_map(|(c, data)| Photo::read(c, data.to_vec()))
        .collect()
}
#[derive(Deserialize)]
struct Results {
    results: Vec<Credit>,
    page_count: usize,
}
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    // Only the fixed search endpoint and trusted static image hosts. Disable local curl config and redirects.
    let output = std::process::Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            "16",
            "--max-filesize",
            "10000000",
            "--globoff",
            "--user-agent",
            "DeckStudio/0.9 (macOS stock photo picker)",
            "--",
            url,
        ])
        .output()
        .map_err(|_| "Could not connect to Openverse")?;
    if !output.status.success() {
        return Err("Search unavailable. Check your connection or retry later.".into());
    }
    Ok(output.stdout)
}
fn allowed(c: &Credit) -> bool {
    c.license == "cc0"
        && c.foreign_landing_url.starts_with("https://")
        && [
            "https://live.staticflickr.com/",
            "https://upload.wikimedia.org/",
        ]
        .iter()
        .any(|host| c.url.starts_with(host))
}
fn keywords(query: &str) -> String {
    query
        .to_lowercase()
        .split_whitespace()
        .map(|word| match word {
            "город" => "city",
            "горы" => "mountains",
            "море" => "sea",
            "океан" => "ocean",
            "небо" => "sky",
            "облака" => "clouds",
            "офис" => "office",
            "люди" => "people",
            "лес" => "forest",
            "космос" => "space",
            "природа" => "nature",
            "абстракция" => "abstract",
            "рассвет" => "sunrise",
            "закат" => "sunset",
            "снег" => "snow",
            "пляж" => "beach",
            "архитектура" => "architecture",
            "вода" => "water",
            "машина" => "car",
            "деревья" => "trees",
            "пейзаж" => "landscape",
            "кофе" => "coffee",
            "цветы" => "flowers",
            "работа" => "work",
            "команда" => "team",
            "кот" | "кошка" => "cat",
            "собака" => "dog",
            "зима" => "winter",
            "лето" => "summer",
            "осень" => "autumn",
            "весна" => "spring",
            "технологии" => "technology",
            "фон" => "background",
            "бизнес" => "business",
            "еда" => "food",
            "спорт" => "sport",
            "здание" => "building",
            "книга" => "book",
            "звезды" | "звёзды" => "stars",
            "солнце" => "sun",
            "лондон" => "london",
            "москва" => "moscow",
            "париж" => "paris",
            "дождь" => "rain",
            "река" => "river",
            "озеро" => "lake",
            "самолет" | "самолёт" => "airplane",
            _ => word,
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn search(query: &str, page: usize) -> Result<Results, String> {
    let term = keywords(query);
    let q = term
        .bytes()
        .map(|b| format!("%{b:02X}"))
        .collect::<String>();
    let url = format!(
        "https://api.openverse.org/v1/images/?q={q}&license=cc0&category=photograph&source=flickr,wikimedia&extension=jpg&page_size=16&page={page}"
    );
    let data = fetch(&url)?;
    let mut list: Results =
        serde_json::from_slice(&data).map_err(|_| "Could not read the search results")?;
    list.results.retain(allowed);
    list.results.sort_by_cached_key(|c| {
        let title = c.title.as_deref().unwrap_or("").to_lowercase();
        let matches = term
            .split_whitespace()
            .filter(|w| title.contains(w))
            .count();
        (
            std::cmp::Reverse(matches),
            !title.starts_with(&term),
            title.len().abs_diff(term.len()),
        )
    });
    list.results.truncate(8);
    Ok(list)
}
pub struct Browser {
    pub fill: bool,
    pub query: String,
    pub term: String,
    pub page: usize,
    pub pages: usize,
    pub items: Vec<Photo>,
    pub index: usize,
    pub busy: bool,
    pub error: String,
    id: Id,
}
impl Browser {
    pub fn new(fill: bool) -> Self {
        Self {
            fill,
            query: String::new(),
            term: String::new(),
            page: 1,
            pages: 1,
            items: starter(),
            index: 0,
            busy: false,
            error: String::new(),
            id: Id::new_v4(),
        }
    }
}
impl Editor {
    pub fn lookup(&mut self, query: String, page: usize, cx: &mut Cx) {
        let Some(b) = &mut self.ui.photos else { return };
        cx.notify();
        if query.trim().is_empty() {
            *b = Browser::new(b.fill);
            return;
        }
        let id = Id::new_v4();
        b.id = id;
        b.page = page;
        b.pages = page;
        b.index = 0;
        b.query = query.clone();
        b.term = query.clone();
        b.busy = true;
        b.error.clear();
        b.items.clear();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { search(&query, page) })
                .await;
            let mut error = String::new();
            match result {
                Err(e) => error = e,
                Ok(list) => {
                    let found = !list.results.is_empty();
                    let _ = this.update(cx, |a, cx| {
                        if let Some(b) = a.ui.photos.as_mut().filter(|b| b.id == id) {
                            b.pages = list.page_count.max(page);
                            cx.notify()
                        }
                    });
                    for batch in list.results.chunks(4) {
                        if !this
                            .update(cx, |a, _| a.ui.photos.as_ref().is_some_and(|b| b.id == id))
                            .unwrap_or(false)
                        {
                            return;
                        }
                        let batch = batch.to_vec();
                        let photos = cx
                            .background_executor()
                            .spawn(async move {
                                let jobs: Vec<_> = batch
                                    .into_iter()
                                    .map(|c| {
                                        std::thread::spawn(move || {
                                            let data = fetch(&c.url).ok()?;
                                            Photo::read(c, data)
                                        })
                                    })
                                    .collect();
                                jobs.into_iter()
                                    .filter_map(|j| j.join().ok().flatten())
                                    .collect::<Vec<_>>()
                            })
                            .await;
                        let _ = this.update(cx, |a, cx| {
                            if let Some(b) = a.ui.photos.as_mut().filter(|b| b.id == id) {
                                b.items.extend(photos);

                                cx.notify()
                            }
                        });
                    }
                    if found {
                        error = "Photos could not be loaded. Try again.".into()
                    }
                }
            }
            let _ = this.update(cx, |a, cx| {
                if let Some(b) = a.ui.photos.as_mut().filter(|b| b.id == id) {
                    b.busy = false;
                    if b.items.is_empty() {
                        b.error = error;
                    }
                    cx.notify()
                }
            });
        })
        .detach()
    }
    pub fn choose_photo(&mut self, cx: &mut Cx) {
        let Some(b) = self.ui.photos.as_ref() else {
            return;
        };
        let Some(photo) = b.items.get(b.index).cloned() else {
            return;
        };
        if b.fill {
            let before = self.s.clone();
            self.s.paint_mut().1.replace_image(photo.paint());
            if self.s.doc != before.doc {
                self.record(before)
            }
        } else {
            self.s.sel.clear();
            self.ui.photo_tool = Some(photo);
            self.ui.tool = Some(Kind::Rectangle);
        }
        self.ui.photos = None;
        cx.notify()
    }
    pub fn photo_key(&mut self, k: &Keystroke, cx: &mut Cx) {
        let b = self.ui.photos.as_mut().unwrap();
        cx.notify();
        match k.key.as_str() {
            "escape" => self.ui.photos = None,
            "enter" if b.query != b.term || !b.error.is_empty() => {
                let q = b.query.clone();
                self.lookup(q, 1, cx)
            }
            "enter" => self.choose_photo(cx),
            "left" | "right" | "up" | "down" => {
                let d = match k.key.as_str() {
                    "left" => -1,
                    "right" => 1,
                    "up" => -4,
                    _ => 4,
                };
                b.index = b
                    .index
                    .saturating_add_signed(d)
                    .min(b.items.len().saturating_sub(1))
            }
            "backspace" => {
                if k.modifiers.platform {
                    b.query.clear()
                } else {
                    b.query.pop();
                }
            }
            _ => {
                if let Some(v) = blocks::typed(k, cx) {
                    b.query.extend(
                        v.chars()
                            .filter(|c| !c.is_control())
                            .take(80usize.saturating_sub(b.query.chars().count())),
                    )
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{allowed, starter};
    #[test]
    fn offline_photos() {
        assert_eq!(super::keywords("Горы озеро"), "mountains lake");
        let all = starter();
        assert_eq!(all.len(), 8);
        for photo in all {
            assert!(allowed(&photo.credit));
            let fill = photo.paint();
            let doc = serde_json::to_string(&fill).unwrap();
            assert_eq!(fill, serde_json::from_str(&doc).unwrap());
            let mut c = photo.credit;
            c.url = "https://live.staticflickr.com.example.invalid/fake.jpg".into();
            assert!(!allowed(&c));
        }
    }
}
