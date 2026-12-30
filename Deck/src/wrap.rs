// Only called during an active horizontal inspector drag.
#[cfg(target_os = "macos")]
pub fn wrap_x() -> f32 {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    struct Rect {
        origin: Point,
        size: Point,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *const c_void;
        fn CGEventGetLocation(event: *const c_void) -> Point;
        fn CGGetDisplaysWithPoint(point: Point, max: u32, ids: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayBounds(id: u32) -> Rect;
        fn CGWarpMouseCursorPosition(point: Point) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(value: *const c_void);
    }
    // CoreGraphics uses global display points. Read and release the owned event
    // before moving the cursor. Never warp across a shared monitor boundary.
    unsafe {
        let event = CGEventCreate(std::ptr::null());
        if event.is_null() {
            return 0.;
        }
        let p = CGEventGetLocation(event);
        CFRelease(event);
        let mut id = 0;
        let mut count = 0;
        if CGGetDisplaysWithPoint(p, 1, &mut id, &mut count) != 0 || count == 0 {
            return 0.;
        }
        let r = CGDisplayBounds(id);
        let Some((x, outside)) = destination(p.x, r.origin.x, r.size.x) else {
            return 0.;
        };
        if CGGetDisplaysWithPoint(Point { x: outside, y: p.y }, 1, &mut id, &mut count) != 0
            || count > 0
        {
            return 0.;
        }
        if CGWarpMouseCursorPosition(Point { x, y: p.y }) == 0 {
            (p.x - x) as f32
        } else {
            0.
        }
    }
}
#[cfg(not(target_os = "macos"))]
pub fn wrap_x() -> f32 {
    0.
}
fn destination(x: f64, left: f64, width: f64) -> Option<(f64, f64)> {
    let right = left + width;
    if x <= left + 1. {
        Some((right - 6., left - 1.))
    } else if x >= right - 2. {
        Some((left + 6., right + 1.))
    } else {
        None
    }
}
#[test]
fn wraps_without_value_jump() {
    for (x, left) in [(0., 0.), (-1., -1440.), (1439., 0.)] {
        let (new_x, _) = destination(x, left, 1440.).unwrap();
        let delta = x - new_x;
        assert_eq!(new_x + delta, x);
        assert!(destination(new_x, left, 1440.).is_none());
    }
}
