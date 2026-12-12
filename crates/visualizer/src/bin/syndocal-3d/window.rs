use super::*;
use muda::{Menu, MenuItem, Submenu};
use std::{sync::Arc, time::Duration};
use tao::{
    event::{ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    keyboard::KeyCode,
    window::{Fullscreen, Window, WindowBuilder},
};

fn menus(window: &Window) -> Result<Menu> {
    let bar = Menu::new();
    for (title, items) in [
        (
            "Project",
            &[
                ("open", "Open .sdc…      O"),
                ("demo", "Demo      D"),
                ("quit", "Quit"),
            ][..],
        ),
        (
            "Source",
            &[
                ("saved", "Saved levels      S"),
                ("prev", "Previous cue      ←"),
                ("next", "Next cue      →"),
                ("live", "Art-Net input      A"),
            ],
        ),
        (
            "Camera",
            &[
                ("fit", "Fit stage      1"),
                ("front", "Front      2"),
                ("top", "Top      3"),
                ("side", "Side      4"),
                ("orbit", "Cinematic orbit      C"),
                ("full", "Full screen      F11"),
            ],
        ),
        (
            "Look",
            &[
                ("city", "City / Black box      B"),
                ("lasers", "Show / hide lasers      L"),
                ("less", "Less haze      −"),
                ("more", "More haze      +"),
                ("pause", "Pause animation      Space"),
            ],
        ),
    ] {
        let menu = Submenu::new(title, true);
        for &(id, label) in items {
            menu.append(&MenuItem::with_id(id, label, true, None))?;
        }
        bar.append(&menu)?;
    }
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        // SAFETY: Tao owns this live HWND for the lifetime of its attached menu.
        unsafe {
            bar.init_for_hwnd(window.hwnd() as _)?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        bar.init_for_nsapp();
    }
    #[cfg(target_os = "linux")]
    {
        use tao::platform::unix::WindowExtUnix;
        bar.init_for_gtk_window(window.gtk_window(), window.default_vbox())?;
    }
    Ok(bar)
}

fn key(k: KeyCode) -> &'static str {
    use KeyCode::*;
    match k {
        KeyO => "open",
        KeyD => "demo",
        KeyS => "saved",
        KeyA => "live",
        ArrowRight => "next",
        ArrowLeft => "prev",
        Digit1 | Home => "fit",
        Digit2 => "front",
        Digit3 => "top",
        Digit4 => "side",
        KeyC => "orbit",
        F11 => "full",
        Escape => "esc",
        KeyB => "city",
        KeyL => "lasers",
        Minus => "less",
        Equal => "more",
        Space => "pause",
        _ => "",
    }
}

fn action(
    id: &str,
    v: &mut Viewer,
    gpu: &mut gpu::Gpu,
    window: &Window,
    file: Option<PathBuf>,
) -> Result<()> {
    match id {
        "open" => {
            if let Some(path) = file.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("Syndocal", &["sdc"])
                    .pick_file()
            }) {
                v.open(&path)?;
                gpu.upload(&mut v.stage);
            }
        }
        "demo" => {
            *v = Viewer::new(v.addr);
            gpu.upload(&mut v.stage);
        }
        "saved" | "live" | "next" | "prev" if v.mode == Mode::Demo => {
            return Err("Open a .sdc project first (O)".into())
        }
        "saved" => v.set_mode(Mode::Saved)?,
        "live" => v.set_mode(if v.mode == Mode::Live {
            Mode::Saved
        } else {
            Mode::Live
        })?,
        "next" | "prev" => {
            let count = v.show.cue_count();
            if count == 0 {
                return Err("No fixture cues in this project".into());
            }
            let i = match (v.mode, id == "next") {
                (Mode::Cue(i), true) => (i + 1) % count,
                (Mode::Cue(i), false) => (i + count - 1) % count,
                (_, true) => 0,
                (_, false) => count - 1,
            };
            v.set_mode(Mode::Cue(i))?;
        }
        "fit" => v.preset(0),
        "front" => v.preset(1),
        "top" => v.preset(2),
        "side" => v.preset(3),
        "orbit" => v.orbit = !v.orbit,
        "city" => v.city = !v.city,
        "lasers" => v.show_lasers = !v.show_lasers,
        "less" => v.haze = (v.haze - 0.1).max(0.),
        "more" => v.haze = (v.haze + 0.1).min(3.),
        "pause" => v.paused = !v.paused,
        "full" | "esc" => {
            let enable = id == "full" && window.fullscreen().is_none();
            window.set_fullscreen(enable.then_some(Fullscreen::Borderless(None)));
        }
        _ => (),
    }
    Ok(())
}

pub fn run(mut v: Viewer, smoke: bool) -> Result<()> {
    let events = EventLoopBuilder::<muda::MenuEvent>::with_user_event().build();
    let proxy = events.create_proxy();
    muda::MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy.send_event(event);
    }));
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("Syndocal 3D")
            .with_inner_size(tao::dpi::LogicalSize::new(1280., 760.))
            .build(&events)?,
    );
    let bar = menus(&window)?;
    let instance = wgpu::Instance::default();
    let surface = instance.create_surface(window.clone())?;
    let mut gpu = gpu::Gpu::new(&instance, Some(&surface))?;
    let mut config = surface
        .get_default_config(&gpu.adapter, 1, 1)
        .ok_or("Unsupported window")?;
    config.present_mode = wgpu::PresentMode::AutoVsync;
    gpu.upload(&mut v.stage);
    let mut last = Instant::now();
    let mut stats = last;
    let mut frames = 0;
    let mut presented = 0;
    let mut drag = false;
    let mut cursor = None;
    let mut dirty = true;
    let mut message = String::new();
    let handler = move |event: Event<'_, muda::MenuEvent>,
                        _: &tao::event_loop::EventLoopWindowTarget<muda::MenuEvent>,
                        flow: &mut ControlFlow| {
        let _keep_menu = &bar;
        if matches!(flow, ControlFlow::ExitWithCode(_)) {
            return;
        }
        let mut command = String::new();
        let mut file = None;
        match event {
            Event::UserEvent(e) => command = e.id.0,
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    *flow = ControlFlow::Exit;
                    return;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => dirty = true,
                WindowEvent::DroppedFile(path) => {
                    file = Some(path);
                    command = "open".into();
                }
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed && !event.repeat =>
                {
                    command = key(event.physical_key).into()
                }
                WindowEvent::MouseInput {
                    button: MouseButton::Left,
                    state,
                    ..
                } => drag = state == ElementState::Pressed,
                WindowEvent::Focused(false) => drag = false,
                WindowEvent::CursorMoved { position, .. } => {
                    if let Some((x, y)) = cursor {
                        if drag {
                            v.orbit = false;
                            v.yaw -= (position.x - x) as f32 * 0.006;
                            v.elevation =
                                (v.elevation + (position.y - y) as f32 * 0.006).clamp(-0.08, 1.568);
                            dirty = true;
                        }
                    }
                    cursor = Some((position.x, position.y));
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.,
                        _ => 0.,
                    };
                    v.orbit = false;
                    v.zoom = (v.zoom * (-dy * 0.1).exp()).clamp(0.15, 5.);
                    dirty = true;
                }
                _ => (),
            },
            Event::MainEventsCleared => {
                let continuous = smoke
                    || v.mode == Mode::Live
                    || (!v.paused && (v.mode == Mode::Demo || v.orbit || v.city));
                let next = last + Duration::from_micros(16_667);
                if dirty || (continuous && Instant::now() >= next) {
                    window.request_redraw();
                }
                *flow = if continuous {
                    ControlFlow::WaitUntil(next)
                } else {
                    ControlFlow::Wait
                };
            }
            Event::RedrawRequested(_) => {
                let now = Instant::now();
                let dt = now.duration_since(last).as_secs_f32().min(0.1);
                last = now;
                let size = window.inner_size();
                if size.width == 0 || size.height == 0 {
                    dirty = false;
                    *flow = ControlFlow::Wait;
                    return;
                }
                let dims = [size.width, size.height];
                if dims != [config.width, config.height] {
                    config.width = dims[0];
                    config.height = dims[1];
                    surface.configure(&gpu.device, &config);
                }
                let frame = match surface.get_current_texture() {
                    Ok(f) => f,
                    Err(wgpu::SurfaceError::OutOfMemory) => {
                        *flow = ControlFlow::ExitWithCode(1);
                        return;
                    }
                    Err(_) => {
                        surface.configure(&gpu.device, &config);
                        dirty = true;
                        return;
                    }
                };
                v.update(dt);
                gpu.render(
                    &frame.texture.create_view(&Default::default()),
                    v.camera(dims),
                    &mut v.lights,
                );
                frame.present();
                frames += 1;
                presented += 1u64;
                if smoke && presented >= 5 {
                    gpu.device.poll(wgpu::PollType::wait()).unwrap();
                    println!("Presented {presented} frames at {dims:?}");
                    *flow = ControlFlow::Exit;
                    return;
                }
                if dirty || stats.elapsed().as_secs_f32() >= 1. {
                    let status = match v.mode {
                        Mode::Live => {
                            format!("Art-Net {} · {} universes active", v.addr, v.receiving)
                        }
                        Mode::Cue(i) => {
                            format!("Cue {} · {}", i + 1, v.show.cue_label(i).unwrap_or(""))
                        }
                        Mode::Saved => "Saved levels".into(),
                        Mode::Demo => "Drop .sdc or press O".into(),
                    };
                    let fps = if stats.elapsed().as_secs_f32() >= 1. {
                        format!(
                            " · {:.0} fps",
                            frames as f32 / stats.elapsed().as_secs_f32()
                        )
                    } else {
                        String::new()
                    };
                    window.set_title(&format!("Syndocal 3D    |    {}    ·    {}    ·    {} rays    ·    Haze {:.0}%{}    {}",v.name,status,v.lights.len(),v.haze*100.,fps,message));
                    if !fps.is_empty() {
                        stats = now;
                        frames = 0;
                    }
                }
                dirty = false;
                if smoke
                    || v.mode == Mode::Live
                    || (!v.paused && (v.mode == Mode::Demo || v.orbit || v.city))
                {
                    *flow = ControlFlow::WaitUntil(last + Duration::from_micros(16_667));
                }
            }
            _ => (),
        }
        if command == "quit" {
            *flow = ControlFlow::Exit;
        } else if !command.is_empty() {
            message = action(&command, &mut v, &mut gpu, &window, file)
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
            dirty = true;
        }
    };
    events.run(handler)
}
