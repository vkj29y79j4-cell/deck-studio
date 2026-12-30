use crate::model::*;
pub type Guides = [Option<f32>; 2];
pub fn align(
    grid: Option<crate::pro::Grid>,
    slide: &Slide,
    exclude: &[Id],
    anchors: [&[f32]; 2],
    zoom: f32,
    guides: &mut Guides,
) -> [f32; 2] {
    let mut delta = [0.; 2];
    let mut best = [5.0 / zoom; 2];
    let mut consider = |r: [f32; 4]| {
        for axis in 0..2 {
            for &src in anchors[axis] {
                for fraction in [0., 0.5, 1.] {
                    let target = r[axis] + r[axis + 2] * fraction;
                    let shift = target - src;
                    if shift.abs() <= best[axis] {
                        best[axis] = shift.abs();
                        delta[axis] = shift;
                        guides[axis] = Some(target)
                    }
                }
            }
        }
    };
    consider([0., 0., 1280., 720.]);
    consider(slide.content());
    for n in &slide.nodes {
        if !slide
            .chain(n.id)
            .iter()
            .any(|id| exclude.contains(id) || slide.get(*id).hidden)
        {
            consider(slide.visible_bounds(n))
        }
    }
    if let Some(grid) = grid {
        for (x, width) in grid.columns(slide) {
            for target in [x, x + width] {
                for &src in anchors[0] {
                    let shift = target - src;
                    if shift.abs() <= best[0] {
                        best[0] = shift.abs();
                        delta[0] = shift;
                        guides[0] = Some(target);
                    }
                }
            }
        }
    }
    delta
}
pub fn bounds(slide: &Slide, sel: &[Id]) -> Option<[[f32; 3]; 2]> {
    let mut bounds = None;
    for id in sel {
        let r = slide.visible_bounds(slide.get(*id));
        let b = bounds.get_or_insert([[f32::INFINITY, 0., f32::NEG_INFINITY]; 2]);
        for i in 0..2 {
            b[i][0] = b[i][0].min(r[i]);
            b[i][2] = b[i][2].max(r[i] + r[i + 2]);
            b[i][1] = (b[i][0] + b[i][2]) * 0.5;
        }
    }
    bounds
}
#[test]
fn snapping_uses_screen_points_and_ignores_selection() {
    let mut s = demo().slides.remove(0);
    s.nodes.clear();
    s.inset = [40.; 4];
    let n = Node::new(Kind::Rectangle, [100., 100., 100., 100.], 0);
    let id = n.id;
    s.nodes.push(n);
    let mut g = [None; 2];
    assert_eq!(
        align(None, &s, &[], [&[187.], &[42.]], 1., &mut g),
        [3., -2.]
    );
    assert_eq!(g, [Some(190.), Some(40.)]);
    assert_eq!(
        align(None, &s, &[id], [&[187.], &[]], 1., &mut [None; 2]),
        [0., 0.]
    );
    assert_eq!(
        align(None, &s, &[], [&[187.], &[]], 2., &mut [None; 2]),
        [0., 0.]
    );
    s.nodes[0].hidden = true;
    assert_eq!(
        align(None, &s, &[], [&[187.], &[362.]], 1., &mut [None; 2]),
        [0., -2.]
    );
}
#[test]
fn rotated_bounds_and_snapping_match_visible_edges() {
    for angle in [0., 45., 90.] {
        let mut s = demo().slides.remove(0);
        s.inset = [0.; 4];
        let mut r = Node::new(Kind::Rectangle, [70., 140., 300., 40.], 0);
        r.rotation = angle;
        let rid = r.id;
        s.nodes = vec![r];
        s.align(&[rid], 0);
        let vb = s.visible_bounds(s.get(rid));
        let b = bounds(&s, &[rid]).unwrap();
        assert!((vb[0] - 0.).abs() < 1e-3, "angle={angle} vb={vb:?}");
        assert!((b[0][0] - vb[0]).abs() < 1e-3, "angle={angle} b={b:?}");
        assert!(
            (b[0][2] - (vb[0] + vb[2])).abs() < 1e-3,
            "angle={angle} b={b:?}"
        );

        let mut g = [None; 2];
        let probe_x = vb[0] + vb[2] + 3.;
        let delta = align(None, &s, &[], [&[probe_x], &[]], 1., &mut g);
        assert!(
            (delta[0] + 3.).abs() < 1e-3,
            "angle={angle} delta={delta:?} vb={vb:?}"
        );
        assert!((g[0].unwrap() - (vb[0] + vb[2])).abs() < 1e-3);

        // Also check with inset and inside free frame
        s.inset = [40., 20., 40., 20.];
        let f = Node::new(Kind::Frame, [60., 50., 400., 350.], 0);
        let fid = f.id;
        let mut child = Node::new(Kind::Rectangle, [10., 20., 300., 40.], 0);
        child.parent = Some(fid);
        child.rotation = angle;
        let cid = child.id;
        s.nodes = vec![f, child];
        s.align(&[cid], 0);
        let vb = s.visible_bounds(s.get(cid));
        let b = bounds(&s, &[cid]).unwrap();
        assert!((vb[0] - 100.).abs() < 1e-3, "frame angle={angle} vb={vb:?}");
        assert!((b[0][0] - vb[0]).abs() < 1e-3);
    }
}
