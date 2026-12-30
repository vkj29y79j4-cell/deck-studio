use gpui::{prelude::*, *};
use std::borrow::Cow;
pub const CONTROL: f32 = 24.;
pub const TOOL: f32 = 32.;
pub const DOCK_HEIGHT: f32 = TOOL + 12.;
pub const FOOTER: f32 = 36.;
pub const TOOL_AREA: f32 = DOCK_HEIGHT + FOOTER + 16.;
pub const SIGNAL_DIAMETER: f32 = 14.;
pub const SIGNAL_Y: f32 = (TITLE - SIGNAL_DIAMETER) * 0.5;
pub const NARROW: f32 = 960.;
pub const SUB: f32 = 12.;
pub const SURFACE: u32 = 0x202126;
pub const SPACING: u32 = 0xf05293;
pub const SELECTED: u32 = 0x397bf6;
pub const TITLE: f32 = 40.;
pub const LEFT: f32 = 248.;
pub const RIGHT: f32 = LEFT;
pub const PANEL: f32 = 48.;
pub const TAB: f32 = 27.;
pub const ICON: f32 = 15.;
pub const R: f32 = 7.;
pub const ACCENT: u32 = 0x68a6ff;
pub const MUTED: u32 = 0xa2a5af;
pub const TEXT: u32 = 0xeff0f4;
pub const DOT: u32 = 0xffffff1c;
pub const FIELD: u32 = 0xffffff10;
pub const CANVAS: u32 = 0x141519;
pub const SHELL: u32 = 0x1e1f23f4;
pub const FLOAT: u32 = 0x292b31fa;
pub const SIZE: f32 = 13.;
pub fn ink(alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(TEXT).into();
    c.a = alpha;
    c
}
pub fn row() -> Div {
    div().flex().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn section() -> Div {
    col()
        .flex_shrink_0()
        .px(px(GUTTER))
        .py(px(12.))
        .gap(px(GAP))
        .border_t_1()
        .border_color(ink(0.065))
}
pub fn plate(active: bool) -> Div {
    row()
        .justify_center()
        .rounded(px(R))
        .h(px(TAB))
        .px(px(8.))
        .gap(px(6.))
        .text_color(ink(if active { 1. } else { 0.72 }))
        .bg(ink(if active { 0.1 } else { 0. }))
        .cursor_pointer()
        .hover(|s| {
            s.bg(ink(if active { 0.14 } else { 0.07 }))
                .text_color(ink(1.))
        })
}
pub fn icon(id: &'static str) -> Svg {
    svg()
        .path(id)
        .text_color(ink(0.68))
        .size(px(ICON))
        .flex_shrink_0()
}
pub struct Icons;
impl AssetSource for Icons {
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
    fn load(&self, id: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(key) = id.strip_prefix("library/") {
            return Ok(crate::library::svg_bytes(key).map(Cow::Owned));
        }
        let bytes: &[u8] = match id {
 "union"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22"><path fill="none" stroke="black" stroke-opacity=".6" stroke-width="1.3" d="M2 2H14V14H2Z M8 8H20V20H8Z"/><path fill-rule="evenodd" d="M2 2H14V8H20V20H8V14H2Z"/></svg>"#,
 "subtract"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22"><path fill="none" stroke="black" stroke-opacity=".6" stroke-width="1.3" d="M2 2H14V14H2Z M8 8H20V20H8Z"/><path fill-rule="evenodd" d="M2 2H14V8H8V14H2Z"/></svg>"#,
 "intersect"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22"><path fill="none" stroke="black" stroke-opacity=".6" stroke-width="1.3" d="M2 2H14V14H2Z M8 8H20V20H8Z"/><path fill-rule="evenodd" d="M8 8H14V14H8Z"/></svg>"#,
 "exclude"=>br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22"><path fill="none" stroke="black" stroke-opacity=".6" stroke-width="1.3" d="M2 2H14V14H2Z M8 8H20V20H8Z"/><path fill-rule="evenodd" d="M2 2H14V14H2Z M8 8H20V20H8Z"/></svg>"#,

            "search" => {
                br#"<!-- @license lucide-static v1.94.0 - ISC -->
<svg
  class="lucide lucide-search"
  xmlns="http://www.w3.org/2000/svg"
  width="24"
  height="24"
  viewBox="0 0 24 24"
  fill="none"
  stroke="white"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d="m21 21-4.34-4.34" />
  <circle cx="11" cy="11" r="8" />
</svg>
"#
            }
            "triangle" => include_bytes!("../lucide/triangle.svg"),
            "diamond" => include_bytes!("../lucide/diamond.svg"),
            "star" => include_bytes!("../lucide/star.svg"),
            "hexagon" => include_bytes!("../lucide/hexagon.svg"),
            "move-up-right" => include_bytes!("../lucide/move-up-right.svg"),
            "shapes" => include_bytes!("../lucide/shapes.svg"),
            "command" => include_bytes!("../lucide/command.svg"),
            "arrow-left-right" => include_bytes!("../lucide/arrow-left-right.svg"),
            "align-horizontal-justify-start" => {
                include_bytes!("../lucide/align-horizontal-justify-start.svg")
            }
            "align-horizontal-justify-end" => {
                include_bytes!("../lucide/align-horizontal-justify-end.svg")
            }
            "align-horizontal-justify-center" => {
                include_bytes!("../lucide/align-horizontal-justify-center.svg")
            }
            "align-vertical-justify-start" => {
                include_bytes!("../lucide/align-vertical-justify-start.svg")
            }
            "align-vertical-justify-end" => {
                include_bytes!("../lucide/align-vertical-justify-end.svg")
            }
            "align-vertical-justify-center" => {
                include_bytes!("../lucide/align-vertical-justify-center.svg")
            }
            "link" => include_bytes!("../lucide/link.svg"),
            "unlink" => include_bytes!("../lucide/unlink.svg"),
            "code-xml" => include_bytes!("../lucide/code-xml.svg"),
            "table-2" => include_bytes!("../lucide/table-2.svg"),
            "chart-column" => include_bytes!("../lucide/chart-column.svg"),
            "chart-line" => include_bytes!("../lucide/chart-line.svg"),
            "chart-bar" => include_bytes!("../lucide/chart-bar.svg"),
            "plus-square" => include_bytes!("../lucide/plus-square.svg"),
            "square-plus" => include_bytes!("../lucide/square-plus.svg"),
            "pencil" => include_bytes!("../lucide/pencil.svg"),
            "grip-vertical" => include_bytes!("../lucide/grip-vertical.svg"),
            "corner-down-right" => include_bytes!("../lucide/corner-down-right.svg"),
            "chevron-up" => include_bytes!("../lucide/chevron-up.svg"),
            "list-ordered" => include_bytes!("../lucide/list-ordered.svg"),
            "sparkles" => include_bytes!("../lucide/sparkles.svg"),
            "sidebar" => include_bytes!("../lucide/panel-left.svg"),
            "open" => include_bytes!("../lucide/folder-open.svg"),
            "save" => include_bytes!("../lucide/save.svg"),
            "undo" => include_bytes!("../lucide/undo-2.svg"),
            "redo" => include_bytes!("../lucide/redo-2.svg"),
            "play" => include_bytes!("../lucide/play.svg"),
            "add" => include_bytes!("../lucide/plus.svg"),
            "minus" => include_bytes!("../lucide/minus.svg"),
            "copy" => include_bytes!("../lucide/copy.svg"),
            "trash" => include_bytes!("../lucide/trash-2.svg"),
            "frame" => include_bytes!("../lucide/frame.svg"),
            "rect" => include_bytes!("../lucide/square.svg"),
            "ellipse" => include_bytes!("../lucide/circle.svg"),
            "text" => include_bytes!("../lucide/type.svg"),
            "columns" => br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="black" stroke-width="1.8"><rect x="2.5" y="4" width="19" height="16" rx="2"/><path d="M9 4v16M15 4v16"/></svg>"#,
            "auto" => include_bytes!("../lucide/columns-2.svg"),
            "pointer" => include_bytes!("../lucide/mouse-pointer-2.svg"),
            "fit" => include_bytes!("../lucide/maximize.svg"),
            "slide" => include_bytes!("../lucide/presentation.svg"),
            "home" => include_bytes!("../lucide/house.svg"),
            "settings" => include_bytes!("../lucide/settings-2.svg"),
            "eye" => include_bytes!("../lucide/eye.svg"),
            "eye-off" => include_bytes!("../lucide/eye-off.svg"),
            "lock" => include_bytes!("../lucide/lock-keyhole.svg"),
            "unlock" => include_bytes!("../lucide/lock-keyhole-open.svg"),
            "up" => include_bytes!("../lucide/arrow-up-left.svg"),
            "down" => include_bytes!("../lucide/chevron-down.svg"),
            "right" => include_bytes!("../lucide/chevron-right.svg"),
            "crop" => include_bytes!("../lucide/crop.svg"),
            "reset-image" => include_bytes!("../lucide/rotate-ccw.svg"),
            "image" => include_bytes!("../lucide/image.svg"),
            "palette" => include_bytes!("../lucide/palette.svg"),
            "layers" => include_bytes!("../lucide/layers.svg"),
            "x" => include_bytes!("../lucide/x.svg"),
            "hand" => include_bytes!("../lucide/hand.svg"),
            "bold" => include_bytes!("../lucide/bold.svg"),
            "italic" => include_bytes!("../lucide/italic.svg"),
            "underline" => include_bytes!("../lucide/underline.svg"),
            "strikethrough" => include_bytes!("../lucide/strikethrough.svg"),
            "text-align-start" => include_bytes!("../lucide/text-align-start.svg"),
            "text-align-center" => include_bytes!("../lucide/text-align-center.svg"),
            "text-align-end" => include_bytes!("../lucide/text-align-end.svg"),
            "history" => include_bytes!("../lucide/history.svg"),
            "move-vertical" => include_bytes!("../lucide/move-vertical.svg"),
            "wrap-text" => include_bytes!("../lucide/wrap-text.svg"),
            "magnet" => include_bytes!("../lucide/magnet.svg"),
            "back" => include_bytes!("../lucide/arrow-down.svg"),
            "front" => include_bytes!("../lucide/arrow-up.svg"),
            "move" => include_bytes!("../lucide/move-horizontal.svg"),
            "check" => include_bytes!("../lucide/check.svg"),
            "export"=>br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 14v5a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-5M12 15V3m-5 5 5-5 5 5"/></svg>"#,
            "grid" => include_bytes!("../lucide/layout-grid.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
}
pub const GUTTER: f32 = 16.;
pub const GAP: f32 = 8.;

pub fn keycap(text: &'static str) -> Div {
    row()
        .px(px(6.))
        .h(px(20.))
        .rounded(px(5.))
        .bg(ink(0.06))
        .text_color(ink(0.64))
        .text_size(px(11.))
        .child(text)
}
pub fn heading(label: &'static str) -> Div {
    div()
        .text_size(px(21.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}
pub fn sub(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(SUB))
        .text_color(rgb(MUTED))
        .child(text.into())
}
pub fn inset() -> Div {
    col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(rgb(CANVAS))
        .rounded(px(12.))
        .overflow_hidden()
}
pub fn segment() -> Div {
    row().p(px(2.)).rounded(px(8.)).gap(px(2.)).bg(ink(0.038))
}
pub fn slide_geometry(w: f32, h: f32, zoom: f32, pan: [f32; 2]) -> (f32, f32, f32) {
    let available = h - TOOL_AREA;
    let z = ((w - 2. * (GUTTER + 8.)) / 1280.).min((available - 2. * GUTTER) / 720.) * zoom;
    (
        z,
        (w - 1280. * z) / 2. + pan[0],
        (available - 720. * z) / 2. + pan[1],
    )
}
#[cfg(test)]
mod tests {
    #[test]
    fn centered_workspace() {
        use super::{LEFT, RIGHT, SIGNAL_DIAMETER, SIGNAL_Y, TITLE, TOOL_AREA, slide_geometry};
        assert_eq!(SIGNAL_Y + SIGNAL_DIAMETER / 2., TITLE / 2.);
        for (w, h) in [(1260., 800.), (860., 540.), (977., 711.), (1680., 665.)] {
            let (cw, ch) = (w - LEFT - RIGHT, h - TITLE);
            let (z, x, y) = slide_geometry(cw, ch, 1., [0., 0.]);
            assert!((x - (cw - 1280. * z - x)).abs() < 0.01);
            assert!((y - (ch - TOOL_AREA - 720. * z - y)).abs() < 0.01);
            assert!(x >= 23.99 && y >= 15.99);
        }
    }
}

pub const NOTICE_HEIGHT: f32 = 40.;
pub fn overview_columns(width: f32) -> usize {
    ((width - 56. + 18.) / 260.).floor().clamp(2., 6.) as usize
}

pub fn contrast_text(c: u32) -> u32 {
    let brightness = ((c >> 16) & 255) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114;
    if brightness > 145000 {
        CANVAS
    } else {
        0xffffff
    }
}
