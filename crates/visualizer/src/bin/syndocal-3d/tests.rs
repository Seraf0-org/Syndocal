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
    assert_eq!(v.lights.len(), 24);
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
    v.laser[0] = true;
    v.set_mode(Mode::Cue(0)).unwrap();
    v.update(0.);
    assert!(v.lights.is_empty());
    v.show_lasers = true;
    v.update(0.);
    assert_eq!(v.lights.len(), 1);
    assert!(v.lights[0][3] < 0.);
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
