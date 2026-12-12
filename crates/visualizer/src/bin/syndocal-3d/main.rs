//! Standalone read-only stage viewer. No Tauri, media loading or DMX output.
mod geometry;
mod gpu;
mod live;
mod show;
#[cfg(test)]
mod tests;
mod window;
use geometry::{add, mul, vec3, Light, Stage};
use show::Show;
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    path::{Path, PathBuf},
    time::Instant,
};
use visualizer::{build_visualizer_scene_from_snapshot, VisualizerConfig};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LIMIT: u64 = 64 * 1024 * 1024;
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Demo,
    Saved,
    Cue(usize),
    Live,
}

struct Viewer {
    show: Show,
    stage: Stage,
    mode: Mode,
    name: String,
    live: Option<live::Receiver>,
    addr: SocketAddrV4,
    receiving: usize,
    lights: Vec<Light>,
    laser: Vec<bool>,
    city: bool,
    haze: f32,
    show_lasers: bool,
    yaw: f32,
    elevation: f32,
    zoom: f32,
    orbit: bool,
    paused: bool,
    time: f32,
}

fn scene(show: &Show) -> visualizer::VisualizerScene {
    build_visualizer_scene_from_snapshot(
        &show.patch,
        VisualizerConfig {
            minimum_beam_intensity: 0.00001,
            ..Default::default()
        },
    )
}
impl Viewer {
    fn new(addr: SocketAddrV4) -> Self {
        let mut show = Show::demo();
        show.animate(0.);
        let stage = Stage::new(&scene(&show), true);
        Self {
            show,
            stage,
            mode: Mode::Demo,
            name: "Demo".into(),
            live: None,
            addr,
            receiving: 0,
            lights: Vec::new(),
            laser: vec![],
            city: false,
            haze: 1.,
            show_lasers: true,
            yaw: 0.095,
            elevation: 0.09,
            zoom: 1.,
            orbit: false,
            paused: false,
            time: 0.,
        }
    }

    fn open(&mut self, path: &Path) -> Result<()> {
        use std::io::Read;
        let mut data = Vec::new();
        std::fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut data)?;
        if data.len() as u64 > LIMIT {
            return Err("Show exceeds the 64 MiB project limit".into());
        }
        let show = Show::open(&data)?;
        self.laser = show
            .patch
            .fixtures
            .iter()
            .map(|f| {
                [&f.profile_name, &f.label]
                    .iter()
                    .any(|s| s.to_lowercase().contains("laser") || s.contains("レーザー"))
            })
            .collect();
        self.stage = Stage::new(&scene(&show), false);
        self.show = show;
        self.name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.set_mode(Mode::Saved)?;
        self.city = false;
        self.preset(0);
        if self
            .show
            .patch
            .stage_objects
            .iter()
            .any(|o| o.kind == protocol::StageObjectKind::Screen && o.z > self.stage.center[2])
        {
            self.yaw += std::f32::consts::PI;
        }
        Ok(())
    }
    fn set_mode(&mut self, mode: Mode) -> Result<()> {
        if self.mode == Mode::Demo && mode != Mode::Saved {
            return Err("Open a .sdc project first".into());
        }
        match mode {
            Mode::Live => {
                if self.live.is_none() {
                    self.live = Some(live::Receiver::start(self.addr, &self.show.patch)?);
                }
                self.show.restore();
            }
            Mode::Cue(i) => self.show.cue(i)?,
            Mode::Saved => self.show.restore(),
            Mode::Demo => return Err("Use the demo command".into()),
        }
        if mode != Mode::Live {
            self.live = None;
        }
        self.mode = mode;
        self.paused = false;
        Ok(())
    }
    fn preset(&mut self, n: usize) {
        (self.yaw, self.elevation, self.zoom) = [
            (0.24, 0.21, 1.),
            (0., 0.042, 0.91),
            (0., 1.56, 1.12),
            (-0.74, 0.40, 0.94),
        ][n];
        self.orbit = false;
    }
    fn camera(&self, [w, h]: [u32; 2]) -> gpu::Camera {
        let aspect = w as f32 / h as f32;
        let vertical = 0.385;
        let horizontal = vertical * aspect;
        let (sy, cy) = self.yaw.sin_cos();
        let (se, ce) = self.elevation.sin_cos();
        let span = self.stage.span;
        let width = span[0].max(5.) * cy.abs() + span[2] * sy.abs();
        let depth = span[2] * cy.abs() + span[0] * sy.abs();
        let height = span[1] * ce.abs() + depth * se.abs();
        let fit = (0.56 * width / horizontal).max(0.59 * height / vertical)
            + 0.42 * (depth * ce.abs() + span[1] * se.abs());
        let mut dist = fit * self.zoom;
        if self.orbit {
            dist =
                self.stage.scale * (1.24 + 0.22 * (self.time * 0.21).sin()).max(0.68 / horizontal);
        }
        let mut eye = add(self.stage.center, mul([sy * ce, se, cy * ce], dist));
        eye[1] = eye[1].max(0.1);
        [
            [eye[0], eye[1], eye[2], 0.],
            [cy, 0., -sy, horizontal],
            [-se * sy, ce, -se * cy, vertical],
            [-sy * ce, -se, -cy * ce, 0.],
            [w as f32, h as f32, self.time, self.haze],
            [if self.city { 1. } else { 0. }, -0.46, self.stage.scale, 0.],
        ]
    }
    fn update(&mut self, dt: f32) {
        if !self.paused {
            self.time += dt;
            if self.orbit {
                self.yaw += dt * 0.115;
                self.elevation = 0.25 + 0.24 * (self.time * 0.29).sin();
            }
            if self.mode == Mode::Demo {
                self.show.animate(self.time);
            }
        }
        if let Some(r) = &self.live {
            self.receiving = r.apply(&mut self.show.patch);
        }
        let frame = scene(&self.show);
        self.lights.clear();
        for b in frame.beams {
            let laser = b
                .beam_type
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case("laser"))
                || self.laser.get(b.fixture_id as usize - 1) == Some(&true);
            if laser && !self.show_lasers {
                continue;
            }
            let [x, y, z] = vec3(b.origin);
            let [a, d, c] = vec3(b.direction);
            let [r, g, blue] = b.color.map(|v| v * v * b.intensity);
            let end = if laser { 0.009 } else { b.radius.max(0.055) };
            let radius = if laser { -0.005 } else { 0.075_f32.min(end) };
            self.lights
                .push([x, y, z, radius, a, d, c, b.length, r, g, blue, end]);
        }
        // Only the bundled demo has a procedural multi-ray scan. A project
        // laser represents one authored direction and never emits device data.
        if self.mode == Mode::Demo && self.show_lasers {
            for side in [-1., 1.] {
                for i in -4..=4 {
                    let scan = i as f32 * 0.091 + 0.10 * (self.time * 0.51).sin();
                    let angle = 0.29 + 0.12 * (self.time * 0.78 + side).sin() + 0.51 * scan;
                    let yaw = -side * (1.90 + scan);
                    self.lights.push([
                        side * 6.65,
                        0.36,
                        -0.5,
                        -0.005,
                        yaw.sin() * angle.cos(),
                        angle.sin(),
                        yaw.cos() * angle.cos(),
                        13.,
                        0.025,
                        0.92,
                        0.55,
                        0.011,
                    ]);
                }
            }
        }
    }
}

struct Options {
    viewer: Viewer,
    size: [u32; 2],
    capture: Option<PathBuf>,
    bench: usize,
    smoke: bool,
}
fn options() -> Result<Options> {
    const USAGE: &str = concat!(
        "syndocal-3d [show.sdc] [--city] [--artnet LOCAL_IPV4:PORT] ",
        "[--cue INDEX] [--capture frame.png] [--size WxH] [--bench COPIES]"
    );
    let mut v = Viewer::new(SocketAddrV4::new(
        Ipv4Addr::LOCALHOST,
        io::artnet::ARTNET_PORT,
    ));
    let mut size = [1600, 900];
    let mut capture = None;
    let mut bench = 0;
    let mut smoke = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--artnet" => {
                v.addr = args.next().ok_or("Specify local IPv4:port")?.parse()?;
                if v.addr.ip().is_unspecified() || v.addr.ip().is_multicast() || v.addr.port() == 0
                {
                    return Err("Specify a local interface".into());
                }
            }
            "--city" => v.city = true,
            "--no-lasers" => v.show_lasers = false,
            "--time" => v.time = args.next().ok_or("Missing time")?.parse()?,
            "--cue" => v.set_mode(Mode::Cue(args.next().ok_or("Missing cue index")?.parse()?))?,
            "--capture" => capture = Some(PathBuf::from(args.next().ok_or("Missing PNG path")?)),
            "--bench" => bench = args.next().ok_or("Missing instance count")?.parse()?,
            "--size" => {
                let val = args.next().ok_or("Missing WxH")?;
                let (w, h) = val.split_once('x').ok_or("Expected WxH")?;
                size = [w.parse()?, h.parse()?];
            }
            "--smoke" => smoke = true,
            "--version" => {
                println!("Syndocal 3D 0.1.0");
                std::process::exit(0);
            }
            _ if arg.to_lowercase().ends_with(".sdc") => v.open(Path::new(&arg))?,
            _ => return Err(USAGE.into()),
        }
    }
    if size.iter().any(|n| !(64..=8192).contains(n)) || bench > 32 || !v.time.is_finite() {
        return Err("Invalid size, time or copy count".into());
    }
    Ok(Options {
        viewer: v,
        size,
        capture,
        bench,
        smoke,
    })
}

fn main() -> Result<()> {
    let mut opt = options()?;
    if opt.capture.is_none() && opt.bench == 0 {
        return window::run(opt.viewer, opt.smoke);
    }
    let mut gpu = gpu::Gpu::new(&wgpu::Instance::default(), None)?;
    let v = &mut opt.viewer;
    gpu.upload(&mut v.stage);
    let target = gpu::texture(
        &gpu.device,
        opt.size,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureUsages::COPY_SRC,
    );
    let view = target.create_view(&Default::default());
    let mut samples = Vec::new();
    for i in 0..if opt.bench > 0 { 132 } else { 1 } {
        let start = Instant::now();
        v.update(if i == 0 { 0. } else { 1. / 60. });
        let base = v.lights.len();
        for j in 1..opt.bench {
            for k in 0..base {
                let mut l = v.lights[k];
                l[0] += 0.17 * j as f32;
                l[2] -= 0.34 * j as f32;
                v.lights.push(l);
            }
        }
        gpu.render(&view, v.camera(opt.size), &mut v.lights);
        gpu.device.poll(wgpu::PollType::wait())?;
        if i >= 12 {
            samples.push(start.elapsed().as_secs_f64() * 1e3);
        }
    }
    println!(
        "{}x{} · {} fixtures · {} rays",
        opt.size[0],
        opt.size[1],
        v.show.patch.fixtures.len(),
        v.lights.len()
    );
    if !samples.is_empty() {
        samples.sort_by(f64::total_cmp);
        println!(
            "120 offscreen frames incl. CPU + GPU wait: median {:.3} ms, p95 {:.3} ms",
            samples[59], samples[113]
        );
    }
    if let Some(path) = opt.capture {
        gpu.capture(&target, &path)?;
    }
    Ok(())
}
