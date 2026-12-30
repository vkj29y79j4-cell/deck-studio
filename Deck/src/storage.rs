// The wire representation alone uses resource indices. State, history and
// rendering always receive fully resolved shared images.
use crate::model::Deck;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::Write, sync::Arc};

#[derive(Serialize, Deserialize)]
struct File {
    #[serde(flatten)]
    deck: Deck,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<Arc<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_slide: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    draft_name: Option<String>,
}
fn visit(
    deck: &mut Deck,
    mut f: impl FnMut(&mut Arc<String>) -> Result<(), String>,
) -> Result<(), String> {
    for s in &mut deck.slides {
        for fill in std::iter::once(&mut s.fill).chain(s.nodes.iter_mut().map(|n| &mut n.fill)) {
            if let Some(im) = fill.image.as_mut() {
                f(im)?;
            }
        }
    }
    Ok(())
}
pub fn write(out: impl Write, deck: &Deck, draft: Option<(usize, &str)>) -> anyhow::Result<()> {
    let mut file = File {
        deck: deck.clone(),
        images: vec![],
        active_slide: draft.map(|d| d.0),
        draft_name: draft.map(|d| d.1.to_owned()),
    };
    let mut indices = HashMap::new();
    // Cloned slides normally share the same allocation. Avoid rehashing
    // the whole image for every reference in a deck or recovery snapshot.
    let mut pointers = HashMap::new();
    visit(&mut file.deck, |im| {
        let index = *pointers.entry(Arc::as_ptr(im)).or_insert_with(|| {
            *indices.entry(im.clone()).or_insert_with(|| {
                file.images.push(im.clone());
                file.images.len() - 1
            })
        });
        *im = Arc::new(format!("@{index}"));
        Ok(())
    })
    .map_err(anyhow::Error::msg)?;
    // Previous readers must reject packed files instead of displaying empty photos.
    if !file.images.is_empty() {
        file.deck.version = 2;
    }
    serde_json::to_writer(out, &file)?;
    Ok(())
}
pub fn read(path: &std::path::Path) -> Result<(Deck, Option<(usize, String)>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut file: File = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    drop(bytes);
    if file.deck.version == 2 {
        if file.images.is_empty() {
            return Err("Missing image library".into());
        }
        visit(&mut file.deck, |im| {
            *im = im
                .strip_prefix('@')
                .and_then(|v| v.parse::<usize>().ok())
                .and_then(|i| file.images.get(i))
                .cloned()
                .ok_or("Missing image reference")?;
            Ok(())
        })?;
        file.deck.version = 1;
    } else {
        let mut seen = std::collections::HashSet::new();
        visit(&mut file.deck, |im| {
            if let Some(existing) = seen.get(im) {
                *im = Arc::clone(existing)
            } else {
                seen.insert(im.clone());
            }
            Ok(())
        })?;
    }
    file.deck.validate()?;
    Ok((file.deck, file.active_slide.zip(file.draft_name)))
}
#[test]
fn dedup_legacy_and_packed() {
    let mut d = crate::model::demo();
    let im = Arc::new("abcd".repeat(4000));
    d.slides[0].fill.image = Some(im.clone());
    d.slides[0].nodes[0].fill.image = Some(im.clone());
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("data.deck");
    for legacy in [true, false] {
        if legacy {
            std::fs::write(&p, serde_json::to_vec(&d).unwrap()).unwrap()
        } else {
            d.save(&p).unwrap();
            assert_eq!(
                std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(im.as_str())
                    .count(),
                1
            );
        }
        let restored = Deck::load(&p).unwrap();
        assert!(restored == d);
        let s = &restored.slides[0];
        assert!(Arc::ptr_eq(
            s.fill.image.as_ref().unwrap(),
            s.nodes[0].fill.image.as_ref().unwrap()
        ));
    }
}
