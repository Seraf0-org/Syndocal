//! Standalone stage editor. Show input is read-only, layouts are independent.
// Opening the viewer from the Start menu or Syndocal must not bring a console.
#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]
mod arrays;
mod catalog;
mod editing;
mod fixed;
mod follow;
mod geometry;
mod gpu;
mod layout;
mod link;
mod live;
mod moving;
mod pick;
mod profile;
mod remount;
mod rig;
mod room;
mod segments;
mod show;
mod stage_models;
mod startup;
mod structure;
#[cfg(test)]
mod tests;
mod ui;
mod ui_text;
mod watch;
mod window;
use geometry::{add, mul, Batch, Light, Stage};
use show::Show;
use std::collections::HashMap;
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
    editor: layout::Editor,
    source: Option<follow::Source>,
    stage: Stage,
    mode: Mode,
    name: String,
    live: Option<live::Receiver>,
    addr: SocketAddrV4,
    receiving: usize,
    lights: Vec<Light>,
    models: HashMap<u64, Batch>,
    inspect: Option<usize>,
    catalog: bool,
    work: bool,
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
            minimum_beam_intensity: 0.,
            ..Default::default()
        },
    )
}
pub(crate) fn read_show(path: &Path) -> Result<Show> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > LIMIT {
        return Err("Show exceeds the 64 MiB project limit".into());
    }
    Ok(Show::open(&data)?)
}
impl Viewer {
    fn new(addr: SocketAddrV4) -> Self {
        let mut show = Show::demo();
        show.animate(0.);
        let frame = scene(&show);
        let mut stage = Stage::new(&frame, true, &show.style);
        rig::Rig::build(&mut stage, &show, &frame, true, &HashMap::new());
        Self {
            show,
            editor: Default::default(),
            source: None,
            stage,
            mode: Mode::Demo,
            name: "Demo".into(),
            live: None,
            addr,
            receiving: 0,
            lights: Vec::new(),
            models: HashMap::new(),
            inspect: None,
            catalog: false,
            work: false,
            haze: 1.,
            show_lasers: true,
            yaw: 0.,
            elevation: 0.097,
            zoom: 0.96,
            orbit: false,
            paused: false,
            time: 0.,
        }
    }

    fn catalog(&mut self) {
        let mut v = Self::new(self.addr);
        v.catalog = true;
        v.paused = true;
        v.name = "Fixture library".into();
        v.show.patch.fixtures.truncate(catalog::Kind::ALL.len());
        v.show.source_ids.truncate(catalog::Kind::ALL.len());
        v.show.patch.stage_objects.clear();
        for (i, (&kind, f)) in catalog::Kind::ALL
            .iter()
            .zip(&mut v.show.patch.fixtures)
            .enumerate()
        {
            f.label = kind.spec().name.into();
            f.profile_name = f.label.clone();
            f.position = protocol::Vec3 {
                x: (i % 6) as f32 * 1.4 - 3.5,
                y: 0.52,
                z: (i / 6) as f32 * 1.5 - 2.25,
            };
            f.rotation = protocol::Rotation3 {
                yaw: 0.,
                pitch: 0.,
                roll: 0.,
            };
            f.geometries.clear();
            for a in &mut f.attribute_values {
                a.value = match a.attribute.as_str() {
                    "Dimmer" => 24000,
                    "ColorRed" => 47800,
                    "ColorGreen" => 57800,
                    "ColorBlue" => 65535,
                    _ => 32768,
                };
            }
            v.show.style.models.insert(f.id, kind);
        }
        v.reload();
        v.inspect(0).expect("library is nonempty");
        *self = v;
    }
    fn open(&mut self, path: &Path) -> Result<()> {
        let watcher = watch::Watch::start(path)?;
        let show = read_show(path)?;
        self.source = Some(follow::Source::File(watcher));
        self.editor = Default::default();
        self.editor.source = Some(layout::Layout::of(&show));
        self.models.clear();
        self.show = show;
        self.name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.set_mode(Mode::Saved)?;
        self.reload();
        self.catalog = false;
        self.work = false;
        self.stage_view();
        Ok(())
    }

    fn stage_view(&mut self) {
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
    }

    fn reload(&mut self) {
        let frame = scene(&self.show);
        self.stage = Stage::new(&frame, false, &self.show.style);
        rig::Rig::build(&mut self.stage, &self.show, &frame, false, &self.models);
    }
    fn import(&mut self, path: &Path) -> Result<()> {
        if self.mode == Mode::Demo {
            return Err("Open a .sdc project first".into());
        }
        let mut trial = self.show.clone();
        let models = profile::load(path, &mut trial)?;
        let extra: usize = models.iter().map(|(_, m)| m.0.len()).sum();
        let retained: usize = self
            .models
            .iter()
            .filter(|(id, _)| !models.iter().any(|(i, _)| i == *id))
            .map(|(_, m)| m.0.len())
            .sum();
        if extra + retained > 2_000_000 {
            return Err("Combined profile meshes exceed viewer budget".into());
        }
        println!(
            "Loaded {} GDTF fixtures ({} triangles)",
            models.len(),
            extra / 3
        );
        self.models.extend(models);
        self.show = trial;
        self.reload();
        Ok(())
    }
    fn primitives(&mut self) -> Result<()> {
        if self.mode == Mode::Demo || !self.models.is_empty() {
            return Err("Reopen an .sdc before choosing its stored shapes".into());
        }
        let mut models = HashMap::<u64, Batch>::new();
        let mut total = 0;
        for plan in visualizer::build_fixture_model_render_plans(&scene(&self.show)) {
            if let Some(m) = visualizer::build_fixture_model_primitive_mesh(&plan) {
                total += m.indices.len();
                if total > 2_000_000 {
                    return Err("Stored shapes exceed viewer budget".into());
                }
                models
                    .entry(m.fixture_id)
                    .or_default()
                    .0
                    .extend(m.indices.iter().map(|&i| {
                        let v = &m.vertices[i as usize];
                        geometry::vertex(
                            geometry::vec3(v.position),
                            geometry::vec3(v.normal),
                            [0.08, 0.09, 0.105],
                            0.,
                        )
                    }));
            }
        }
        if models.is_empty() {
            return Err("No primitive shapes in this show".into());
        }
        self.models = models;
        self.reload();
        Ok(())
    }
    fn inspect(&mut self, n: usize) -> Result<()> {
        if n >= self.show.patch.fixtures.len() {
            return Err("Unknown fixture number".into());
        }
        self.inspect = Some(n);
        self.orbit = false;
        self.yaw = 0.62;
        self.elevation = 0.27;
        self.zoom = 1.;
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
        self.inspect = None;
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
        let mut center = self.stage.center;
        if let Some(i) = self.inspect {
            let (focus, size) = self.stage.rig.focus(i);
            center = focus;
            dist = size * 1.26 * self.zoom * 1.0_f32.max(1. / aspect);
        }
        let mut eye = add(center, mul([sy * ce, se, cy * ce], dist));
        if self.inspect.is_none() {
            eye[1] = eye[1].max(0.1);
        }
        [
            [eye[0], eye[1], eye[2], 0.],
            [cy, 0., -sy, horizontal],
            [-se * sy, ce, -se * cy, vertical],
            [-sy * ce, -se, -cy * ce, 0.],
            [w as f32, h as f32, self.time, self.haze],
            [
                if self.inspect.is_some() {
                    2.
                } else if self.work {
                    1.
                } else {
                    0.
                },
                0.,
                self.stage.scale,
                0.,
            ],
            self.selection_mark(),
        ]
    }
    fn update(&mut self, dt: f32) {
        if !self.paused {
            self.time += dt;
            if self.orbit {
                self.yaw += dt * 0.115;
                self.elevation = 0.25 + 0.24 * (self.time * 0.29).sin();
            }
            if self.mode == Mode::Demo && !self.catalog {
                self.show.animate(self.time);
            }
        }
        if let Some(r) = &self.live {
            self.receiving = r.apply(&mut self.show.patch);
        }
        let frame = scene(&self.show);
        self.lights.clear();
        self.stage.rig.read_cells(&self.show.patch);
        self.stage.rig.update(
            &frame,
            self.mode == Mode::Demo && !self.catalog,
            self.show_lasers,
            self.time,
            self.inspect,
            &mut self.lights,
        );
    }
}

struct Options {
    viewer: Viewer,
    size: [u32; 2],
    capture: Option<PathBuf>,
    bench: usize,
    smoke: bool,
    follow_syndocal: bool,
    show_ui: bool,
}
fn options() -> Result<Options> {
    const USAGE: &str = concat!(
        "syndocal-3d [show.sdc | --catalog] [--layout file.s3d] [--gdtf file.gdtf] [--work] [--fixture N] [--artnet LOCAL_IPV4:PORT] ",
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
    let mut follow_syndocal = false;
    let mut show_ui = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--catalog" => v.catalog(),
            "--artnet" => {
                v.addr = args.next().ok_or("Specify local IPv4:port")?.parse()?;
                if v.addr.ip().is_unspecified() || v.addr.ip().is_multicast() || v.addr.port() == 0
                {
                    return Err("Specify a local interface".into());
                }
            }
            "--layout" => {
                if v.mode == Mode::Demo {
                    return Err("Specify the .sdc first".into());
                }
                let l =
                    layout::Layout::read(Path::new(&args.next().ok_or("Missing layout path")?))?;
                v.apply_layout(&l, true);
            }
            "--work" => v.work = true,
            "--ui" => show_ui = true,
            "--primitives" => v.primitives()?,
            "--fixture" => v.inspect(
                args.next()
                    .ok_or("Missing fixture number")?
                    .parse::<usize>()?
                    .checked_sub(1)
                    .ok_or("Numbers start at 1")?,
            )?,
            "--gdtf" => v.import(Path::new(&args.next().ok_or("Missing GDTF path")?))?,
            "--yaw" => {
                v.yaw = args
                    .next()
                    .ok_or("Missing yaw")?
                    .parse::<f32>()?
                    .to_radians()
            }
            "--elevation" => {
                v.elevation = args
                    .next()
                    .ok_or("Missing elevation")?
                    .parse::<f32>()?
                    .to_radians()
            }
            "--haze" => {
                v.haze = args
                    .next()
                    .ok_or("Missing haze")?
                    .parse::<f32>()?
                    .clamp(0., 3.)
            }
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
            startup::FOLLOW_ARGUMENT => follow_syndocal = true,
            "--version" => {
                println!("Syndocal 3D 0.5.0");
                std::process::exit(0);
            }
            _ if arg.to_lowercase().ends_with(".sdc") => v.open(Path::new(&arg))?,
            _ => return Err(USAGE.into()),
        }
    }
    if size.iter().any(|n| !(64..=8192).contains(n))
        || bench > 32
        || ![v.time, v.yaw, v.elevation, v.haze]
            .iter()
            .all(|x| x.is_finite())
    {
        return Err("Invalid size, time or copy count".into());
    }
    Ok(Options {
        viewer: v,
        size,
        capture,
        bench,
        smoke,
        follow_syndocal,
        show_ui,
    })
}

fn main() -> std::process::ExitCode {
    let terminal = startup::use_parent_terminal();
    match start() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            if !terminal && !startup::is_automated() {
                startup::show_failure(&error.to_string());
            }
            std::process::ExitCode::FAILURE
        }
    }
}

fn start() -> Result<()> {
    let mut opt = options()?;
    if opt.capture.is_none() && opt.bench == 0 {
        return window::run(opt.viewer, opt.smoke, opt.follow_syndocal);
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
    let mut ui = opt.show_ui.then(|| ui::InspectorUi::new(true));
    if let Some(panel) = &ui {
        if v.mode != Mode::Demo && !v.show.patch.stage_objects.is_empty() {
            v.editor.enabled = true;
            v.editor.selected = Some(pick::Pick::Object(v.show.patch.stage_objects[0].id));
        }
        let _ = panel;
    }
    let vp = ui
        .as_ref()
        .map_or([0, 0, opt.size[0], opt.size[1]], |u| u.viewport(opt.size));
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
        if let Some(panel) = &mut ui {
            let pixels = panel.render(opt.size, v, false);
            gpu.upload_ui(opt.size, pixels);
        }
        gpu.render_with_ui(
            &view,
            vp,
            v.camera([vp[2], vp[3]]),
            &mut v.lights,
            &v.stage.rig,
            ui.is_some(),
        );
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
