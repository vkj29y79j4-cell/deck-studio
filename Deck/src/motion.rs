// Time along a cubic Bézier is its x coordinate, not the curve parameter.
fn curve(t: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if t <= 0. || t >= 1. {
        return t.clamp(0., 1.);
    }
    let cubic = |u: f32, a: f32, b: f32| {
        let v = 1. - u;
        3. * v * u * (v * a + u * b) + u * u * u
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..16 {
        let u = (lo + hi) * 0.5;
        if cubic(u, x1, x2) < t { lo = u } else { hi = u }
    }
    cubic((lo + hi) * 0.5, y1, y2)
}
pub fn panel(t: f32) -> f32 {
    curve(t, [0.22, 0.82, 0.24, 1.])
}
pub fn slide(t: f32) -> f32 {
    curve(t, [0.42, 0., 0.22, 1.])
}
pub fn word(travel: f32, index: usize, count: usize, lift: bool) -> f32 {
    let spread = if lift || count < 2 { 0. } else { 0.22 };
    let delay = spread * index as f32 / count.saturating_sub(1).max(1) as f32;
    let entering = travel > 0.;
    let elapsed = if entering { 1. - travel } else { -travel };
    let phase = ((elapsed - delay) / (1. - spread)).clamp(0., 1.);
    let p = curve(phase, [0.36, 0., 0.3, 1.]);
    if entering { 1. - p } else { -p }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curves_settle_without_overshoot() {
        for ease in [panel, slide] {
            assert_eq!(ease(0.), 0.);
            assert_eq!(ease(1.), 1.);
            for i in 1..=100 {
                assert!(ease(i as f32 / 100.) >= ease((i - 1) as f32 / 100.))
            }
            assert!(ease(0.99) > 0.999);
        }
        assert!(word(0.65, 0, 4, false) < word(0.65, 3, 4, false));
        assert_eq!(word(0.65, 0, 4, true), word(0.65, 3, 4, true));
        assert!(word(0.01, 3, 4, false) < 0.001);
        assert!(word(-0.01, 0, 4, false).abs() < 0.001);
    }
}

use std::time::Instant;
/// A pair always uses the later slide's transition, including when rewinding.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub lower: usize,
    pub upper: usize,
    pub forward: bool,
    start: Instant,
    phase: f32,
    duration: f32,
}
impl Flight {
    pub fn new(lower: usize, upper: usize, forward: bool, duration: f32, start: Instant) -> Self {
        Self {
            lower,
            upper,
            forward,
            start,
            phase: if forward { 0. } else { 1. },
            duration: duration.max(0.001),
        }
    }
    pub fn sample(self, now: Instant) -> f32 {
        let d = now.saturating_duration_since(self.start).as_secs_f32() / self.duration;
        (self.phase + if self.forward { d } else { -d }).clamp(0., 1.)
    }
    pub fn finished(self, now: Instant) -> bool {
        self.sample(now) == if self.forward { 1. } else { 0. }
    }
    pub fn reverse(&mut self, now: Instant) {
        self.phase = self.sample(now);
        self.start = now;
        self.forward = !self.forward;
    }
    pub fn goal(self) -> usize {
        if self.forward { self.upper } else { self.lower }
    }
}
#[cfg(test)]
#[test]
fn reverse_retraces_each_frame() {
    use std::time::Duration;
    let now = Instant::now();
    let at = |ms| now + Duration::from_millis(ms);
    let mut flight = Flight::new(0, 1, true, 1., now);
    for ms in [270, 340, 560, 602] {
        let t = flight.sample(at(ms));
        flight.reverse(at(ms));
        assert_eq!(flight.sample(at(ms)), t);
        assert!((flight.sample(at(ms + 10)) - t).abs() < 0.011);
    }
    assert_eq!(flight.goal(), 1);
    assert!(flight.finished(at(1300)));
}

#[test]
fn reverse_across_hidden_slides() {
    let now = Instant::now();
    let mut f = Flight::new(2, 5, true, 1., now);
    assert_eq!(f.goal(), 5);
    f.reverse(now + std::time::Duration::from_millis(400));
    assert_eq!(f.goal(), 2);
}

// Exact solution for a critically damped spring. Sampling from absolute time
// keeps 60 Hz and ProMotion in sync, even if a frame is skipped.
#[derive(Default)]
pub struct TabSlide {
    start: Option<Instant>,
    from: f32,
    target: f32,
    velocity: f32,
}
impl TabSlide {
    pub fn sample(&mut self, layers: bool, reduce: bool, now: Instant) -> (f32, bool) {
        self.position(if layers { 1. } else { 0. }, reduce, now)
    }
    pub fn position(&mut self, target: f32, reduce: bool, now: Instant) -> (f32, bool) {
        if reduce {
            *self = Self {
                target,
                ..Default::default()
            };
            return (target, false);
        }
        let (mut x, mut speed) = (self.target, 0.);
        if let Some(start) = self.start {
            let dt = now.saturating_duration_since(start).as_secs_f32();
            if dt >= 0.2 {
                self.start = None
            } else {
                let omega = 44.;
                let delta = self.from - self.target;
                let c = self.velocity + omega * delta;
                let e = (-omega * dt).exp();
                x = self.target + (delta + c * dt) * e;
                speed = (self.velocity - omega * c * dt) * e;
            }
        }
        if self.target != target {
            self.from = x;
            self.target = target;
            // Retain momentum but never shoot beyond the new segment.
            self.velocity = if speed * (target - x) > 0. {
                speed.signum() * speed.abs().min(44. * (target - x).abs())
            } else {
                speed * 0.28
            };
            self.start = Some(now);
        }
        (x, self.start.is_some())
    }
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub goal: (f32, [f32; 2]),
    pub from: (f32, [f32; 2]),
    pub start: Instant,
}
impl Camera {
    pub fn sample(self, now: Instant) -> Option<(f32, [f32; 2])> {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / 0.28;
        if t >= 1. {
            return None;
        }
        let k = curve(t, [0.24, 0.76, 0.24, 1.]);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Some((
            mix(self.from.0, self.goal.0),
            std::array::from_fn(|i| mix(self.from.1[i], self.goal.1[i])),
        ))
    }
}
pub const TRANSITIONS: [&str; 8] = [
    "None", "Fade", "Push", "Smart", "Rise", "Zoom", "Wipe", "Build",
];
pub fn caption(kind: u8) -> Option<&'static str> {
    TRANSITIONS
        .get(kind as usize)
        .copied()
        .filter(|_| kind != 0)
}
// Keep two paragraphs from ever being superimposed in a dissolve.
pub fn text_handoff(p: f32) -> (f32, f32) {
    (1. - slide(p * 2.), slide(p * 2. - 1.))
}
#[test]
fn text_dissolve_never_overprints() {
    for i in 0..=100 {
        let p = i as f32 / 100.;
        let (a, b) = text_handoff(p);
        let (c, d) = text_handoff(1. - p);
        assert_eq!(a * b, 0.);
        assert_eq!(c * d, 0.);
    }
    assert_eq!(text_handoff(0.), (1., 0.));
    assert_eq!(text_handoff(1.), (0., 1.));
}
pub fn build(source: &crate::model::Slide, clock: f32) -> crate::model::Slide {
    use crate::model::Kind;
    let mut frame = source.clone();
    // Only move root layers. Descendants inherit their frame's position and alpha.
    for node in frame.nodes.iter_mut().filter(|n| n.parent.is_none()) {
        let x = (node.rect[0] + source.inset[0]) / 1280.;
        let y = (node.rect[1] + source.inset[1]) / 720.;
        let delay = 0.09 + 0.34 * (0.56 * x + 0.44 * y).clamp(0., 1.);
        let local = ((clock - delay) / (1. - delay)).clamp(0., 1.);
        let p = curve(local, [0.2, 0.72, 0.2, 1.]);
        if node.kind == Kind::Text && node.motion < 2 {
            node.travel = 1. - local;
        } else if node.kind != Kind::Text {
            node.rect[1] += 38. * (1. - p);
        }
        node.opacity *= curve((local * 1.8).min(1.), [0.25, 0., 0.32, 1.]);
    }
    frame
}
#[test]
fn camera_samples_from_time() {
    use std::time::Duration;
    let now = Instant::now();
    let c = Camera {
        from: (1., [0.; 2]),
        goal: (2., [100., -40.]),
        start: now,
    };
    assert_eq!(c.sample(now), Some(c.from));
    let (z, [x, y]) = c.sample(now + Duration::from_millis(90)).unwrap();
    assert!(
        z > 1.
            && z < 2.
            && (x - 100. * (z - 1.)).abs() < 0.001
            && (y + 40. * (z - 1.)).abs() < 0.001
    );
    assert!(c.sample(now + Duration::from_millis(300)).is_none());
}
#[test]
fn build_is_reversible_and_keeps_groups_intact() {
    let s = crate::model::demo().slides.remove(1);
    let a = build(&s, 0.35);
    assert_eq!(build(&s, 1.), s);
    assert!(
        build(&s, 0.)
            .nodes
            .iter()
            .all(|n| n.parent.is_some() || n.opacity == 0.)
    );
    assert!(
        a.nodes
            .iter()
            .zip(&s.nodes)
            .all(|(n, m)| n.parent.is_none() || n.rect == m.rect)
    );
    assert_eq!(a, build(&s, 0.35));
}
#[test]
fn tab_reverses_without_jumping() {
    let mut tab = TabSlide::default();
    let t = std::time::Instant::now();
    let mid = t + std::time::Duration::from_millis(55);
    assert_eq!(tab.sample(true, false, t), (0., true));
    let (x, _) = tab.sample(true, false, mid);
    assert!(x > 0. && x < 1.);
    assert_eq!(tab.sample(false, false, mid), (x, true));
    assert_eq!(
        tab.sample(false, false, mid + std::time::Duration::from_millis(200)),
        (0., false)
    );
    assert_eq!(tab.sample(true, true, mid), (1., false));
}
