# Deck Studio · 1.3.1 Precision

A native presentation editor for **macOS on Apple silicon**, built with Rust and GPUI. Arrange objects on a free canvas, turn a selection into an auto-layout frame, and present directly from the editor.

**[Download Deck Studio 1.3.1](https://github.com/vkj29y79j4-cell/deck-studio/releases/download/v1.3.1/Deck-Studio-1.3.1-macOS-arm64.zip)** · [Release notes](https://github.com/vkj29y79j4-cell/deck-studio/releases/tag/v1.3.1) · [Руководство на русском](Deck/README.md)

![Deck Studio showing a monthly comparison with a table and two chart series](Docs/Previews/1.2.1/demo-data121.png)

## Precision

Title and body now share an auto-layout column. Review checks for low contrast on solid backgrounds, overlapping automatic text and missing icons. PDF and PowerPoint preserve strikethrough and arrowheads. Paste into a selected frame, or press ⌥⌘G to ungroup. Choose **Read only** for an MCP review without edits or exports.

## Agentic Core

Connect an MCP client to the current deck from **Settings → Agentic Core**. Inspect layers, create slides, edit charts and tables, review PNG previews and export copies. Sharing starts off. Stop it at any time from the MCP button in the editor.

[Connect Codex or another MCP client](Deck/MCP.md) · [Example slide generated through MCP](Docs/Previews/1.3.0/agent-slide.png)

## Try it in three slides

Unzip the release, move **Deck Studio.app** to Applications and open **Studio Demo** from Home. The app includes the icon library and the demo. This build is ad hoc signed and has no Apple notarization. macOS may block the first launch.

- **Slide 2** — press **⇧⌘G** to see how three cards align to twelve columns. Select their frame and adjust spacing directly on the canvas.
- **Slide 8** — double-click a photo to move it inside its mask. Compare Fill, Fit, Crop and Tile.
- **Slide 9** — double-click the chart to edit values. Start the presentation and advance to slide 10.

[Watch the motion demo](Docs/Previews/1.1.0/Motion.mp4) · [Download the sample deck](https://github.com/vkj29y79j4-cell/deck-studio/releases/download/v1.3.1/Studio-Demo.deck)

## Edit and present

| Task | Tools |
| --- | --- |
| Build a layout | Free positioning, rows, columns, grids, snapping, per-side padding and reusable text styles |
| Work with media | Shape masks, boolean operations, GIFs, stock photos and 575,887 icons |
| Show data and code | Tables, multi-series charts, syntax highlighting and line emphasis |
| Revise a deck | Find and replace, copy style, slide selection, autosave and recovery |
| Present | Smart Animate, reversible transitions and reduced motion |

![Chart editor showing header detection, year labels and percentage values](Docs/Previews/1.2.1/demo-sheet121.png)

## Share a presentation

Choose **Export**, then **All visible** or **Selection**. Use **Check slides** to find broken images, overflowing cells and layout issues. Highlight a format and press **Space** to preview a temporary export in Quick Look.

| Format | What the recipient gets |
| --- | --- |
| PDF | Pages with vector text and shapes |
| PowerPoint · Visual | A 2560 × 1440 image per slide |
| PowerPoint · Editable | Editable text, tables and basic shapes. Charts and complex artwork become images |

Exports are static. Keep the original `.deck` for layouts, transitions and GIF playback. Version 1.3.1 reads older decks. Saving a deck with images uses a shared image library that requires 1.2.1 or later.

## Build from source

Use a Mac with Apple silicon, Xcode and Rust with Edition 2024 support. The icon pack is stored as a release asset. The fetch script verifies its SHA-256 checksum.

```sh
git clone https://github.com/vkj29y79j4-cell/deck-studio.git
cd deck-studio/Deck
./fetch-icons.sh
cargo test --locked
./package.sh
open "../Deck Studio.app"
```

For development, run `cargo run --locked` after fetching the icons. Packaging regenerates `Studio Demo.deck`, so save edits to the sample under another name.

## Source and credits

The editor lives in [Deck/src](Deck/src). Start with the [document model](Deck/src/model.rs), [theme](Deck/src/theme.rs), [PDF renderer](Deck/src/export.rs) or [PowerPoint writer](Deck/src/pptx.rs).

[GPUI changes](Deck/vendor/gpui/DECK.md) · [GPUI license](Deck/vendor/gpui/LICENSE-APACHE) · [Lucide](Deck/lucide/LICENSE) · [Icon collection notices](Deck/assets/Icon-notices.txt) · [Photo credits](Deck/assets/photos/photos.json)

Third-party assets retain their respective licenses. No separate license has been assigned to the original Deck Studio source.
