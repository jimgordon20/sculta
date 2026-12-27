use sculta_core::math::Vec3;
use sculta_core::ops::convex_hull_points;

#[test]
fn issue_924_hull_order_is_the_same_on_every_call() {
    let points: Vec<Vec3> = (0..60)
        .map(|i| {
            let (a, z) = (i as f64 * 2.4, 1.0 - i as f64 / 30.0);
            let r = (1.0 - z * z).max(0.0).sqrt();
            Vec3::new(r * a.cos(), r * a.sin(), z)
        })
        .collect();
    let run = || {
        let h = convex_hull_points(&points, 1).unwrap();
        let faces: Vec<Vec<usize>> = h.faces.iter().map(|f| f.verts.to_vec()).collect();
        (h.verts, faces)
    };
    let first = run();
    for _ in 0..20 {
        assert!(run() == first);
    }
}
