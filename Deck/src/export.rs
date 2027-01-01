use crate::model::{Deck, Kind, Node, Slide};
use std::path::Path;

const MISSING_ICON: &str = "Missing icon";

pub fn check(deck: &Deck, path: &Path, extension: &str) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    {
        return Err(format!("Choose a .{extension} filename"));
    }
    deck.validate_detailed().map_err(|e| e.message)?;
    if deck.slides.iter().all(|s| s.hidden) {
        return Err("All slides hidden. Unhide a slide to export.".into());
    }
    if let Some(issue) = issues(deck, None)
        .iter()
        .find(|issue| issue.kind != MISSING_ICON)
    {
        return Err(format!(
            "Slide {} · {} · {}",
            issue.page + 1,
            issue.label,
            issue.kind
        ));
    }
    Ok(())
}
pub(crate) fn issues(deck: &Deck, selection: Option<&[usize]>) -> Vec<crate::pro::Hit> {
    let mut seen = std::collections::HashMap::new();
    let mut pointers = std::collections::HashMap::new();
    let mut broken = |img: &Option<std::sync::Arc<String>>| {
        img.as_ref().is_some_and(|im| {
            *pointers
                .entry(std::sync::Arc::as_ptr(im))
                .or_insert_with(|| {
                    *seen.entry(im.clone()).or_insert_with(|| {
                        #[cfg(target_os = "macos")]
                        {
                            !mac_pdf::readable(im)
                        }
                        #[cfg(not(target_os = "macos"))]
                        {
                            false
                        }
                    })
                })
        })
    };
    let mut out = vec![];
    for (page, s) in deck.slides.iter().enumerate() {
        if s.hidden || selection.is_some_and(|ids| !ids.contains(&page)) {
            continue;
        }
        let mut flag = |id: Option<crate::model::Id>, label: String, kind| {
            out.push(crate::pro::Hit {
                page,
                id,
                kind,
                label,
                locked: id.is_some_and(|id| s.blocked(id, true)),
                ranges: vec![],
            })
        };
        if broken(&s.fill.image) {
            flag(None, "Background".into(), "Replace image")
        }
        for n in &s.nodes {
            if s.blocked(n.id, false) || s.alpha(n) <= 0.001 {
                continue;
            }
            let id = Some(n.id);
            if broken(&n.fill.image) {
                flag(id, n.name(), "Replace image")
            }
            if n.kind == Kind::Icon && crate::library::missing(&n.text) {
                flag(id, n.name(), MISSING_ICON)
            }
            if n.kind == Kind::Table {
                if let Some(cell) = &crate::blocks::table_layout(n).overflow {
                    flag(id, format!("{} · {cell}", n.name()), "Cell overflow")
                }
            } else if n.kind == Kind::Chart {
                let grid = crate::blocks::stored_grid(&n.text);
                if grid.len() < 2
                    || !(2..=5).contains(&grid[0].len())
                    || !crate::blocks::invalid_chart_cells(&grid).is_empty()
                    || grid
                        .iter()
                        .skip(1)
                        .any(|r| r.iter().all(|v| v.trim().is_empty()))
                {
                    flag(id, n.name(), "Chart data")
                }
            }
        }
    }
    out
}
pub fn export_pdf(deck: &Deck, path: &Path) -> Result<usize, String> {
    check(deck, path, "pdf")?;
    #[cfg(target_os = "macos")]
    {
        mac_pdf::export(deck, path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("PDF export is currently supported on macOS only".into())
    }
}

#[cfg(target_os = "macos")]
pub(crate) mod mac_pdf {
    use super::*;
    use crate::{blocks, framing, library};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use image::AnimationDecoder;
    use objc::{class, msg_send, sel, sel_impl};
    use std::{ffi::c_void, io::Cursor, os::unix::ffi::OsStrExt, ptr, sync::OnceLock};

    const SLIDE_W: f64 = 1280.0;
    const SLIDE_H: f64 = 720.0;
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: isize = 3;
    const K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;
    const K_CG_BITMAP_BYTE_ORDER_DEFAULT: u32 = 0;
    const K_CG_GRADIENT_DRAWS_BEFORE_START: u32 = 1;
    const K_CG_GRADIENT_DRAWS_AFTER_END: u32 = 2;
    const K_CT_FONT_BOLD_TRAIT: u32 = 1 << 1;
    const K_CT_FONT_ITALIC_TRAIT: u32 = 1 << 0;
    const K_CT_UNDERLINE_STYLE_SINGLE: i32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CFRange {
        location: isize,
        length: isize,
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFStringCreateWithBytes(
            alloc: *const c_void,
            bytes: *const u8,
            num_bytes: isize,
            encoding: u32,
            is_external_representation: bool,
        ) -> *const c_void;
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: *const c_void,
            buffer: *const u8,
            buf_len: isize,
            is_directory: bool,
        ) -> *const c_void;
        fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: isize)
        -> *const c_void;
        fn CFArrayCreate(
            allocator: *const c_void,
            values: *const *const c_void,
            num_values: isize,
            callbacks: *const c_void,
        ) -> *const c_void;
        fn CFNumberCreate(
            allocator: *const c_void,
            the_type: isize,
            value_ptr: *const c_void,
        ) -> *const c_void;
        fn CFAttributedStringCreateMutable(alloc: *const c_void, max_length: isize) -> *mut c_void;
        fn CFAttributedStringReplaceString(
            a_str: *mut c_void,
            range: CFRange,
            replacement: *const c_void,
        );
        fn CFAttributedStringSetAttribute(
            a_str: *mut c_void,
            range: CFRange,
            attr_name: *const c_void,
            value: *const c_void,
        );
        fn CFAttributedStringGetLength(a_str: *const c_void) -> isize;
        static kCFTypeArrayCallBacks: c_void;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGColorSpaceCreateDeviceRGB() -> *const c_void;
        fn CGColorCreate(space: *const c_void, components: *const f64) -> *const c_void;
        fn CGPDFContextCreateWithURL(
            url: *const c_void,
            media_box: *const CGRect,
            auxiliary_info: *const c_void,
        ) -> *mut c_void;
        fn CGPDFContextBeginPage(context: *mut c_void, page_info: *const c_void);
        fn CGPDFContextEndPage(context: *mut c_void);
        fn CGPDFContextClose(context: *mut c_void);
        fn CGContextRelease(c: *mut c_void);
        fn CGContextSaveGState(c: *mut c_void);
        fn CGContextRestoreGState(c: *mut c_void);
        fn CGContextTranslateCTM(c: *mut c_void, tx: f64, ty: f64);
        fn CGContextScaleCTM(c: *mut c_void, sx: f64, sy: f64);
        fn CGContextRotateCTM(c: *mut c_void, angle: f64);
        fn CGContextSetAlpha(c: *mut c_void, alpha: f64);
        fn CGContextBeginTransparencyLayer(c: *mut c_void, auxiliary_info: *const c_void);
        fn CGContextEndTransparencyLayer(c: *mut c_void);
        fn CGContextSetRGBFillColor(c: *mut c_void, r: f64, g: f64, b: f64, a: f64);
        fn CGContextSetRGBStrokeColor(c: *mut c_void, r: f64, g: f64, b: f64, a: f64);
        fn CGContextSetLineWidth(c: *mut c_void, width: f64);
        fn CGContextFillRect(c: *mut c_void, rect: CGRect);
        fn CGContextStrokeRect(c: *mut c_void, rect: CGRect);
        fn CGContextAddPath(c: *mut c_void, path: *const c_void);
        fn CGContextClipToRect(ctx: *mut c_void, rect: CGRect);
        fn CGPDFDocumentCreateWithURL(url: *const c_void) -> *const c_void;
        fn CGPDFDocumentGetNumberOfPages(doc: *const c_void) -> usize;
        fn CGPDFDocumentRelease(doc: *const c_void);
        fn CGContextClip(c: *mut c_void);
        fn CGContextFillPath(c: *mut c_void);
        fn CGContextStrokePath(c: *mut c_void);
        fn CGContextBeginPath(c: *mut c_void);
        fn CGContextMoveToPoint(c: *mut c_void, x: f64, y: f64);
        fn CGContextAddLineToPoint(c: *mut c_void, x: f64, y: f64);
        fn CGContextClosePath(c: *mut c_void);
        fn CGContextAddEllipseInRect(c: *mut c_void, rect: CGRect);
        fn CGPathCreateWithRoundedRect(
            rect: CGRect,
            corner_width: f64,
            corner_height: f64,
            transform: *const c_void,
        ) -> *const c_void;
        fn CGPathCreateWithRect(rect: CGRect, transform: *const c_void) -> *const c_void;
        fn CGPathRelease(path: *const c_void);
        fn CGGradientCreateWithColors(
            space: *const c_void,
            colors: *const c_void,
            locations: *const f64,
        ) -> *const c_void;
        fn CGContextDrawLinearGradient(
            c: *mut c_void,
            gradient: *const c_void,
            start_point: CGPoint,
            end_point: CGPoint,
            options: u32,
        );
        fn CGGradientRelease(gradient: *const c_void);
        fn CGDataProviderCreateWithCFData(data: *const c_void) -> *const c_void;
        fn CGImageCreate(
            width: usize,
            height: usize,
            bits_per_component: usize,
            bits_per_pixel: usize,
            bytes_per_row: usize,
            space: *const c_void,
            bitmap_info: u32,
            provider: *const c_void,
            decode: *const f64,
            should_interpolate: bool,
            intent: i32,
        ) -> *const c_void;
        fn CGImageRelease(image: *const c_void);
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits_per_component: usize,
            bytes_per_row: usize,
            space: *const c_void,
            bitmap_info: u32,
        ) -> *mut c_void;
        fn CGContextDrawImage(c: *mut c_void, rect: CGRect, image: *const c_void);
        fn CGContextSetTextMatrix(c: *mut c_void, t: CGAffineTransform);
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGAffineTransform {
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        tx: f64,
        ty: f64,
    }
    const IDENTITY: CGAffineTransform = CGAffineTransform {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    #[link(name = "CoreText", kind = "framework")]
    unsafe extern "C" {
        fn CTFontCreateWithName(
            name: *const c_void,
            size: f64,
            matrix: *const CGAffineTransform,
        ) -> *const c_void;
        fn CTFontCreateCopyWithSymbolicTraits(
            font: *const c_void,
            size: f64,
            matrix: *const CGAffineTransform,
            sym_trait_value: u32,
            sym_trait_mask: u32,
        ) -> *const c_void;
        fn CTTypesetterCreateWithAttributedString(attr: *const c_void) -> *const c_void;
        fn CTTypesetterSuggestLineBreak(
            typesetter: *const c_void,
            start: isize,
            width: f64,
        ) -> isize;
        fn CTTypesetterCreateLine(typesetter: *const c_void, range: CFRange) -> *const c_void;
        fn CTLineGetTypographicBounds(
            line: *const c_void,
            ascent: *mut f64,
            descent: *mut f64,
            leading: *mut f64,
        ) -> f64;
        fn CTLineCreateWithAttributedString(attr_string: *const c_void) -> *const c_void;
        fn CTLineGetOffsetForStringIndex(
            line: *const c_void,
            index: isize,
            secondary: *mut f64,
        ) -> f64;
        fn CTFontGetXHeight(font: *const c_void) -> f64;
        fn CTLineDraw(line: *const c_void, context: *mut c_void);
        static kCTFontAttributeName: *const c_void;
        static kCTForegroundColorAttributeName: *const c_void;
        static kCTUnderlineStyleAttributeName: *const c_void;
    }

    struct CfRef(*const c_void);
    impl Drop for CfRef {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    struct CgPath(*const c_void);
    impl Drop for CgPath {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CGPathRelease(self.0) };
            }
        }
    }

    struct CgImage(*const c_void);
    impl Drop for CgImage {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CGImageRelease(self.0) };
            }
        }
    }

    struct CgContext(*mut c_void);
    impl Drop for CgContext {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CGContextRelease(self.0) };
            }
        }
    }

    fn cf_string(s: &str) -> CfRef {
        unsafe {
            CfRef(CFStringCreateWithBytes(
                ptr::null(),
                s.as_ptr(),
                s.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
                false,
            ))
        }
    }

    fn rgb_f64(c: u32) -> (f64, f64, f64) {
        (
            ((c >> 16) & 0xff) as f64 / 255.0,
            ((c >> 8) & 0xff) as f64 / 255.0,
            (c & 0xff) as f64 / 255.0,
        )
    }

    fn cg_color(space: *const c_void, c: u32, a: f64) -> CfRef {
        let (r, g, b) = rgb_f64(c);
        let comps = [r, g, b, a];
        unsafe { CfRef(CGColorCreate(space, comps.as_ptr())) }
    }

    fn rect_of(x: f32, y: f32, w: f32, h: f32) -> CGRect {
        CGRect {
            origin: CGPoint {
                x: x as f64,
                y: y as f64,
            },
            size: CGSize {
                width: w as f64,
                height: h as f64,
            },
        }
    }

    fn rounded_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> CgPath {
        let radius = r.max(0.0).min(w.min(h) * 0.5) as f64;
        let rect = rect_of(x, y, w, h);
        unsafe {
            if radius > 0.01 {
                CgPath(CGPathCreateWithRoundedRect(
                    rect,
                    radius,
                    radius,
                    ptr::null(),
                ))
            } else {
                CgPath(CGPathCreateWithRect(rect, ptr::null()))
            }
        }
    }

    fn make_font(family: &str, size: f32, bold: bool, italic: bool) -> CfRef {
        let name = cf_string(family);
        let base = unsafe { CfRef(CTFontCreateWithName(name.0, size as f64, ptr::null())) };
        if base.0.is_null() {
            let fallback = cf_string("Helvetica Neue");
            return unsafe { CfRef(CTFontCreateWithName(fallback.0, size as f64, ptr::null())) };
        }
        let mut traits = 0u32;
        if bold {
            traits |= K_CT_FONT_BOLD_TRAIT;
        }
        if italic {
            traits |= K_CT_FONT_ITALIC_TRAIT;
        }
        if traits == 0 {
            return base;
        }
        let styled = unsafe {
            CfRef(CTFontCreateCopyWithSymbolicTraits(
                base.0,
                size as f64,
                ptr::null(),
                traits,
                traits,
            ))
        };
        if styled.0.is_null() { base } else { styled }
    }

    fn draw_paint(
        ctx: *mut c_void,
        space: *const c_void,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: u32,
        end: Option<u32>,
        angle_deg: f32,
    ) {
        if let Some(end_c) = end {
            let c0 = cg_color(space, color, 1.0);
            let c1 = cg_color(space, end_c, 1.0);
            let vals = [c0.0, c1.0];
            let arr = unsafe {
                CfRef(CFArrayCreate(
                    ptr::null(),
                    vals.as_ptr(),
                    2,
                    &kCFTypeArrayCallBacks as *const c_void,
                ))
            };
            let locs = [0.0f64, 1.0f64];
            let grad = unsafe { CGGradientCreateWithColors(space, arr.0, locs.as_ptr()) };
            if !grad.is_null() {
                let rad = (angle_deg - 90.0).to_radians() as f64;
                let (dx, dy) = (rad.cos(), rad.sin());
                let cx = x as f64 + w as f64 * 0.5;
                let cy = y as f64 + h as f64 * 0.5;
                let half = (w as f64 * dx.abs() + h as f64 * dy.abs()) * 0.5;
                let start = CGPoint {
                    x: cx - dx * half,
                    y: cy - dy * half,
                };
                let stop = CGPoint {
                    x: cx + dx * half,
                    y: cy + dy * half,
                };
                unsafe {
                    CGContextDrawLinearGradient(
                        ctx,
                        grad,
                        start,
                        stop,
                        K_CG_GRADIENT_DRAWS_BEFORE_START | K_CG_GRADIENT_DRAWS_AFTER_END,
                    );
                    CGGradientRelease(grad);
                }
            }
        } else {
            let (r, g, b) = rgb_f64(color);
            unsafe {
                CGContextSetRGBFillColor(ctx, r, g, b, 1.0);
                CGContextFillRect(ctx, rect_of(x, y, w, h));
            }
        }
    }

    pub(super) fn readable(encoded: &str) -> bool {
        STANDARD
            .decode(encoded)
            .ok()
            .and_then(|v| decode_rgba(&v))
            .is_some()
    }
    fn decode_rgba(data: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
        let reader = image::ImageReader::new(Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        if reader.format() == Some(image::ImageFormat::Gif) {
            let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(data)).ok()?;
            let mut frames = decoder.into_frames();
            let first = frames.next()?.ok()?;
            let buf = first.into_buffer();
            let (w, h) = buf.dimensions();
            return Some((buf.into_raw(), w, h));
        }
        let img = reader.decode().ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        Some((img.into_raw(), w, h))
    }

    fn make_cg_image_rgba_premul(
        space: *const c_void,
        premul: &[u8],
        w: u32,
        h: u32,
    ) -> Option<CgImage> {
        if w == 0 || h == 0 {
            return None;
        }
        let cf_data = unsafe {
            CfRef(CFDataCreate(
                ptr::null(),
                premul.as_ptr(),
                premul.len() as isize,
            ))
        };
        if cf_data.0.is_null() {
            return None;
        }
        let provider = unsafe { CfRef(CGDataProviderCreateWithCFData(cf_data.0)) };
        if provider.0.is_null() {
            return None;
        }
        let img = unsafe {
            CgImage(CGImageCreate(
                w as usize,
                h as usize,
                8,
                32,
                (w * 4) as usize,
                space,
                K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_DEFAULT,
                provider.0,
                ptr::null(),
                true,
                0,
            ))
        };
        (!img.0.is_null()).then_some(img)
    }

    fn make_cg_image_rgba(space: *const c_void, rgba: &[u8], w: u32, h: u32) -> Option<CgImage> {
        if w == 0 || h == 0 {
            return None;
        }
        let mut premul = rgba.to_vec();
        for px in premul.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a < 255 {
                px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            }
        }
        make_cg_image_rgba_premul(space, &premul, w, h)
    }

    fn draw_cg_image_upright(ctx: *mut c_void, img: *const c_void, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            CGContextSaveGState(ctx);
            CGContextTranslateCTM(ctx, x as f64, (y + h) as f64);
            CGContextScaleCTM(ctx, 1.0, -1.0);
            CGContextDrawImage(ctx, rect_of(0.0, 0.0, w, h), img);
            CGContextRestoreGState(ctx);
        }
    }

    fn draw_placed_image(
        ctx: *mut c_void,
        space: *const c_void,
        encoded: &str,
        placement: framing::Placement,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        let Ok(bytes) = STANDARD.decode(encoded) else {
            return;
        };
        let Some((rgba, iw, ih)) = decode_rgba(&bytes) else {
            return;
        };
        let Some(cg_img) = make_cg_image_rgba(space, &rgba, iw, ih) else {
            return;
        };
        let frame = framing::Frame {
            rect: [0.0, 0.0, w, h],
            ratio: (iw as f32 / ih.max(1) as f32).max(0.001),
        };
        let [ex, ey, ew, eh] = frame.extent(placement);
        if ew <= 0.1 || eh <= 0.1 {
            return;
        }
        if placement.mode == framing::Sizing::Tile {
            let mut tx = ex.rem_euclid(ew) - ew;
            while tx < w {
                let mut ty = ey.rem_euclid(eh) - eh;
                while ty < h {
                    draw_cg_image_upright(ctx, cg_img.0, x + tx, y + ty, ew, eh);
                    ty += eh;
                }
                tx += ew;
            }
        } else {
            draw_cg_image_upright(ctx, cg_img.0, x + ex, y + ey, ew, eh);
        }
    }

    fn clip_shape(ctx: *mut c_void, n: &Node, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            if let Some(mask) = &n.compound {
                let steps = (h * 2.0).round().clamp(64.0, 512.0) as usize;
                let row_h = h / steps as f32;
                CGContextBeginPath(ctx);
                for row in 0..steps {
                    let v = (row as f32 + 0.5) / steps as f32;
                    let py = y + row as f32 * row_h;
                    for (l, r) in mask.spans(v) {
                        let px = x + l.max(0.0) * w;
                        let pw = (r.min(1.0) - l.max(0.0)) * w;
                        if pw > 0.01 {
                            let path = rounded_path(px, py, pw, row_h + 0.25, 0.0);
                            CGContextAddPath(ctx, path.0);
                        }
                    }
                }
                CGContextClip(ctx);
            } else if n.kind.vector() {
                let pts = n.outline();
                if pts.len() >= 3 {
                    CGContextBeginPath(ctx);
                    for (i, [px, py]) in pts.iter().enumerate() {
                        if i == 0 {
                            CGContextMoveToPoint(ctx, (x + px) as f64, (y + py) as f64);
                        } else {
                            CGContextAddLineToPoint(ctx, (x + px) as f64, (y + py) as f64);
                        }
                    }
                    CGContextClosePath(ctx);
                    CGContextClip(ctx);
                }
            } else if n.kind == Kind::Ellipse {
                CGContextBeginPath(ctx);
                CGContextAddEllipseInRect(ctx, rect_of(x, y, w, h));
                CGContextClip(ctx);
            } else {
                let path = rounded_path(x, y, w, h, n.radius);
                CGContextAddPath(ctx, path.0);
                CGContextClip(ctx);
            }
        }
    }

    fn utf16_len(s: &str) -> isize {
        s.encode_utf16().count() as isize
    }

    fn draw_rich_text(
        ctx: *mut c_void,
        space: *const c_void,
        n: &Node,
        x: f32,
        y: f32,
        w: f32,
        _h: f32,
    ) {
        if n.text.is_empty() {
            return;
        }
        unsafe {
            let attr = CfRef(CFAttributedStringCreateMutable(ptr::null(), 0));
            let text_cf = cf_string(&n.text);
            CFAttributedStringReplaceString(
                attr.0 as *mut c_void,
                CFRange {
                    location: 0,
                    length: 0,
                },
                text_cf.0,
            );
            let total_len = CFAttributedStringGetLength(attr.0);
            let full = CFRange {
                location: 0,
                length: total_len,
            };

            let base_font = make_font(n.family_name(), n.font, n.bold, n.decoration & 2 != 0);
            CFAttributedStringSetAttribute(
                attr.0 as *mut c_void,
                full,
                kCTFontAttributeName,
                base_font.0,
            );
            let base_color = cg_color(space, n.color, 1.0);
            CFAttributedStringSetAttribute(
                attr.0 as *mut c_void,
                full,
                kCTForegroundColorAttributeName,
                base_color.0,
            );
            if n.decoration & 4 != 0 {
                let val = K_CT_UNDERLINE_STYLE_SINGLE;
                let num = CfRef(CFNumberCreate(
                    ptr::null(),
                    K_CF_NUMBER_SINT32_TYPE,
                    &val as *const i32 as *const c_void,
                ));
                CFAttributedStringSetAttribute(
                    attr.0 as *mut c_void,
                    full,
                    kCTUnderlineStyleAttributeName,
                    num.0,
                );
            }

            // Core Text draws underlines but requires custom strike painting.
            let mut strikes = Vec::new();
            let mut cursor = 0;
            for span in &n.spans {
                let start = span.start.min(n.text.len());
                let end = span.end.min(n.text.len());
                if end <= start {
                    continue;
                }
                let loc = utf16_len(&n.text[..start]);
                let len = utf16_len(&n.text[start..end]);
                let range = CFRange {
                    location: loc,
                    length: len,
                };
                if n.decoration & 8 != 0 && cursor < loc {
                    strikes.push((cursor..loc, n.color));
                }
                cursor = loc + len;
                if span.flags & 8 != 0 {
                    strikes.push((loc..cursor, span.color.unwrap_or(n.color)));
                }
                let sf = make_font(
                    n.family_name(),
                    n.font,
                    span.flags & 1 != 0,
                    span.flags & 2 != 0,
                );
                CFAttributedStringSetAttribute(
                    attr.0 as *mut c_void,
                    range,
                    kCTFontAttributeName,
                    sf.0,
                );
                if let Some(c) = span.color {
                    let sc = cg_color(space, c, 1.0);
                    CFAttributedStringSetAttribute(
                        attr.0 as *mut c_void,
                        range,
                        kCTForegroundColorAttributeName,
                        sc.0,
                    );
                }
                if span.flags & 4 != 0 {
                    let val = K_CT_UNDERLINE_STYLE_SINGLE;
                    let num = CfRef(CFNumberCreate(
                        ptr::null(),
                        K_CF_NUMBER_SINT32_TYPE,
                        &val as *const i32 as *const c_void,
                    ));
                    CFAttributedStringSetAttribute(
                        attr.0 as *mut c_void,
                        range,
                        kCTUnderlineStyleAttributeName,
                        num.0,
                    );
                }
            }

            if n.decoration & 8 != 0 && cursor < full.length {
                strikes.push((cursor..full.length, n.color));
            }
            let thickness = (n.font * 0.055).max(0.5);
            let strike_y = (CTFontGetXHeight(base_font.0) as f32 - thickness) * 0.5;
            let mut strikes = strikes.as_slice();

            // A Core Text frame drops the last line if its font metrics exceed
            // the editor's line height. Place baselines explicitly, as on canvas.
            let setter = CfRef(CTTypesetterCreateWithAttributedString(attr.0));
            let leading = n.leading() as f64;
            let mut top = y as f64;
            let mut index = 0;
            for paragraph in n.text.split('\n') {
                let end = index + utf16_len(paragraph);
                if index == end {
                    top += leading;
                }
                while index < end {
                    if top > SLIDE_H + n.font as f64 {
                        return;
                    }
                    let left = end - index;
                    let len = if n.modes[0] == crate::model::Mode::Hug {
                        left
                    } else {
                        let count = CTTypesetterSuggestLineBreak(setter.0, index, w.max(1.) as f64);
                        if count <= 0 { left } else { count.min(left) }
                    };
                    let line = CfRef(CTTypesetterCreateLine(
                        setter.0,
                        CFRange {
                            location: index,
                            length: len,
                        },
                    ));
                    let (mut ascent, mut descent) = (0., 0.);
                    let width = CTLineGetTypographicBounds(
                        line.0,
                        &mut ascent,
                        &mut descent,
                        ptr::null_mut(),
                    );
                    let shift = (w as f64 - width).max(0.)
                        * match n.justify {
                            1 => 0.5,
                            2 => 1.,
                            _ => 0.,
                        };
                    let baseline = top + (leading + ascent - descent) * 0.5;
                    CGContextSaveGState(ctx);
                    CGContextTranslateCTM(ctx, x as f64 + shift, baseline);
                    CGContextScaleCTM(ctx, 1., -1.);
                    CGContextSetTextMatrix(ctx, IDENTITY);
                    CTLineDraw(line.0, ctx);
                    while strikes.first().is_some_and(|(span, _)| span.end <= index) {
                        strikes = &strikes[1..];
                    }
                    for (span, color) in strikes {
                        if span.start >= index + len {
                            break;
                        }
                        let offset = |i| CTLineGetOffsetForStringIndex(line.0, i, ptr::null_mut());
                        let start = offset(span.start.max(index)) as f32;
                        let end = offset(span.end.min(index + len)) as f32;
                        let (r, g, b) = rgb_f64(*color);
                        CGContextSetRGBFillColor(ctx, r, g, b, 1.);
                        CGContextFillRect(
                            ctx,
                            rect_of(start.min(end), strike_y, (start - end).abs(), thickness),
                        );
                    }
                    CGContextRestoreGState(ctx);
                    index += len;
                    top += leading;
                }
                index = end + 1;
            }
        }
    }

    pub(crate) fn cell_lines(
        text: &str,
        font: f32,
        bold: bool,
        width: f32,
        limit: usize,
    ) -> (Vec<String>, bool) {
        if text.is_empty() {
            return (vec![], false);
        }
        unsafe {
            let attr = CfRef(CFAttributedStringCreateMutable(ptr::null(), 0));
            let cf = cf_string(text);
            CFAttributedStringReplaceString(
                attr.0 as *mut c_void,
                CFRange {
                    location: 0,
                    length: 0,
                },
                cf.0,
            );
            let len = CFAttributedStringGetLength(attr.0);
            let face = make_font("Helvetica Neue", font, bold, false);
            CFAttributedStringSetAttribute(
                attr.0 as *mut c_void,
                CFRange {
                    location: 0,
                    length: len,
                },
                kCTFontAttributeName,
                face.0,
            );
            let setter = CfRef(CTTypesetterCreateWithAttributedString(attr.0));
            let mut start = 0;
            let mut lines = vec![];
            let units: Vec<_> = text.encode_utf16().collect();
            while start < len && lines.len() < limit {
                let count =
                    CTTypesetterSuggestLineBreak(setter.0, start, width as f64).min(len - start);
                if count <= 0 {
                    break;
                }
                let line = CfRef(CTTypesetterCreateLine(
                    setter.0,
                    CFRange {
                        location: start,
                        length: count,
                    },
                ));
                let actual = CTLineGetTypographicBounds(
                    line.0,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                );
                let value =
                    String::from_utf16_lossy(&units[start as usize..(start + count) as usize]);
                lines.push(value.trim_end().to_owned());
                if actual > width as f64 + 0.5 && !value.ends_with(' ') {
                    break;
                }
                start += count;
            }
            (lines, start < len)
        }
    }

    fn draw_single_line(
        ctx: *mut c_void,
        space: *const c_void,
        text: &str,
        family: &str,
        size: f32,
        color: u32,
        bold: bool,
        x: f32,
        baseline_y: f32,
    ) {
        draw_label(
            ctx, space, text, family, size, color, bold, x, baseline_y, false,
        )
    }
    fn draw_label(
        ctx: *mut c_void,
        space: *const c_void,
        text: &str,
        family: &str,
        size: f32,
        color: u32,
        bold: bool,
        x: f32,
        baseline_y: f32,
        centered: bool,
    ) {
        if text.is_empty() {
            return;
        }
        unsafe {
            let attr = CfRef(CFAttributedStringCreateMutable(ptr::null(), 0));
            let cf = cf_string(text);
            CFAttributedStringReplaceString(
                attr.0 as *mut c_void,
                CFRange {
                    location: 0,
                    length: 0,
                },
                cf.0,
            );
            let full = CFRange {
                location: 0,
                length: CFAttributedStringGetLength(attr.0),
            };
            let font = make_font(family, size, bold, false);
            let col = cg_color(space, color, 1.0);
            CFAttributedStringSetAttribute(
                attr.0 as *mut c_void,
                full,
                kCTFontAttributeName,
                font.0,
            );
            CFAttributedStringSetAttribute(
                attr.0 as *mut c_void,
                full,
                kCTForegroundColorAttributeName,
                col.0,
            );
            let line = CfRef(CTLineCreateWithAttributedString(attr.0));
            CGContextSaveGState(ctx);
            let shift = if centered {
                CTLineGetTypographicBounds(
                    line.0,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                ) * 0.5
            } else {
                0.
            };
            CGContextTranslateCTM(ctx, x as f64 - shift, baseline_y as f64);
            CGContextScaleCTM(ctx, 1.0, -1.0);
            CGContextSetTextMatrix(ctx, IDENTITY);
            CTLineDraw(line.0, ctx);
            CGContextRestoreGState(ctx);
        }
    }

    fn draw_code_block(
        ctx: *mut c_void,
        space: *const c_void,
        n: &Node,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        unsafe {
            CGContextSaveGState(ctx);
            let clip = rounded_path(x, y, w, h, n.radius);
            CGContextAddPath(ctx, clip.0);
            CGContextClip(ctx);
            draw_paint(ctx, space, x, y, w, h, n.color, None, 0.0);

            let lines: Vec<&str> = n.text.split('\n').collect();
            let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
            let font = n
                .font
                .min(w / (cols as f32 * 0.61 + 4.0))
                .min(h / (lines.len() as f32 * 1.52 + 3.4));
            let lang = blocks::LANGS[n.variant.min(4) as usize];
            draw_single_line(
                ctx,
                space,
                lang,
                "Helvetica Neue",
                font * 0.76,
                0xb1bdce,
                false,
                x + font * 1.15,
                y + font * 1.9,
            );

            static TOKEN: OnceLock<regex::Regex> = OnceLock::new();
            let re = TOKEN.get_or_init(|| {
                regex::Regex::new(
                    r##""(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|//.*|#.*|\b\d+(?:\.\d+)?\b|\b[A-Za-z_]\w*\b"##,
                )
                .unwrap()
            });

            let line_h = font * 1.52;
            let start_y = y + font * 2.45;
            for (i, raw) in lines.iter().enumerate() {
                let ly = start_y + i as f32 * line_h;
                if n.highlight == i + 1 {
                    CGContextSetRGBFillColor(
                        ctx,
                        0x77 as f64 / 255.0,
                        0x9c as f64 / 255.0,
                        1.0,
                        0x38 as f64 / 255.0,
                    );
                    CGContextFillRect(ctx, rect_of(x, ly, w, line_h));
                }
                let text = raw.replace('\t', "    ");
                let num = format!("{:>3}", i + 1);
                draw_single_line(
                    ctx,
                    space,
                    &num,
                    "Menlo",
                    font,
                    0x8290a4,
                    false,
                    x + font * 0.4,
                    ly + font * 1.12,
                );
                let attr = CfRef(CFAttributedStringCreateMutable(ptr::null(), 0));
                let cf = cf_string(&text);
                CFAttributedStringReplaceString(
                    attr.0 as *mut c_void,
                    CFRange {
                        location: 0,
                        length: 0,
                    },
                    cf.0,
                );
                let full = CFRange {
                    location: 0,
                    length: CFAttributedStringGetLength(attr.0),
                };
                let mf = make_font("Menlo", font, false, false);
                let fg = cg_color(space, 0xe4e9f2, 1.0);
                CFAttributedStringSetAttribute(
                    attr.0 as *mut c_void,
                    full,
                    kCTFontAttributeName,
                    mf.0,
                );
                CFAttributedStringSetAttribute(
                    attr.0 as *mut c_void,
                    full,
                    kCTForegroundColorAttributeName,
                    fg.0,
                );
                if n.variant != 4 {
                    for m in re.find_iter(&text) {
                        let v = m.as_str();
                        let color = if v.starts_with(['\'', '"']) {
                            0xaddb92
                        } else if v.starts_with("//") || v.starts_with('#') {
                            0x818b9e
                        } else if v.as_bytes()[0].is_ascii_digit() {
                            0xffba78
                        } else if match n.variant {
                            0 => "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while",
                            1 => "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield",
                            2 => "as async await break case catch class const continue default else export extends false finally for from function if import in let new null of return static switch this throw true try typeof var while yield",
                            _ => "true false null",
                        }.split_ascii_whitespace().any(|k| k == v) {
                            0xd6acff
                        } else if text[m.end()..].starts_with(['(', '!']) {
                            0x84bfff
                        } else {
                            continue;
                        };
                        let range = CFRange {
                            location: utf16_len(&text[..m.start()]),
                            length: utf16_len(v),
                        };
                        let c = cg_color(space, color, 1.0);
                        CFAttributedStringSetAttribute(
                            attr.0 as *mut c_void,
                            range,
                            kCTForegroundColorAttributeName,
                            c.0,
                        );
                    }
                }
                let ct_line = CfRef(CTLineCreateWithAttributedString(attr.0));
                CGContextSaveGState(ctx);
                CGContextTranslateCTM(ctx, (x + font * 3.7) as f64, (ly + font * 1.12) as f64);
                CGContextScaleCTM(ctx, 1.0, -1.0);
                CGContextSetTextMatrix(ctx, IDENTITY);
                CTLineDraw(ct_line.0, ctx);
                CGContextRestoreGState(ctx);
            }
            CGContextRestoreGState(ctx);
        }
    }

    fn draw_table_block(
        ctx: *mut c_void,
        space: *const c_void,
        n: &Node,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        let layout = blocks::table_layout(n);
        let data = &layout.cells;
        let rows = data.len().max(1);
        let cols = data[0].len().max(1);
        let rh = h / rows as f32;
        let cw = w / cols as f32;
        let font = n.font.min(rh * 0.56).min(cw * 0.18);
        let (hr, hg, hb) = rgb_f64(n.color);
        let is_light_hdr = hr * 0.3 + hg * 0.59 + hb * 0.11 > 0.57;
        unsafe {
            CGContextSaveGState(ctx);
            let clip = rounded_path(x, y, w, h, n.radius);
            CGContextAddPath(ctx, clip.0);
            CGContextClip(ctx);
            draw_paint(ctx, space, x, y, w, h, 0xffffff, None, 0.0);
            for (i, r) in data.iter().enumerate() {
                let ry = y + i as f32 * rh;
                let bg = if i == 0 {
                    n.color
                } else if i % 2 == 1 || n.variant != 0 {
                    0xffffff
                } else {
                    0xf0f1f4
                };
                let fg = if i == 0 && !is_light_hdr {
                    0xffffff
                } else {
                    0x222328
                };
                draw_paint(ctx, space, x, ry, w, rh, bg, None, 0.0);
                for (j, cell) in r.iter().enumerate() {
                    let cx = x + j as f32 * cw;
                    if n.variant == 1 {
                        let (dr, dg, db) = rgb_f64(0xdddddf);
                        CGContextSetRGBStrokeColor(ctx, dr, dg, db, 1.0);
                        CGContextSetLineWidth(ctx, 1.0);
                        CGContextStrokeRect(ctx, rect_of(cx, ry, cw, rh));
                    }
                    CGContextSaveGState(ctx);
                    CGContextClipToRect(ctx, rect_of(cx, ry, cw, rh));
                    let line_h = font * 1.2;
                    let top = ry + (rh - line_h * cell.len() as f32) * 0.5;
                    for (line, value) in cell.iter().enumerate() {
                        draw_single_line(
                            ctx,
                            space,
                            value,
                            "Helvetica Neue",
                            font,
                            fg,
                            i == 0,
                            cx + font * 0.65,
                            top + line as f32 * line_h + font * 0.94,
                        );
                    }
                    CGContextRestoreGState(ctx);
                }
            }
            CGContextRestoreGState(ctx);
        }
    }

    fn draw_chart_block(
        ctx: *mut c_void,
        space: *const c_void,
        n: &Node,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        preset: usize,
    ) {
        let data = blocks::stored_grid(&n.text);
        let cols = data[0].len();
        let series_count = cols.saturating_sub(1).clamp(1, 4);
        let pal = blocks::series_palette(n.color, preset);
        let font = n.font.min(h / 10.0).min(w / 12.0);
        let mut hi = 0.0f32;
        let mut lo = 0.0f32;
        let series_vals: Vec<Vec<f32>> = data
            .iter()
            .skip(1)
            .map(|r| {
                (0..series_count)
                    .map(|s| {
                        let v = blocks::numeric(r.get(1 + s).map_or("0", String::as_str));
                        hi = hi.max(v);
                        lo = lo.min(v);
                        v
                    })
                    .collect()
            })
            .collect();
        let ratio = |v: f32| (v - lo) / if hi > lo { hi - lo } else { 1. };
        let count = series_vals.len().max(1) as f32;
        let multi = series_count > 1;
        let axis = if multi { font * 3.6 } else { 0. };
        let chart_w = w - font * 2.0 - axis;
        let top = y + font * if series_count > 1 { 2.9 } else { 3.1 };
        let chart_h = h
            - (top - y)
            - font
                * (1.7
                    + if multi {
                        series_count as f32 * 0.91
                    } else {
                        0.
                    });
        let zero = ratio(0.0);
        let y_at = |v: f32| top + (1.0 - v) * chart_h;
        let step = chart_w / count;

        unsafe {
            CGContextSaveGState(ctx);
            let clip = rounded_path(x, y, w, h, n.radius);
            CGContextAddPath(ctx, clip.0);
            CGContextClip(ctx);
            draw_paint(ctx, space, x, y, w, h, 0xffffff, None, 0.0);
            if series_count == 1 {
                let title = data[0].get(1).map_or("", String::as_str);
                draw_single_line(
                    ctx,
                    space,
                    title,
                    "Helvetica Neue",
                    font,
                    0x252631,
                    true,
                    x + font,
                    y + font * 1.6,
                );
            } else {
                let mut lx = x + font;
                for s in 0..series_count {
                    let name = data[0]
                        .get(1 + s)
                        .filter(|v| !v.trim().is_empty())
                        .map_or("Series", String::as_str);
                    let (sr, sg, sb) = rgb_f64(pal[s]);
                    CGContextSetRGBFillColor(ctx, sr, sg, sb, 1.0);
                    let dot = (font * 0.45).max(5.0);
                    CGContextBeginPath(ctx);
                    CGContextAddEllipseInRect(ctx, rect_of(lx, y + font * 0.9, dot, dot));
                    CGContextFillPath(ctx);
                    lx += dot + font * 0.35;
                    draw_single_line(
                        ctx,
                        space,
                        name,
                        "Helvetica Neue",
                        font * 0.72,
                        0x3a3d4a,
                        true,
                        lx,
                        y + font * 1.4,
                    );
                    lx += (name.chars().count() as f32) * font * 0.42 + font * 1.0;
                }
            }
            if n.variant != 2 {
                let (gr, gg, gb) = rgb_f64(0xe5e7ee);
                CGContextSetRGBFillColor(ctx, gr, gg, gb, 1.0);
                let ticks = if multi { 2 } else { 3 };
                for j in 0..=ticks {
                    let yy = top + j as f32 * chart_h / ticks as f32;
                    if multi {
                        let label = blocks::tick(lo, hi, j, &n.unit);
                        let size = blocks::fit_label(&label, font * 0.65, axis - font * 0.4);
                        draw_single_line(
                            ctx,
                            space,
                            &label,
                            "Helvetica Neue",
                            size,
                            0x686b78,
                            false,
                            x + font,
                            yy + size * 0.34,
                        );
                    }
                    CGContextFillRect(ctx, rect_of(x + font + axis, yy, chart_w, 1.));
                }
            }
            let mut polylines: Vec<(u32, Vec<(f32, f32)>)> =
                (0..series_count).map(|s| (pal[s], vec![])).collect();
            for (i, row_vals) in series_vals.iter().enumerate() {
                let label = data[i + 1][0].as_str();
                if n.variant == 2 {
                    let row_h = (h - font * 3.0) / count;
                    let bar_area = row_h * 0.72;
                    let sub_h = (bar_area / series_count as f32).max(2.0);
                    let f = (font * 0.8).min(row_h * 0.56);
                    let yy = y + font * 2.35 + row_h * i as f32;
                    let bar_w = w * 0.58;
                    draw_single_line(
                        ctx,
                        space,
                        label,
                        "Helvetica Neue",
                        f,
                        0x454954,
                        false,
                        x + font,
                        yy + f,
                    );
                    for s in 0..series_count {
                        let v = ratio(row_vals[s]);
                        let (sr, sg, sb) = rgb_f64(pal[s]);
                        CGContextSetRGBFillColor(ctx, sr, sg, sb, 1.0);
                        let bw = bar_w * (v - zero).abs();
                        let bx = x + w * 0.26 + v.min(zero) * bar_w;
                        let sy = yy + s as f32 * sub_h;
                        let p = rounded_path(
                            bx,
                            sy,
                            bw,
                            (sub_h - if series_count > 1 { 2.0 } else { 0.0 }).max(2.0),
                            f * 0.18,
                        );
                        CGContextAddPath(ctx, p.0);
                        CGContextFillPath(ctx);
                        let caption = blocks::format_metric(&data[i + 1][s + 1], &n.unit);
                        let size = blocks::fit_label(&caption, f.min(sub_h * 0.78), w * 0.135);
                        draw_single_line(
                            ctx,
                            space,
                            &caption,
                            "Helvetica Neue",
                            size,
                            0x20201f,
                            false,
                            x + w * 0.855,
                            sy + size,
                        );
                    }
                } else {
                    let px = x + font + axis + (i as f32 + 0.5) * step;
                    let f = (font * 0.76).min(step * 0.26);
                    let group_w = step * 0.72;
                    let sub_w = group_w / series_count as f32;
                    for s in 0..series_count {
                        let v = ratio(row_vals[s]);
                        let py = y_at(v);
                        let (sr, sg, sb) = rgb_f64(pal[s]);
                        let sx = if series_count == 1 {
                            px
                        } else {
                            px - group_w * 0.5 + (s as f32 + 0.5) * sub_w
                        };
                        if n.variant == 0 {
                            let bw = if series_count == 1 {
                                step * 0.62
                            } else {
                                (sub_w - 2.0).max(2.0)
                            };
                            let base = y_at(zero);
                            CGContextSetRGBFillColor(ctx, sr, sg, sb, 1.0);
                            let p = rounded_path(
                                sx - bw * 0.5,
                                py.min(base),
                                bw,
                                (py - base).abs(),
                                f * 0.18,
                            );
                            CGContextAddPath(ctx, p.0);
                            CGContextFillPath(ctx);
                        } else {
                            polylines[s].1.push((px, py));
                            let r = f * 0.22;
                            CGContextSetRGBFillColor(ctx, sr, sg, sb, 1.0);
                            CGContextBeginPath(ctx);
                            CGContextAddEllipseInRect(
                                ctx,
                                rect_of(px - r, py - r, r * 2.0, r * 2.0),
                            );
                            CGContextFillPath(ctx);
                        }
                        let caption = blocks::format_metric(&data[i + 1][s + 1], &n.unit);
                        let size = blocks::fit_label(
                            &caption,
                            if multi { f.min(font * 0.68) } else { f },
                            step * 0.94,
                        );
                        let baseline = if multi {
                            top + chart_h + font * (1.25 + s as f32 * 0.91) + size
                        } else {
                            py - f * 0.6
                        };
                        draw_label(
                            ctx,
                            space,
                            &caption,
                            "Helvetica Neue",
                            size,
                            if multi {
                                blocks::label_ink(pal[s])
                            } else {
                                0x20201f
                            },
                            false,
                            px,
                            baseline,
                            true,
                        );
                    }
                    draw_label(
                        ctx,
                        space,
                        label,
                        "Helvetica Neue",
                        blocks::fit_label(label, f, step * 0.94),
                        0x686b78,
                        false,
                        px,
                        top + chart_h + font * 1.03,
                        true,
                    );
                }
            }
            for (c, pts) in polylines {
                if pts.len() > 1 {
                    let (cr, cg, cb) = rgb_f64(c);
                    CGContextSetRGBStrokeColor(ctx, cr, cg, cb, 1.0);
                    CGContextSetLineWidth(ctx, (font * 0.14) as f64);
                    CGContextBeginPath(ctx);
                    for (i, &(px, py)) in pts.iter().enumerate() {
                        if i == 0 {
                            CGContextMoveToPoint(ctx, px as f64, py as f64);
                        } else {
                            CGContextAddLineToPoint(ctx, px as f64, py as f64);
                        }
                    }
                    CGContextStrokePath(ctx);
                }
            }
            CGContextRestoreGState(ctx);
        }
    }

    #[allow(unexpected_cfgs)]
    fn draw_icon(ctx: *mut c_void, space: *const c_void, n: &Node, x: f32, y: f32, w: f32, h: f32) {
        let bytes = library::svg_bytes(&n.text);
        let colored = bytes.is_some() && library::colored(&n.text);
        let bytes = bytes.as_deref().unwrap_or(library::FALLBACK_SVG);
        let side = w.min(h);
        let px_side = ((side * 3.0).ceil() as usize).clamp(64, 512);
        let mut rgba = vec![0u8; px_side * px_side * 4];
        unsafe {
            let ns_data: *mut objc::runtime::Object =
                msg_send![class!(NSData), dataWithBytes: bytes.as_ptr() length: bytes.len()];
            if ns_data.is_null() {
                return;
            }
            let ns_img: *mut objc::runtime::Object = msg_send![class!(NSImage), alloc];
            let ns_img: *mut objc::runtime::Object = msg_send![ns_img, initWithData: ns_data];
            if ns_img.is_null() {
                return;
            }
            let cg_img: *const c_void = msg_send![
                ns_img,
                CGImageForProposedRect: ptr::null_mut::<CGRect>()
                context: ptr::null_mut::<c_void>()
                hints: ptr::null_mut::<c_void>()
            ];
            if !cg_img.is_null() {
                let bmp = CgContext(CGBitmapContextCreate(
                    rgba.as_mut_ptr() as *mut c_void,
                    px_side,
                    px_side,
                    8,
                    px_side * 4,
                    space,
                    K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_DEFAULT,
                ));
                if !bmp.0.is_null() {
                    CGContextDrawImage(
                        bmp.0,
                        rect_of(0.0, 0.0, px_side as f32, px_side as f32),
                        cg_img,
                    );
                }
            }
            let _: () = msg_send![ns_img, release];
        }
        if !colored {
            let (tr, tg, tb) = (
                ((n.color >> 16) & 0xff) as u32,
                ((n.color >> 8) & 0xff) as u32,
                (n.color & 0xff) as u32,
            );
            for p in rgba.chunks_exact_mut(4) {
                let a = p[3] as u32;
                p[0] = ((tr * a + 127) / 255) as u8;
                p[1] = ((tg * a + 127) / 255) as u8;
                p[2] = ((tb * a + 127) / 255) as u8;
            }
        }
        let Some(final_img) =
            make_cg_image_rgba_premul(space, &rgba, px_side as u32, px_side as u32)
        else {
            return;
        };
        let ix = x + (w - side) * 0.5;
        let iy = y + (h - side) * 0.5;
        draw_cg_image_upright(ctx, final_img.0, ix, iy, side, side);
    }

    #[derive(Clone, Copy)]
    pub enum Part {
        Slide,
        Background,
        Object(usize),
    }

    pub fn raster(
        s: &Slide,
        preset: usize,
        part: Part,
        bounds: [f32; 4],
    ) -> Result<Vec<u8>, String> {
        let [x, y, w, h] = bounds;
        let scale = 2.0;
        let width = (w * scale).ceil() as usize;
        let height = (h * scale).ceil() as usize;
        if width == 0 || height == 0 || width > 2560 || height > 1440 {
            return Err("Invalid slide crop".into());
        }
        let mut pixels = vec![0u8; width * height * 4];
        unsafe {
            let space = CfRef(CGColorSpaceCreateDeviceRGB());
            if space.0.is_null() {
                return Err("Could not create RGB space".into());
            }
            let ctx = CgContext(CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                space.0,
                K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST,
            ));
            if ctx.0.is_null() {
                return Err("Cannot allocate slide bitmap".into());
            }
            CGContextScaleCTM(ctx.0, scale as f64, scale as f64);
            CGContextTranslateCTM(
                ctx.0,
                -x as f64,
                y as f64 + height as f64 / scale as f64 - SLIDE_H,
            );
            draw_slide(ctx.0, space.0, s, preset, part);
        }
        // Core Graphics premultiplies colour. PNG stores straight alpha.
        for px in pixels.chunks_exact_mut(4) {
            let a = u32::from(px[3]);
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        use image::ImageEncoder;
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                &pixels,
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
        Ok(png)
    }

    fn draw_slide(ctx: *mut c_void, space: *const c_void, s: &Slide, preset: usize, part: Part) {
        unsafe {
            CGContextSaveGState(ctx);
            CGContextTranslateCTM(ctx, 0.0, SLIDE_H);
            CGContextScaleCTM(ctx, 1.0, -1.0);

            if !matches!(part, Part::Object(_)) {
                draw_paint(
                    ctx,
                    space,
                    0.0,
                    0.0,
                    SLIDE_W as f32,
                    SLIDE_H as f32,
                    s.bg,
                    s.fill.end,
                    s.fill.angle,
                );
                if let Some(encoded) = &s.fill.image {
                    draw_placed_image(
                        ctx,
                        space,
                        encoded,
                        s.fill.placement,
                        0.0,
                        0.0,
                        SLIDE_W as f32,
                        SLIDE_H as f32,
                    );
                }
            }
            for (i, n) in s.nodes.iter().enumerate() {
                if matches!(part, Part::Background) || matches!(part,Part::Object(j) if i!=j) {
                    continue;
                }
                if s.blocked(n.id, false) {
                    continue;
                }
                let alpha = s.alpha(n);
                if alpha <= 0.001 {
                    continue;
                }
                let [x, y, w, h] = s.world(n);
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                CGContextSaveGState(ctx);
                let layered = alpha < 0.999;
                if layered {
                    CGContextSetAlpha(ctx, alpha as f64);
                    CGContextBeginTransparencyLayer(ctx, ptr::null());
                }

                match n.kind {
                    Kind::Icon => draw_icon(ctx, space, n, x, y, w, h),
                    Kind::Text => draw_rich_text(ctx, space, n, x, y, w, h),
                    Kind::Code => draw_code_block(ctx, space, n, x, y, w, h),
                    Kind::Table => draw_table_block(ctx, space, n, x, y, w, h),
                    Kind::Chart => draw_chart_block(ctx, space, n, x, y, w, h, preset),
                    _ => {
                        if let Some(encoded) = &n.fill.image {
                            // Rotate mask outline while keeping photo orientation upright.
                            CGContextSaveGState(ctx);
                            let [vx, vy, vw, vh] = s.visible_bounds(n);
                            if n.rotation != 0.0 {
                                let cx = (x + w * 0.5) as f64;
                                let cy = (y + h * 0.5) as f64;
                                CGContextTranslateCTM(ctx, cx, cy);
                                CGContextRotateCTM(ctx, n.rotation.to_radians() as f64);
                                clip_shape(ctx, n, -w * 0.5, -h * 0.5, w, h);
                                CGContextRotateCTM(ctx, -(n.rotation.to_radians() as f64));
                                CGContextTranslateCTM(ctx, -cx, -cy);
                            } else {
                                clip_shape(ctx, n, x, y, w, h);
                            }
                            draw_placed_image(
                                ctx,
                                space,
                                encoded,
                                n.fill.placement,
                                vx,
                                vy,
                                vw,
                                vh,
                            );
                            CGContextRestoreGState(ctx);
                        } else if n.color != 0 || n.kind != Kind::Frame || n.fill.end.is_some() {
                            CGContextSaveGState(ctx);
                            CGContextTranslateCTM(ctx, (x + w * 0.5) as f64, (y + h * 0.5) as f64);
                            CGContextRotateCTM(ctx, n.rotation.to_radians() as f64);
                            let (left, top) = (-w * 0.5, -h * 0.5);
                            clip_shape(ctx, n, left, top, w, h);
                            let [px, py, pw, ph] = if n.kind.linear() {
                                n.contour_bounds(left, top, 0.)
                            } else {
                                [left, top, w, h]
                            };
                            draw_paint(
                                ctx,
                                space,
                                px,
                                py,
                                pw,
                                ph,
                                n.color,
                                n.fill.end,
                                n.fill.angle,
                            );
                            CGContextRestoreGState(ctx);
                        }
                    }
                }

                if layered {
                    CGContextEndTransparencyLayer(ctx);
                }
                CGContextRestoreGState(ctx);
            }
            CGContextRestoreGState(ctx);
        }
    }

    pub fn export(deck: &Deck, path: &Path) -> Result<usize, String> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let tmp = tempfile::Builder::new()
            .prefix(".deck-export-")
            .suffix(".pdf")
            .tempfile_in(parent)
            .map_err(|e| e.to_string())?;
        let tmp_bytes = tmp.path().as_os_str().as_bytes();
        let url = unsafe {
            CfRef(CFURLCreateFromFileSystemRepresentation(
                ptr::null(),
                tmp_bytes.as_ptr(),
                tmp_bytes.len() as isize,
                false,
            ))
        };
        if url.0.is_null() {
            return Err("Could not create PDF destination URL".into());
        }
        let media = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: SLIDE_W,
                height: SLIDE_H,
            },
        };
        let pdf_ctx = unsafe { CgContext(CGPDFContextCreateWithURL(url.0, &media, ptr::null())) };
        if pdf_ctx.0.is_null() {
            return Err("Could not create PDF context".into());
        }
        let space = unsafe { CfRef(CGColorSpaceCreateDeviceRGB()) };
        let visible: Vec<&Slide> = deck.slides.iter().filter(|s| !s.hidden).collect();
        let pages = visible;
        for slide in &pages {
            unsafe {
                CGPDFContextBeginPage(pdf_ctx.0, ptr::null());
            }
            draw_slide(pdf_ctx.0, space.0, slide, deck.preset, Part::Slide);
            unsafe {
                CGPDFContextEndPage(pdf_ctx.0);
            }
        }
        unsafe {
            CGPDFContextClose(pdf_ctx.0);
        }
        let count = pages.len();
        tmp.as_file().sync_all().map_err(|e| e.to_string())?;
        if tmp.as_file().metadata().map_err(|e| e.to_string())?.len() < 64 {
            return Err("PDF could not be written".into());
        }
        unsafe {
            let doc = CGPDFDocumentCreateWithURL(url.0);
            if doc.is_null() {
                return Err("Cannot reopen the exported PDF".into());
            }
            let actual = CGPDFDocumentGetNumberOfPages(doc);
            CGPDFDocumentRelease(doc);
            if actual != count {
                return Err("Incomplete PDF. Original file preserved.".into());
            }
        }
        tmp.persist(path).map_err(|e| e.to_string())?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::export_pdf;
    use crate::{
        boolean,
        model::{Kind, Node, demo},
        showcase,
    };

    #[test]
    #[cfg(target_os = "macos")]
    fn tight_title_keeps_both_lines_and_last_word() {
        use super::mac_pdf::{Part, raster};
        let mut slide = demo().slides.remove(0);
        let mut title = Node::new(Kind::Text, [0., 0., 240., 150.], 0);
        title.text = "Hello\nHello".into();
        title.serif = true;
        title.font = 92.;
        title.line_pct = 90;
        title.format_text(6..11, 2);
        slide.nodes = vec![title];
        let png = raster(&slide, 0, Part::Object(0), [0., 0., 300., 190.]).unwrap();
        let rgba = image::load_from_memory(&png).unwrap().into_rgba8();
        for mid in [80, 248] {
            assert!(
                (mid - 45..mid + 45).any(|y| (180..520).any(|x| rgba.get_pixel(x, y)[3] > 128)),
                "missing ink in line at {mid}"
            );
        }
    }

    #[test]
    fn export_studio_demo_produces_13_page_pdf() {
        let mut d = showcase::build();
        for s in &mut d.slides {
            s.layout(|n| [n.rect[2].max(80.), n.rect[3].max(32.)]);
        }
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("demo.pdf");
        let pages = export_pdf(&d, &out).unwrap();
        assert_eq!(pages, 13);
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(
            bytes.len() > 10_000,
            "unexpectedly small PDF: {}",
            bytes.len()
        );
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("%%EOF"));
        assert!(text.contains("/Count 13"), "missing /Count 13 in PDF");
    }

    #[test]
    fn export_skips_hidden_slides_and_handles_gif_masks_cyrillic_blocks() {
        let mut d = demo();
        d.slides[1].hidden = true;
        // Rotated shape + gradient + opacity + Cyrillic styled text
        d.slides[0].nodes[0].text = "Привет, мир! Deck Studio".into();
        d.slides[0].nodes[0].color = 0x20201f;
        let mut grad = Node::new(Kind::Rectangle, [100., 300., 220., 120.], 0xf4512a);
        grad.fill.end = Some(0x397bf6);
        grad.fill.angle = 135.;
        grad.rotation = 30.;
        grad.opacity = 0.5;
        d.slides[0].nodes.push(grad);

        // Compound boolean shape
        let a = Node::new(Kind::Rectangle, [380., 320., 100., 100.], 0x112233);
        let b = Node::new(Kind::Ellipse, [420., 360., 100., 100.], 0x445566);
        let (aid, bid) = (a.id, b.id);
        d.slides[0].nodes.extend([a, b]);
        let _ = d.slides[0].combine(&[aid, bid], boolean::Op::Subtract);

        // Iconify icon + Code + Table + Chart on slide 2
        let mut icon = Node::new(Kind::Icon, [600., 100., 64., 64.], 0x0055ff);
        icon.text = "lucide/heart".into();
        let mut code = Node::new(Kind::Code, [60., 100., 400., 200.], 0x191b22);
        code.init_block();
        code.highlight = 2;
        let mut table = Node::new(Kind::Table, [500., 220., 420., 200.], 0x224488);
        table.init_block();
        table.text = "Имя\tЗначение\nАльфа\t10\nБета\t25".into();
        let mut chart = Node::new(Kind::Chart, [60., 360., 420., 240.], 0xf4512a);
        chart.init_block();
        d.slides[2].nodes.extend([icon, code, table, chart]);

        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("rich.pdf");
        let pages = export_pdf(&d, &out).unwrap();
        assert_eq!(pages, 2);
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(String::from_utf8_lossy(&bytes).contains("/Count 2"));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod reliability {
    use super::*;

    #[test]
    fn price_strike_decorates_only_the_selected_range() {
        use mac_pdf::{Part, raster};
        let mut slide = crate::model::demo().slides.remove(0);
        slide.inset = [0.; 4];
        let mut price = Node::new(Kind::Text, [0., 0., 420., 90.], 0);
        let old_price = "1000 ₽";
        price.text = format!("{old_price} 700 ₽");
        price.font = 56.;
        let mut render = |n: &Node| {
            slide.nodes = vec![n.clone()];
            let png = raster(&slide, 0, Part::Object(0), [0., 0., 420., 90.]).unwrap();
            image::load_from_memory(&png).unwrap().into_rgba8()
        };
        let unmarked = render(&price);
        price.format_text(0..old_price.len(), 8);
        let old_marked = render(&price);
        price.format_text(0..0, 8);
        let all_marked = render(&price);
        price.format_text(old_price.len()..price.text.len(), 8);
        assert_eq!(render(&price), old_marked);

        let changed_columns = |image: &image::RgbaImage| {
            (0..image.width())
                .filter(|&x| {
                    (0..image.height()).any(|y| image.get_pixel(x, y) != unmarked.get_pixel(x, y))
                })
                .collect::<Vec<_>>()
        };
        let old = changed_columns(&old_marked);
        let all = changed_columns(&all_marked);
        assert!(old.len() > 200 && old[0] < 4, "missing old-price strike");
        assert!(all.last().unwrap() - old.last().unwrap() > 200);
        assert!(old.iter().all(|x| all.contains(x)));
    }

    #[test]
    fn missing_icon_warns_at_its_layer_and_renders_the_placeholder() {
        let mut deck = crate::model::demo();
        deck.slides.truncate(1);
        let mut icon = Node::new(Kind::Icon, [20., 20., 48., 48.], 0x125ba9);
        icon.text = "unknown/example".into();
        let id = icon.id;
        deck.slides[0].nodes = vec![icon];
        let warnings = issues(&deck, None);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].kind, MISSING_ICON);
        assert_eq!(warnings[0].id, Some(id));
        assert_eq!(warnings[0].page, 0);

        let bounds = deck.slides[0].world(&deck.slides[0].nodes[0]);
        let png = mac_pdf::raster(&deck.slides[0], 0, mac_pdf::Part::Object(0), bounds).unwrap();
        let rgba = image::load_from_memory(&png).unwrap().into_rgba8();
        assert!(
            rgba.pixels()
                .any(|pixel| pixel.0 == [0x12, 0x5b, 0xa9, 255])
        );
        assert!(rgba.pixels().any(|pixel| pixel.0[3] == 0));
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            export_pdf(&deck, &dir.path().join("placeholder.pdf")).unwrap(),
            1
        );
    }

    #[test]
    fn table_wrap_and_refuse_clipping() {
        let mut d = crate::model::demo();
        d.slides.truncate(1);
        let mut n = Node::new(Kind::Table, [100., 170., 1080., 300.], 0x222222);
        n.init_block();
        n.text="Статья\tПлан\tФакт\nРасходы на продвижение и поддержку партнёрской сети\t125 000\t90 000\nПоддержка\t520 000\t489 100".into();
        let layout = crate::blocks::table_layout(&n);
        assert!(layout.overflow.is_none());
        assert_eq!(layout.cells[1][0].len(), 2);
        assert_eq!(layout.cells[1][1], ["125 000"]);
        n.rect[3] = 105.;
        d.slides[0].nodes = vec![n];
        let warnings = issues(&d, None);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].label.ends_with("A2"));
        assert!(issues(&d, Some(&[])).is_empty());
    }
    #[test]
    fn invalid_media_never_replaces_a_good_export() {
        let mut d = crate::model::demo();
        d.slides.truncate(1);
        d.slides[0].fill.image = Some(std::sync::Arc::new("bm90YW5pbWFnZQ==".into()));
        let tmp = tempfile::tempdir().unwrap();
        for mode in [None, Some(false), Some(true)] {
            let path = tmp.path().join(if mode.is_some() {
                "existing.pptx"
            } else {
                "existing.pdf"
            });
            std::fs::write(&path, b"previous").unwrap();
            let result = match mode {
                None => export_pdf(&d, &path),
                Some(edit) => crate::pptx::export(&d, &path, edit),
            };
            assert!(result.unwrap_err().contains("Replace image"));
            assert_eq!(std::fs::read(path).unwrap(), b"previous");
        }
    }
    #[test]
    fn units_and_proportional_values_survive_all_chart_types() {
        let mut d = crate::model::demo();
        d.slides.truncate(1);
        let mut n = Node::new(Kind::Chart, [100., 100., 1080., 520.], 0x2166ee);
        n.init_block();
        for mode in 0..3 {
            n.variant = mode;
            let mut images = vec![];
            for (val, unit) in [("1", "%"), ("1", "$"), ("1000", "$")] {
                n.unit = unit.into();
                n.text = format!("Q\tPlan\tActual\nQ1\t-{val}\t{val}\nQ2\t{val}\t0");
                d.slides[0].nodes = vec![n.clone()];
                images.push(
                    mac_pdf::raster(&d.slides[0], 0, mac_pdf::Part::Slide, [0., 0., 1280., 720.])
                        .unwrap(),
                );
            }
            assert!(images[0] != images[1] && images[1] != images[2]);
        }
    }
}
