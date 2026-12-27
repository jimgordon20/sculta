use sculta_cad::step_import::import_step_bytes;
use sculta_cad::{
    evaluate_joint_motion, place_by_joint, resolve_face_reference, AnalyticSolid, FaceReference,
    JointFrame, JointKind, JointSpec, ReferenceStatus,
};
use sculta_core::math::Vec3;
use sculta_core::primitives::{make_box, make_extrude_2d};
use sculta_core::{MeshInvariants, Scene};
use std::f64::consts::PI;

#[test]
fn issue_912_concave_face_area_does_not_depend_on_first_vertex() {
    let profile = [(6., 0.), (6., 1.), (2., 1.), (2., 4.), (0., 4.), (0., 0.)];
    for start in 0..profile.len() {
        let mut points = profile.to_vec();
        points.rotate_left(start);
        let mut mesh = make_extrude_2d(&points, 0., 6., 1).unwrap();
        mesh.rotate_deg(20., 0., 0.);
        let mut scene = Scene::new();
        scene.set_part("pad", mesh).unwrap();
        let reference = FaceReference {
            id: "top".into(),
            part: "pad".into(),
            face_tag: Some("top".into()),
            expected_normal: None,
            normal_tol_deg: 5.,
            anchor_hint: None,
            edge_axis_hint: Some([1., 0., 0.]),
            dependent_features: vec![],
        };
        let ReferenceStatus::Resolved { workplane } = resolve_face_reference(&scene, &reference)
        else {
            panic!("top face not resolved from vertex {start}");
        };
        assert!((workplane.area - 12.).abs() < 1e-9, "start {start}: {}", workplane.area);
        let (s, c) = 20f64.to_radians().sin_cos();
        let centroid = [2., 1.5 * c - 6. * s, 1.5 * s + 6. * c];
        for (got, want) in workplane.origin.iter().zip(centroid) {
            assert!((got - want).abs() < 1e-9, "start {start}: {:?}", workplane.origin);
        }
    }
}

fn slider() -> JointSpec {
    let frame = |part: &str| JointFrame {
        name: part.into(),
        part: part.into(),
        origin: [0.; 3],
        axis: [0., 0., 1.],
        ref_dir: [1., 0., 0.],
    };
    JointSpec {
        name: "slide".into(),
        host: frame("rail"),
        child: frame("carriage"),
        kind: JointKind::Slider { min_dist: 0., max_dist: 4. },
    }
}

#[test]
fn issue_913_slider_cannot_pass_through_its_bearing() {
    let carriage = make_box(2., 2., 2., 1);
    let mut rail = make_box(3., 3., 1., 2);
    rail.translate(Vec3::new(0., 0., 1.5));
    let sweep = |end: f64, steps: usize| {
        evaluate_joint_motion(
            &carriage,
            &slider(),
            &[("rail".into(), &rail)],
            0.,
            end,
            steps,
            0.1,
            &["rail".into()],
        )
        .unwrap()
    };
    assert!(sweep(0., 1).clear);
    let report = sweep(2., 4);
    assert!(!report.clear);
    assert_eq!(report.first_failing_value, Some(0.5));
    assert_eq!(report.colliding_obstacle.as_deref(), Some("rail"));
}

#[test]
fn issue_913_placement_respects_travel_limits() {
    let mesh = make_box(1., 1., 1., 1);
    let joint = slider();
    let place = |v: f64| place_by_joint(&mesh, &joint.host, &joint.child, &joint.kind, v);
    assert!(place(4.).is_ok());
    assert!(place(4.5).is_err());
    assert!(place_by_joint(&mesh, &joint.host, &joint.child, &JointKind::Rigid, 1.).is_ok());
}

#[test]
fn issue_914_exact_volume_and_area_survive_rotation() {
    for segs in [24, 32] {
        for angles in [(0., 0., 0.), (0., 0., 35.)] {
            let mut mesh = make_box(40., 30., 6., 1);
            mesh.rotate_deg(angles.0, angles.1, angles.2);
            let plate = AnalyticSolid::from_mesh(mesh)
                .unwrap()
                .cut_cylinder(Vec3::ZERO, Vec3::Z, 3., 10., segs)
                .unwrap();
            let volume = plate.exact_volume().unwrap();
            assert!((volume - (7200. - 54. * PI)).abs() < 1e-6, "{volume}");
            let area = plate.exact_area();
            assert!((area - (3240. + 18. * PI)).abs() < 1e-6, "{area}");
        }
    }
}

#[test]
fn issue_914_bore_ending_on_a_slope_has_no_exact_volume() {
    let mut mesh = make_box(40., 30., 6., 1);
    mesh.rotate_deg(10., 0., 0.);
    let plate = AnalyticSolid::from_mesh(mesh)
        .unwrap()
        .cut_cylinder(Vec3::ZERO, Vec3::Z, 3., 20., 32)
        .unwrap();
    assert_eq!(plate.exact_volume(), None);
}

#[test]
fn issue_916_notch_through_a_cylinder_rim_imports_watertight() {
    let step = include_bytes!("fixtures/cylinder_rim_notch.step");
    let imported = import_step_bytes(step).unwrap();
    assert!(imported.skipped_faces.is_empty(), "{:?}", imported.skipped_faces);
    assert!(imported.is_watertight(), "{:?}", imported.defect_summary());
    for name in imported.scene.part_names() {
        let mesh = imported.scene.get_part(&name).unwrap();
        let inv = MeshInvariants::compute(mesh);
        assert!(inv.is_valid_solid(), "{name}: {inv:?}");
        assert!((inv.signed_volume - 707.586).abs() < 15., "{name}: {}", inv.signed_volume);
    }
}
