use sculta_core::math::Vec3;
use sculta_core::{MeshInvariants, PolyMesh, Scene};
use sculta_lang::{eval_script, Dialect};

fn eval(script: &str) -> Scene {
    let mut scene = Scene::new();
    eval_script(&mut scene, Dialect::Pipe, script).unwrap_or_else(|e| panic!("{e}\n{script}"));
    scene
}

fn warnings(script: &str) -> Vec<String> {
    let mut scene = Scene::new();
    eval_script(&mut scene, Dialect::Pipe, script).expect("eval").warnings
}

fn volume(scene: &Scene, name: &str) -> f64 {
    scene.get_part(name).expect("part").signed_volume()
}

#[test]
fn issue_917_a_slot_in_a_polygon_prism_removes_only_the_slot() {
    let notch = "| cut2d(rect2d(20, 20, at=(-50, 0)))";
    for (profile, cutter, removed) in [
        ("regpoly2d(8, 50, rot=22.5)".to_string(), "box(2, 10, 30, at=(46.194, 0, 5))", 100.),
        ("regpoly2d(16, 50, rot=11.25)".to_string(), "box(0.4, 10, 30, at=(49.039264, 0, 5))", 20.),
        (format!("regpoly2d(16, 50, rot=11.25) {notch}"), "box(0.4, 2, 30, at=(49.039264, 0, 5))", 4.),
        ("regpoly2d(16, 40, rot=11.25) | offset2d(9.807853)".to_string(), "box(0.4, 10, 30, at=(49.039264, 0, 5))", 20.),
    ] {
        let s = eval(&format!(
            "units(\"mm\")\nwhole = {profile} | extrude2d(0, 10)\nslotted = {profile} | extrude2d(0, 10) | cut({cutter})"
        ));
        let got = volume(&s, "whole") - volume(&s, "slotted");
        assert!((got - removed).abs() < 0.1, "{profile}: removed {got}, expected {removed}");
    }
}

#[test]
fn issue_917_a_circle_with_as_many_sides_stays_round() {
    let s = eval("p = regpoly2d(16, 5) | extrude2d(0, 1)\nc = circle2d(5, segs=16) | extrude2d(0, 1)");
    let cylinders = |name: &str| {
        let m = s.get_part(name).unwrap();
        m.faces
            .iter()
            .filter_map(|f| m.surfaces.get(f.surface?.id as usize))
            .filter(|s| matches!(s, sculta_core::analytic::AnalyticSurface::Cylinder { .. }))
            .count()
    };
    assert_eq!((cylinders("p"), cylinders("c")), (0, 16));
}

#[test]
fn issue_928_union_of_touching_plates_adds_no_volume() {
    let s = eval(
        r#"
units("mm")
s = [(-55,-60),(55,-60),(60,-55),(60,55),(55,60),(-55,60),(-60,55),(-60,-55)]
a = extrude2d(s, 9.2, 12)
r = extrude2d(s, -9.2, 9.2) | cut(cyl(57, 30, segs=96, z0=-15))
p = a | add([r])
q = r | add([a])
"#,
    );
    let sum = volume(&s, "a") + volume(&s, "r");
    assert!((volume(&s, "p") - sum).abs() < 1e-3);
    assert!((volume(&s, "q") - sum).abs() < 1e-3);
}

#[test]
fn issue_920_sheet_side_names_warn_when_they_pick_the_rim() {
    let grid = "_g = [[(0.1*i, 0.1*j, 0) for j in range(5)] for i in range(5)]\n";
    let warned = |ops: &str| {
        warnings(&format!("{grid}a = sheet(_g, t=0.04) {ops}"))
            .iter()
            .any(|w| w.contains("tag:front"))
    };
    assert!(warned("| extrude(front, 0.1)"));
    assert!(warned("| bevel(between(front, rim), 0.006)"));
    assert!(!warned("| extrude(\"tag:front\", 0.1)"));
    assert!(!warned("| bevel(between(\"tag:front\", rim), 0.006)"));
    assert!(warnings("a = box(1,1,1) | extrude(front, 0.1)").is_empty());
}

#[test]
fn issue_921_extrude_along_normals_grows_all_the_way_round() {
    let mut s = Scene::new();
    let err = eval_script(&mut s, Dialect::Pipe, "a = box(0.4, 0.4, 0.04) | extrude(sides, 0.05)")
        .unwrap_err();
    assert!(err.contains("along=\"normals\""), "{err}");

    let s = eval("a = box(0.4, 0.4, 0.04) | extrude(sides, 0.05, along=\"normals\")");
    let a = s.get_part("a").unwrap();
    assert!(MeshInvariants::compute(a).is_valid_solid());
    let size = a.aabb().size();
    assert!((size - Vec3::new(0.5, 0.5, 0.04)).len() < 1e-9, "{size:?}");

    let grid = "_g = [[(0.1*i, 0.1*j, 0.05*sin(i*0.7)*cos(j*0.6)) for j in range(6)] for i in range(5)]\n";
    let mut s = Scene::new();
    let err = eval_script(&mut s, Dialect::Pipe, &format!("{grid}a = sheet(_g, t=0.04) | extrude(rim, 0.05)"))
        .unwrap_err();
    assert!(err.contains("different directions"), "{err}");
    let s = eval(&format!("{grid}a = sheet(_g, t=0.04) | extrude(rim, 0.05, along=\"normals\")"));
    let a = s.get_part("a").unwrap();
    assert!(MeshInvariants::compute(a).is_valid_solid());
    assert!(a.aabb().min.x < -0.04 && a.aabb().max.y > 0.54);
}

#[test]
fn issue_922_subsurf_of_a_seamless_sheet_does_not_warn() {
    let found = warnings(
        "_g = [[(0.3*cos(pi*i/7), 0.1*j, -0.3*sin(pi*i/7)) for j in range(5)] for i in range(8)]\n\
         a = sheet(_g, t=0.04) | subsurf(levels=2)",
    );
    assert!(found.is_empty(), "{found:?}");
}

fn uv_triangles(m: &PolyMesh) -> Vec<[[f64; 2]; 3]> {
    (0..m.faces.len())
        .flat_map(|fi| {
            m.triangulate_face_corners(fi)
                .into_iter()
                .map(move |t| t.map(|c| m.faces[fi].uvs[c].map(f64::from)))
        })
        .collect()
}

#[test]
fn issue_945_unwrap_does_not_overlap_its_own_uvs() {
    let script = r#"
def plate(p, y0, y1) = extrude2d(p, -y1, -y0) | rot(90, 0, 0)
_end = plate([(-0.13, -0.10), (-0.13, 0.12), (-0.09, 0.185), (0.09, 0.185), (0.13, 0.11), (0.40, -0.06), (0.42, -0.15), (0.31, -0.29), (0.12, -0.29)], 0.565, 0.610)
_top = plate([(-0.10, -0.135), (-0.10, -0.075), (0.425, -0.075), (0.425, -0.160), (0.36, -0.160), (0.33, -0.135)], -0.57, 0.57)
_low = plate([(0.11, -0.29), (0.11, -0.245), (0.27, -0.205), (0.33, -0.205), (0.33, -0.255), (0.30, -0.29)], -0.57, 0.57)
g = _end | add(_top) | add(_low) | unwrap(angle=45, margin=0.01)
"#;
    let s = eval(script);
    const N: usize = 256;
    let mut hits = vec![0u8; N * N];
    for t in uv_triangles(s.get_part("g").unwrap()) {
        let [a, b, c] = t.map(|p| p.map(|x| x * N as f64));
        let d = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if d.abs() < 1e-9 {
            continue;
        }
        for (i, hit) in hits.iter_mut().enumerate() {
            let (x, y) = ((i % N) as f64 + 0.5 - a[0], (i / N) as f64 + 0.5 - a[1]);
            let u = (x * (c[1] - a[1]) - y * (c[0] - a[0])) / d;
            let v = ((b[0] - a[0]) * y - (b[1] - a[1]) * x) / d;
            if u > 1e-6 && v > 1e-6 && u + v < 1.0 - 1e-6 {
                *hit += 1;
            }
        }
    }
    assert_eq!(hits.iter().filter(|&&h| h > 1).count(), 0);
}

#[test]
fn issue_945_a_mirrored_copy_has_mirrored_triangles() {
    let s = eval(
        "d = box(0.4, 0.2, 0.1, at=(0, 0.5, 0)) | unwrap()\ne = d | scale(1, -1, 1)\n\
         f = cyl(1, 1, segs=9) | move(0, 3, 0)\ng = f | scale(1, -1, 1)",
    );
    let triangles = |name: &str, side: f64| {
        let m = s.get_part(name).unwrap();
        let mut out: Vec<Vec<[i64; 3]>> = (0..m.faces.len())
            .flat_map(|fi| m.triangulate_face(fi))
            .map(|t| {
                let mut t: Vec<[i64; 3]> = t
                    .iter()
                    .map(|&v| m.verts[v])
                    .map(|p| [p.x, p.y * side, p.z].map(|c| (c * 1e6).round() as i64))
                    .collect();
                t.sort_unstable();
                t
            })
            .collect();
        out.sort_unstable();
        out
    };
    assert_eq!(triangles("d", -1.), triangles("e", 1.));
    assert_eq!(triangles("f", -1.), triangles("g", 1.));
    assert_eq!(s.get_part("e").unwrap().faces[0].uvs.len(), 4);
}

#[test]
fn issue_958_scene_smoothing_reaches_instances() {
    let normals = |setting: &str, segs: usize| {
        let s = eval(&format!(
            "{setting}\ndial = cyl(1, 0.5, segs={segs})\ninst(dial, at=[(3,0,0),(6,0,0)], name=\"copy\")"
        ));
        let glb = s.export_scene_glb_bytes(true).unwrap();
        let len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + len]).unwrap();
        json["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|n| n["mesh"].as_u64())
            .map(|m| {
                let p = &json["meshes"][m as usize]["primitives"][0]["attributes"]["NORMAL"];
                json["accessors"][p.as_u64().unwrap() as usize]["count"].as_u64().unwrap()
            })
            .collect::<Vec<_>>()
    };
    let flat = normals("flat()", 16);
    assert_eq!(flat, vec![96; 3]);
    let smooth = normals("smooth(60)", 8);
    assert_eq!(smooth, vec![smooth[0]; 3]);
    assert!(smooth[0] < normals("flat()", 8)[0]);
}
