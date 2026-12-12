use super::*;
use std::net::UdpSocket;
use std::time::Duration;

fn demo() -> Viewer {
    Viewer::new(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 6454))
}
const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../samples/phase1-mini-show.sdc"
);

#[test]
fn sample_cue_and_restore_are_read_only() {
    let mut v = demo();
    v.open(Path::new(SAMPLE)).unwrap();
    v.update(0.);
    assert!(v.lights.is_empty());
    v.set_mode(Mode::Cue(0)).unwrap();
    v.update(0.);
    assert_eq!(v.lights.len(), 1);
    assert_eq!(&v.lights[0][8..11], &[1., 1., 1.]);
    assert!(v.set_mode(Mode::Cue(usize::MAX)).is_err());
    assert!(v.mode == Mode::Cue(0));
    v.set_mode(Mode::Saved).unwrap();
    v.update(0.);
    assert!(v.lights.is_empty());
}
#[test]
fn demo_draws_scans_but_never_synthesizes_project_lasers() {
    let mut v = demo();
    v.update(0.);
    assert_eq!(v.lights.iter().filter(|l| l[3] < 0.).count(), 18);
    v.show_lasers = false;
    v.update(1.);
    assert_eq!(v.lights.len(), 24 + 2 * (2 + 1 + 3 * 12));
    assert!(v.lights.iter().flatten().all(|v| v.is_finite()));
    for i in 0..4 {
        v.preset(i);
        assert!(v
            .camera([1280, 720])
            .iter()
            .flatten()
            .all(|v| v.is_finite()));
    }
    v.open(Path::new(SAMPLE)).unwrap();
    v.show.patch.fixtures[0].profile_name = "Laser".into();
    v.reload();
    v.set_mode(Mode::Cue(0)).unwrap();
    v.update(0.);
    assert!(v.lights.is_empty());
    v.show_lasers = true;
    v.update(0.);
    assert_eq!(v.lights.len(), 1);
    assert!(v.lights[0][3] < 0.);
}

#[test]
fn orbit_keeps_imported_housing_in_frame() {
    let mut v = demo();
    v.open(Path::new(SAMPLE)).unwrap();
    let points = [
        [-0.2, -0.1, -0.2],
        [0.2, -0.1, -0.2],
        [0.2, -0.1, 0.2],
        [-0.2, -0.1, 0.2],
        [0., 0.37, 0.],
    ];
    let mut mesh = Batch::default();
    for i in 0..4 {
        mesh.0.extend(
            [points[i], points[(i + 1) % 4], points[4]]
                .map(|p| geometry::vertex(p, [0., 1., 0.], [0.08; 3], 0.)),
        );
    }
    v.models.insert(1, mesh);
    v.reload();
    v.inspect(0).unwrap();
    for k in 0..36 {
        v.yaw = (k as f32 * 10.).to_radians();
        for dims in [[480, 360], [360, 480]] {
            let c = v.camera(dims);
            for p in points {
                let dot = |row: usize| (0..3).map(|j| (p[j] - c[0][j]) * c[row][j]).sum::<f32>();
                for axis in [1, 2] {
                    assert!(dot(axis).abs() < dot(3) * c[axis][3]);
                }
            }
        }
    }
}

#[test]
fn isolate_fixture_and_return_to_stage() {
    let mut v = demo();
    v.update(0.);
    let all = v.stage.rig.poses.len();
    assert_eq!(v.show.patch.fixtures.len(), 36);
    for index in [0, 8, 24, 25, 26, 27] {
        v.inspect(index).unwrap();
        v.update(0.);
        assert!(v.lights.is_empty());
        assert!((1..=3).contains(&v.stage.rig.poses.len()));
        assert!(v
            .stage
            .rig
            .poses
            .iter()
            .flatten()
            .flatten()
            .all(|x| x.is_finite()));
    }
    v.preset(1);
    v.update(0.);
    assert_eq!(v.stage.rig.poses.len(), all);
    assert_eq!(v.lights.len(), 120);
    for bank in v.lights.iter().filter(|l| l[3] < 0.) {
        assert!(bank[5] > 0.);
    }
    v.open(Path::new(SAMPLE)).unwrap();
    v.primitives().unwrap();
    assert_eq!(v.models.len(), 1);
    v.set_mode(Mode::Cue(0)).unwrap();
    v.update(0.);
    assert_eq!(v.lights.len(), 1);
}
#[test]
fn reject_invalid_patch_and_unsupported_version() {
    let mut bad: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(SAMPLE).unwrap()).unwrap();
    bad["version"] = 3.into();
    assert!(Show::open(&serde_json::to_vec(&bad).unwrap()).is_err());
    bad["version"] = 2.into();
    bad["snapshot"]["fixtures"][0]["address"] = 0.into();
    assert!(Show::open(&serde_json::to_vec(&bad).unwrap()).is_err());
}
#[test]
fn artnet_loopback_follows_dmx_and_expires() {
    let mut v = demo();
    v.open(Path::new(SAMPLE)).unwrap();
    let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    v.addr.set_port(
        UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port(),
    );
    v.set_mode(Mode::Live).unwrap();
    v.update(0.);
    assert_eq!(v.receiving, 0);
    let mut dmx = [0; 512];
    dmx[..8].copy_from_slice(&[255, 0, 255, 0, 128, 0, 128, 0]);
    sender
        .send_to(&io::artnet::build_art_dmx_packet(1, &dmx), v.addr)
        .unwrap();
    sender
        .send_to(&io::artnet::build_art_dmx_packet(0, &dmx), v.addr)
        .unwrap();
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(10));
        v.update(0.);
        if v.receiving == 1 {
            break;
        }
    }
    assert_eq!(v.receiving, 1);
    assert_eq!(&v.lights[0][8..11], &[0., 1., 0.]);
    std::thread::sleep(Duration::from_millis(3100));
    v.update(0.);
    assert_eq!(v.receiving, 0);
    assert!(v.lights.is_empty());
}

fn snapshot_with_patch(data: &mut serde_json::Value, ids: &[(u64, f32, u16)]) -> Show {
    let snap = &mut data["snapshot"];
    let mut fixture = snap["fixtures"][0].clone();
    snap["cues"] = serde_json::json!([]);
    snap["dmx_previews"] = serde_json::json!([]);
    snap["dmx_preview"] = serde_json::json!([]);
    snap["fixtures"] = serde_json::Value::Array(
        ids.iter()
            .map(|&(id, x, address)| {
                fixture["id"] = id.into();
                fixture["address"] = address.into();
                fixture["position"]["x"] = x.into();
                fixture.clone()
            })
            .collect(),
    );
    Show::remote(
        &serde_json::to_vec(&serde_json::json!({"ok":true,"type":"snapshot","snapshot":snap}))
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn patch_tracks_live_but_layout_waits_for_explicit_alignment() {
    use crate::{follow::Change, layout::Layout, pick::Pick};
    let mut project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(SAMPLE).unwrap()).unwrap();
    let mut v = demo();
    assert_eq!(
        v.sync(snapshot_with_patch(
            &mut project,
            &[(89, -2., 1), (40, 2., 9)]
        )),
        Change::Mesh
    );
    let mut user = Layout::of(&v.show);
    user.move_by(Pick::Lamp(89), [3., 1., 2.], 25., -10., [0.; 2]);
    let deck = user.insert(protocol::StageObjectKind::Riser, [1., 0., 4.]);
    assert!(v.place(&user));
    v.editor.selected = Some(Pick::Lamp(89));
    let mut changed =
        snapshot_with_patch(&mut project, &[(40, 4., 9), (89, 5., 33), (553, 7., 17)]);
    changed.patch.fixtures[1].universe = 7;
    changed
        .patch
        .dmx_previews
        .push(protocol::DmxUniversePreview {
            universe: 7,
            values: {
                let mut b = vec![0; 512];
                b[32..40].copy_from_slice(&[255, 0, 255, 0, 128, 0, 128, 0]);
                b
            },
        });
    let source = changed.clone();
    assert_eq!(v.sync(changed), Change::Mesh);
    v.update(0.);
    let f = &v.show.patch.fixtures[1];
    assert_eq!(
        (f.position.x, f.position.y, f.position.z, f.rotation.yaw),
        (1., 4., 2., 25.)
    );
    assert_eq!(v.show.patch.fixtures[0].position.x, 2.);
    assert_eq!(v.show.patch.fixtures[2].position.x, 7.);
    assert_eq!((f.universe, f.address), (7, 33));
    assert_eq!(v.lights.len(), 1);
    assert_eq!(&v.lights[0][8..11], &[0., 1., 0.]);
    assert!(pick::anchor(deck, &v.show, &v.stage).is_some());
    assert_eq!(v.sync(source), Change::None);
    v.align(v.editor.selected, false).unwrap();
    assert_eq!(v.show.patch.fixtures[1].position.x, 5.);
    assert_eq!(v.show.patch.fixtures[0].position.x, 2.);
    assert!(pick::anchor(deck, &v.show, &v.stage).is_some());
    v.align(None, false).unwrap();
    assert_eq!(v.show.patch.fixtures[0].position.x, 4.);
    assert!(pick::anchor(deck, &v.show, &v.stage).is_some());
    let undo = v.editor.history(Layout::of(&v.show), false).unwrap();
    v.place(&undo);
    v.align(None, true).unwrap();
    assert_eq!(v.show.patch.fixtures[0].position.x, 4.);
    assert!(pick::anchor(deck, &v.show, &v.stage).is_none());
    let undo = v.editor.history(Layout::of(&v.show), false).unwrap();
    v.place(&undo);
    assert_eq!(v.show.patch.fixtures[0].position.x, 2.);
    assert!(pick::anchor(deck, &v.show, &v.stage).is_some());
    v.sync(snapshot_with_patch(&mut project, &[(40, 8., 49)]));
    assert_eq!(v.show.source_ids, [40]);
    assert_eq!(v.show.patch.fixtures[0].position.x, 2.);
    assert_eq!(v.show.patch.fixtures[0].address, 49);
}

#[test]
fn editing_drag_keeps_camera_and_latest_patch() {
    let mut project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(SAMPLE).unwrap()).unwrap();
    let mut v = demo();
    v.sync(snapshot_with_patch(&mut project, &[(89, 0., 1)]));
    v.editor.enabled = true;
    v.preset(2);
    v.update(0.);
    let dims = [800, 600];
    let camera = v.camera(dims);
    let point = pick::anchor(pick::Pick::Lamp(89), &v.show, &v.stage).unwrap();
    let depth = |axis: usize| {
        (0..3)
            .map(|i| (point[i] - camera[0][i]) * camera[axis][i])
            .sum::<f32>()
    };
    let x = (1. + depth(1) / depth(3) / camera[1][3]) * 400.;
    let y = (1. - depth(2) / depth(3) / camera[2][3]) * 300.;
    let mut drag = v.begin_drag([x, y], dims, false).unwrap();
    v.move_drag(&mut drag, [x + 40., y]);
    let moved = v.show.patch.fixtures[0].position.x;
    assert!(moved > 0.);
    v.sync(snapshot_with_patch(&mut project, &[(89, -5., 33)]));
    v.move_drag(&mut drag, [x + 80., y]);
    assert_eq!(v.show.patch.fixtures[0].address, 33);
    assert!((v.show.patch.fixtures[0].position.x - 2. * moved).abs() < 1e-4);
    assert_eq!(v.camera(dims)[0], camera[0]);
    let previous = v
        .editor
        .history(layout::Layout::of(&v.show), false)
        .unwrap();
    v.place(&previous);
    assert_eq!(v.show.patch.fixtures[0].position.x, 0.);
    v.align(v.editor.selected, false).unwrap();
    assert_eq!(v.show.patch.fixtures[0].position.x, -5.);
}

#[test]
fn independent_layout_round_trip_leaves_patch_and_source_alone() {
    let mut v = demo();
    v.open(Path::new(SAMPLE)).unwrap();
    let mut layout = layout::Layout::of(&v.show);
    let id = v.show.source_ids[0];
    let pick::Pick::Object(n) = layout.insert_tower([10., 0., 5.]) else {
        unreachable!()
    };
    layout.support_mode(n, None);
    layout.change_height(n, 3., 0.1);
    layout.style.tripods.insert(id);
    layout.style.models.insert(id, catalog::Kind::F3200);
    layout.move_by(pick::Pick::Lamp(id), [1., 1.5, 0.], 45., -15., [0.; 2]);
    let path = std::env::temp_dir().join(format!(
        "syndocal-3d-{}-{}.s3d",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(layout.save(Path::new(SAMPLE)).is_err());
    layout.save(&path).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    let copy = layout::Layout::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(!saved.contains("address") && !saved.contains("profile_source_path"));
    assert!(layout == copy);
    v.place(&copy);
    assert!(v
        .stage
        .posts
        .iter()
        .any(|p| p.id == n && p.flat && (p.foot[1] + p.height - 3.25).abs() < 0.0001));
    assert_eq!(catalog::Kind::for_lamp(&v.show, 0), catalog::Kind::F3200);
    assert_eq!(v.show.patch.fixtures[0].position.x, -1.);
    assert_eq!(v.show.patch.fixtures[0].rotation.yaw, 45.);
    v.align(None, true).unwrap();
    assert_eq!(v.show.patch.fixtures[0].position.x, -2.);
    assert_eq!(v.show.patch.fixtures[0].rotation.yaw, 0.);
}

#[test]
fn catalog_and_live_overrides_survive_reordering() {
    let mut v = demo();
    v.catalog();
    for (i, &kind) in catalog::Kind::ALL.iter().enumerate() {
        v.inspect(i).unwrap();
        assert_eq!(catalog::Kind::for_lamp(&v.show, i), kind);
    }
    let mut project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(SAMPLE).unwrap()).unwrap();
    v.sync(snapshot_with_patch(&mut project, &[(89, 0., 1)]));
    assert!(!v.catalog && !v.paused);
    let mut layout = layout::Layout::of(&v.show);
    layout.style.models.insert(89, catalog::Kind::Saber);
    layout.style.tripods.insert(89);
    v.place(&layout);
    v.sync(snapshot_with_patch(
        &mut project,
        &[(42, 1., 1), (89, 22., 33)],
    ));
    assert_eq!(catalog::Kind::for_lamp(&v.show, 1), catalog::Kind::Saber);
    assert_eq!(v.show.patch.fixtures[1].address, 33);
    assert_eq!(v.show.patch.fixtures[1].position.x, 0.);
    v.align(None, false).unwrap();
    assert_eq!(v.show.patch.fixtures[1].position.x, 22.);
    assert!(v.show.style.tripods.contains(&89));
    v.sync(snapshot_with_patch(&mut project, &[(42, 1., 1)]));
    assert!(v.show.style.models.is_empty() && v.show.style.tripods.is_empty());
}

#[test]
fn full_rig_shares_four_floor_posts() {
    use protocol::{StageObjectKind, StageObjectSummary};
    let mut v = demo();
    v.show.patch.stage_objects.clear();
    for (id, x, z, w, d) in [
        (1, 0., 2.6, 6.5, 0.25),
        (2, 0., -3.6, 6.5, 0.25),
        (3, -3.125, -0.5, 0.25, 6.25),
        (4, 3.125, -0.5, 0.25, 6.25),
    ] {
        v.show.patch.stage_objects.push(StageObjectSummary {
            id,
            label: "Span".into(),
            kind: StageObjectKind::Truss,
            x,
            z,
            width: w,
            depth: d,
            rotation_deg: 0.,
            color: None,
        });
        v.show.style.heights.insert(id, 2.8);
        v.show.style.flat.insert(id);
    }
    v.reload();
    assert_eq!(v.stage.posts.len(), 4);
    for p in &v.stage.posts {
        assert!(p.flat && p.foot[1] == 0. && (p.foot[0].abs() - 3.125).abs() < 0.001);
        assert!(((p.foot[2] + 0.5).abs() - 3.10).abs() < 0.001);
        assert!((p.base() - 0.6).abs() < 0.001);
    }
    let mut layout = layout::Layout::of(&v.show);
    for id in 1..=4 {
        layout.support_mode(id, Some(structure::Support::Suspended));
    }
    v.place(&layout);
    assert!(v.stage.posts.is_empty());
    layout.support_mode(2, Some(structure::Support::End));
    layout.insert(protocol::StageObjectKind::Stage, [10., 0., 0.]);
    v.place(&layout);
    assert_eq!(v.stage.posts.len(), 1);
    assert_eq!(v.stage.posts[0].foot[1], -0.42);
}

#[test]
fn edit_without_switching_on_work_lights() {
    let mut v = demo();
    v.open(Path::new(SAMPLE)).unwrap();
    v.editor.enabled = true;
    assert_eq!(v.camera([960, 540])[5][0], 0.);
    v.work = true;
    assert_eq!(v.camera([960, 540])[5][0], 1.);
    v.inspect(0).unwrap();
    assert_eq!(v.camera([960, 540])[5][0], 2.);
}
