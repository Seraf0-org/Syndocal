use super::startup::Input;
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
                ("link", "Web Remote のコピー済みURLで接続      R"),
                ("unlink", "自動更新を停止      X"),
                ("save-layout", "3D配置を別名で保存…"),
                ("load-layout", "3D配置を開く…"),
                ("shapes", "Use stored .sdc shapes      P"),
                ("gdtf", "Load fixture models (.gdtf)…      G"),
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
            "3D配置",
            &[
                ("edit", "配置の編集 切替      E"),
                ("select-next", "次の灯体・オブジェクト      Tab"),
                ("align-one", "選択のみ2Dマッピングに合わせる"),
                ("align-lamps", "全灯体を2Dマッピングに合わせる"),
                ("align", "2Dマッピングに合わせる（舞台を含む全体）"),
                ("undo", "元に戻す      Z"),
                ("redo", "やり直す      Y"),
                ("left-yaw", "左に5°回転      Q"),
                ("right-yaw", "右に5°回転      W"),
                ("up", "灯体・構造物の上端を10cm上げる      Page Up"),
                ("down", "灯体・構造物の上端を10cm下げる      Page Down"),
                ("pitch-up", "灯体を上に5°      I"),
                ("pitch-down", "灯体を下に5°      K"),
            ],
        ),
        (
            "ステージ",
            &[
                ("deck", "ステージを追加"),
                ("stage-50", "ステージ高さを50cm（低）にする"),
                ("stage-80", "ステージ高さを80cm（高）にする"),
                ("stage-100", "ステージ高さを100cmにする"),
                ("deck-style", "ステージ／ひな壇のモデル切替"),
                ("riser", "ひな壇を追加"),
                ("prop-console", "音響卓（M32R）を追加"),
                ("prop-speaker", "PAスピーカーを追加"),
                ("prop-sub", "サブウーファーを追加"),
                ("prop-stairs", "ステージ階段を追加"),
                ("prop-mist", "超音波ミスト（MM-500S）を追加"),
                ("truss", "横トラスを追加（両端に柱）"),
                ("tower", "床から垂直トラス柱を追加"),
                ("flat", "平トラス／ボックストラスを切替"),
                ("both", "両端に柱を立てる"),
                ("start-post", "始点側だけに柱を立てる"),
                ("end-post", "終点側だけに柱を立てる"),
                ("suspend", "吊りトラス（柱なし）"),
                ("rail", "天井レールに変更"),
                ("screen", "スクリーンを追加"),
                ("mask", "幕を追加"),
                ("wider", "幅を10cm広げる"),
                ("narrower", "幅を10cm狭める"),
                ("deeper", "奥行きを10cm広げる"),
                ("shallower", "奥行きを10cm狭める"),
                ("remove", "選択した舞台物を取り除く      Delete"),
            ],
        ),
        (
            "Camera",
            &[
                ("fit", "Fit stage      1"),
                ("front", "Front      2"),
                ("top", "Top      3"),
                ("side", "Side      4"),
                ("inspect", "Next fixture close-up      5"),
                ("back", "Previous fixture      6"),
                ("orbit", "Cinematic orbit      C"),
                ("toggle-ui", "インスペクター／プレビュー切替      V"),
                ("full", "Full screen      F11"),
            ],
        ),
        (
            "Look",
            &[
                ("work", "作業灯を切替      B"),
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
    let menu = Submenu::new("灯体モデル", true);
    for (id, label) in [
        ("catalog", "全モデルを確認（デモへ移動）"),
        ("model-auto", "選択灯体を自動判定に戻す"),
        ("tripod", "選択灯体の三脚を切替"),
    ] {
        menu.append(&MenuItem::with_id(id, label, true, None))?;
    }
    for (i, kind) in catalog::Kind::ALL.iter().enumerate() {
        menu.append(&MenuItem::with_id(
            format!("model-{i}"),
            kind.spec().name,
            true,
            None,
        ))?;
    }
    bar.append(&menu)?;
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
        KeyR => "link",
        KeyX => "unlink",
        KeyE => "edit",
        Tab => "select-next",
        KeyQ => "left-yaw",
        KeyW => "right-yaw",
        KeyI => "pitch-up",
        KeyK => "pitch-down",
        PageUp => "up",
        PageDown => "down",
        KeyZ => "undo",
        KeyY => "redo",
        Delete => "remove",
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
        KeyV => "toggle-ui",
        F11 => "full",
        Escape => "esc",
        KeyB => "work",
        KeyG => "gdtf",
        KeyP => "shapes",
        Digit5 => "inspect",
        Digit6 => "back",
        KeyL => "lasers",
        Minus => "less",
        Equal => "more",
        Space => "pause",
        _ => "",
    }
}

fn connect(v: &mut Viewer, url: &str) -> Result<()> {
    v.source = Some(follow::Source::Editor(link::Link::start(url.trim())?));
    Ok(())
}

fn action(
    id: &str,
    v: &mut Viewer,
    gpu: &mut gpu::Gpu,
    window: &Window,
    file: Option<PathBuf>,
) -> Result<()> {
    match id {
        "link" => {
            // Clipboard access is only on the explicit Connect command.
            let url = zeroize::Zeroizing::new(
                arboard::Clipboard::new()
                    .and_then(|mut c| c.get_text())
                    .map_err(|_| "Copy a Web Remote URL in Syndocal first")?,
            );
            connect(v, &url)?;
        }
        "unlink" => v.source = None,
        "shapes" => {
            v.primitives()?;
            gpu.upload(&mut v.stage);
        }
        "gdtf" => {
            if let Some(path) = file.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("GDTF", &["gdtf"])
                    .pick_file()
            }) {
                v.import(&path)?;
                gpu.upload(&mut v.stage);
            }
        }
        "open" => {
            if let Some(path) = file.or_else(|| {
                rfd::FileDialog::new()
                    .add_filter("Syndocal", &["sdc"])
                    .pick_file()
            }) {
                if !editing::may_discard(v) {
                    return Ok(());
                }
                v.open(&path)?;
                gpu.upload(&mut v.stage);
            }
        }
        "catalog" => {
            if !editing::may_discard(v) {
                return Ok(());
            }
            v.catalog();
            gpu.upload(&mut v.stage);
        }
        cmd if v.mode == Mode::Demo && cmd.starts_with("model-") && cmd != "model-auto" => {
            if !v.catalog {
                v.catalog();
                gpu.upload(&mut v.stage);
            }
            v.inspect(cmd[6..].parse()?)?;
        }
        "demo" => {
            if !editing::may_discard(v) {
                return Ok(());
            }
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
        "fit" => {
            if v.mode != Mode::Demo {
                v.reload();
                gpu.upload(&mut v.stage);
            }
            v.stage_view();
        }
        "front" => v.preset(1),
        "top" => v.preset(2),
        "side" => v.preset(3),
        "orbit" => v.orbit = !v.orbit,
        "work" => v.work = !v.work,
        "inspect" | "back" => {
            let samples = [0, 8, 24, 25, 26, 27];
            let demo = v.mode == Mode::Demo && !v.catalog;
            let n = if demo {
                samples.len()
            } else {
                v.show.patch.fixtures.len().max(1)
            };
            let step = if id == "back" { n - 1 } else { 1 };
            let current = v.inspect.and_then(|i| {
                if demo {
                    samples.iter().position(|s| *s == i)
                } else {
                    Some(i)
                }
            });
            let next = current.map_or(0, |i| (i + step) % n);
            v.inspect(if demo { samples[next] } else { next })?;
        }
        "lasers" => v.show_lasers = !v.show_lasers,
        "less" => v.haze = (v.haze - 0.1).max(0.),
        "more" => v.haze = (v.haze + 0.1).min(3.),
        "pause" => v.paused = !v.paused,
        "full" | "esc" => {
            let enable = id == "full" && window.fullscreen().is_none();
            window.set_fullscreen(enable.then_some(Fullscreen::Borderless(None)));
        }
        _ => v.edit_command(id, file, gpu)?,
    }
    Ok(())
}

pub fn run(mut v: Viewer, smoke: bool, follow_syndocal: bool) -> Result<()> {
    let events = EventLoopBuilder::<Input>::with_user_event().build();
    let proxy = events.create_proxy();
    if follow_syndocal {
        let proxy = proxy.clone();
        std::thread::Builder::new()
            .name("syndocal-3d-start".into())
            .spawn(move || {
                startup::follow(std::io::stdin().lock(), |input| {
                    let _ = proxy.send_event(input);
                })
            })?;
    }
    muda::MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy.send_event(Input::Menu(event));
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
    // Exercise the same menu actions as a user in the extracted native builds.
    // The smoke session only modifies its own in-memory layout.
    if smoke && v.mode != Mode::Demo && !v.show.source_ids.is_empty() {
        v.source = None;
        let start = layout::Layout::of(&v.show);
        for cmd in [
            "edit",
            "select-next",
            "up",
            "model-22",
            "tripod",
            "tower",
            "flat",
            "up",
            "truss",
            "suspend",
            "riser",
            "undo",
            "undo",
            "undo",
            "undo",
            "undo",
            "undo",
            "undo",
            "undo",
            "undo",
        ] {
            action(cmd, &mut v, &mut gpu, &window, None)?;
        }
        if layout::Layout::of(&v.show) != start {
            return Err("Layout undo failed".into());
        }
        for cmd in ["redo", "select-next", "align-one", "align-lamps"] {
            action(cmd, &mut v, &mut gpu, &window, None)?;
        }
        if v.align(None, false)? {
            return Err("Fixture alignment failed".into());
        }
        println!("Verified 3D editing, undo/redo and 2D alignment");
    }
    let mut last = Instant::now();
    let mut stats = last;
    let mut frames = 0;
    let mut presented = 0;
    let mut drag = false;
    let mut selected_drag = None;
    let mut shift = false;
    let mut sync_note = String::new();
    let mut next_poll = Instant::now();
    let mut cursor = None;
    let mut dirty = true;
    let mut ui = ui::InspectorUi::new(true);
    let mut ui_dirty = true;
    let mut last_ui_dims = [0u32; 2];
    let mut pre_fullscreen_ui = true;
    let mut message = String::new();
    let handler = move |event: Event<'_, Input>,
                        _: &tao::event_loop::EventLoopWindowTarget<Input>,
                        flow: &mut ControlFlow| {
        let _keep_menu = &bar;
        if matches!(flow, ControlFlow::ExitWithCode(_)) {
            return;
        }
        let mut command = String::new();
        let mut file = None;
        match event {
            Event::UserEvent(Input::Menu(e)) => command = e.id.0,
            Event::UserEvent(Input::Follow(url)) => {
                // Syndocal sends this again when its 3D button is pressed
                // while the viewer is already open.
                selected_drag = None;
                message = connect(&mut v, &url)
                    .err()
                    .map(|e| e.to_string())
                    .unwrap_or_default();
                sync_note = if message.is_empty() {
                    "Connecting…".into()
                } else {
                    String::new()
                };
                window.set_minimized(false);
                window.set_focus();
                dirty = true;
            }
            Event::UserEvent(Input::SyndocalClosed) => {
                // Close together with Syndocal, but never over an unsaved
                // layout or a show that was opened here instead.
                if matches!(v.source, Some(follow::Source::Editor(_))) && !v.editor.dirty {
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    if !editing::may_discard(&v) {
                        return;
                    }
                    *flow = ControlFlow::Exit;
                    return;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    dirty = true;
                    ui_dirty = true;
                }
                WindowEvent::DroppedFile(path) => {
                    command = if path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("s3d"))
                    {
                        "load-layout"
                    } else if path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("gdtf"))
                    {
                        "gdtf"
                    } else {
                        "open"
                    }
                    .into();
                    file = Some(path);
                }
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed && !event.repeat =>
                {
                    command = key(event.physical_key).into()
                }
                WindowEvent::ModifiersChanged(m) => shift = m.shift_key(),
                WindowEvent::MouseInput { button, state, .. }
                    if matches!(button, MouseButton::Left | MouseButton::Right) =>
                {
                    let pressed = state == ElementState::Pressed;
                    if !pressed {
                        drag = false;
                        selected_drag = None;
                    } else if let Some((x, y)) = cursor {
                        let size = window.inner_size();
                        let dims = [size.width, size.height];
                        let pos = [x as f32, y as f32];
                        if button == MouseButton::Left {
                            if let Some(act) = ui.click(pos) {
                                drag = false;
                                selected_drag = None;
                                match act {
                                    ui::UiAction::ToggleUi => command = "toggle-ui".into(),
                                    ui::UiAction::SetFilter(f) => {
                                        ui.filter = f;
                                        ui_dirty = true;
                                        dirty = true;
                                    }
                                    other => match v.ui_action(other, &mut gpu) {
                                        Ok(Some(cmd)) => command = cmd.into(),
                                        Ok(None) => {
                                            message.clear();
                                            ui_dirty = true;
                                            dirty = true;
                                        }
                                        Err(e) => {
                                            message = e.to_string();
                                            ui_dirty = true;
                                            dirty = true;
                                        }
                                    },
                                }
                            } else if ui.contains(dims, pos) {
                                drag = false;
                                selected_drag = None;
                            } else if v.editor.enabled && v.inspect.is_none() {
                                drag = false;
                                let vp = ui.viewport(dims);
                                if vp[2] > 0 && vp[3] > 0 {
                                    selected_drag = v.begin_drag(
                                        [pos[0] - vp[0] as f32, pos[1] - vp[1] as f32],
                                        [vp[2], vp[3]],
                                        shift,
                                    );
                                    ui_dirty = true;
                                    dirty = true;
                                }
                            } else {
                                drag = true;
                            }
                        } else if !ui.contains(dims, pos) {
                            drag = true;
                        }
                    }
                }
                WindowEvent::Focused(false) => {
                    drag = false;
                    shift = false;
                    selected_drag = None;
                }
                WindowEvent::CursorMoved { position, .. } => {
                    let size = window.inner_size();
                    let dims = [size.width, size.height];
                    let vp = ui.viewport(dims);
                    if let Some(g) = &mut selected_drag {
                        if v.move_drag(
                            g,
                            [
                                position.x as f32 - vp[0] as f32,
                                position.y as f32 - vp[1] as f32,
                            ],
                        ) {
                            gpu.upload(&mut v.stage);
                        }
                        ui_dirty = true;
                        dirty = true;
                    } else if let Some((x, y)) = cursor {
                        if drag {
                            v.orbit = false;
                            v.yaw -= (position.x - x) as f32 * 0.006;
                            v.elevation =
                                (v.elevation + (position.y - y) as f32 * 0.006).clamp(-0.08, 1.568);
                            dirty = true;
                        } else if ui.hover([position.x as f32, position.y as f32]) {
                            ui_dirty = true;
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
                    let size = window.inner_size();
                    let dims = [size.width, size.height];
                    if let Some((x, y)) = cursor {
                        if ui.scroll(dims, [x as f32, y as f32], dy) {
                            ui_dirty = true;
                            dirty = true;
                            return;
                        }
                    }
                    v.orbit = false;
                    v.zoom = (v.zoom * (-dy * 0.1).exp()).clamp(0.15, 5.);
                    dirty = true;
                }
                _ => (),
            },
            Event::MainEventsCleared => {
                if Instant::now() >= next_poll {
                    next_poll = Instant::now() + Duration::from_millis(40);
                    if let Some(update) = v.source.as_ref().and_then(follow::Source::poll) {
                        match update {
                            Ok(next) => {
                                let remote = matches!(v.source, Some(follow::Source::Editor(_)));
                                if remote {
                                    v.name = "Web Remote".into();
                                }
                                let revised = v.sync(next);
                                if v.editor.selected.is_none() {
                                    selected_drag = None;
                                }
                                if revised == follow::Change::Mesh {
                                    gpu.upload(&mut v.stage);
                                }
                                dirty |= revised != follow::Change::None || !sync_note.is_empty();
                                if revised != follow::Change::None {
                                    ui_dirty = true;
                                }
                                sync_note.clear();
                            }
                            Err(e) => {
                                dirty |= sync_note != e;
                                sync_note = e;
                            }
                        }
                    }
                }
                let continuous = smoke
                    || v.mode == Mode::Live
                    || (!v.paused && (v.mode == Mode::Demo || v.orbit));
                let next = last + Duration::from_micros(16_667);
                if dirty || (continuous && Instant::now() >= next) {
                    window.request_redraw();
                }
                *flow = if continuous {
                    ControlFlow::WaitUntil(next)
                } else if v.source.is_some() {
                    ControlFlow::WaitUntil(next_poll)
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
                let vp = ui.viewport(dims);
                if ui_dirty || last_ui_dims != dims {
                    let pixels = ui.render(dims, &v, true);
                    gpu.upload_ui(dims, pixels);
                    last_ui_dims = dims;
                    ui_dirty = false;
                }
                gpu.render_with_ui(
                    &frame.texture.create_view(&Default::default()),
                    vp,
                    v.camera([vp[2], vp[3]]),
                    &mut v.lights,
                    &v.stage.rig,
                    true,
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
                    let status = if let Some(i) = v.inspect {
                        format!(
                            "{} · {} / {} · 5/6 browse · 1 stage",
                            v.show.patch.fixtures[i].label,
                            i + 1,
                            v.show.patch.fixtures.len()
                        )
                    } else {
                        match v.mode {
                            Mode::Live => {
                                format!("Art-Net {} · {} universes active", v.addr, v.receiving)
                            }
                            Mode::Cue(i) => {
                                format!("Cue {} · {}", i + 1, v.show.cue_label(i).unwrap_or(""))
                            }
                            Mode::Saved => "Saved levels".into(),
                            Mode::Demo => "Drop .sdc or press O".into(),
                        }
                    };
                    let fps = if stats.elapsed().as_secs_f32() >= 1. {
                        format!(
                            " · {:.0} fps",
                            frames as f32 / stats.elapsed().as_secs_f32()
                        )
                    } else {
                        String::new()
                    };
                    let source = match &v.source {
                        Some(follow::Source::Editor(_)) => "Editor",
                        Some(follow::Source::File(_)) => "File watch",
                        None => "",
                    };
                    let status = if v.editor.enabled && v.inspect.is_none() {
                        v.edit_status()
                    } else {
                        status
                    };
                    let mark = if v.editor.dirty { "*" } else { "" };
                    let work = if v.work && v.inspect.is_none() {
                        " · 作業灯 ON (B)"
                    } else {
                        ""
                    };
                    window.set_title(&format!("Syndocal 3D {mark}{work}   |   {}   {source}   {sync_note}   {message}   ·   {status}   ·   {} rays   ·   Haze {:.0}%{fps}",v.name,v.lights.len(),v.haze*100.));
                    if !fps.is_empty() {
                        stats = now;
                        frames = 0;
                    }
                }
                dirty = false;
                if smoke || v.mode == Mode::Live || (!v.paused && (v.mode == Mode::Demo || v.orbit))
                {
                    *flow = ControlFlow::WaitUntil(last + Duration::from_micros(16_667));
                }
            }
            _ => (),
        }
        if command == "quit" {
            if editing::may_discard(&v) {
                *flow = ControlFlow::Exit;
            }
        } else if command == "toggle-ui" {
            ui.open = !ui.open;
            ui_dirty = true;
            dirty = true;
        } else if !command.is_empty() {
            selected_drag = None;
            if matches!(
                command.as_str(),
                "open" | "demo" | "catalog" | "link" | "unlink"
            ) {
                sync_note.clear();
            }
            if command == "full" {
                if window.fullscreen().is_none() {
                    pre_fullscreen_ui = ui.open;
                    ui.open = false;
                } else {
                    ui.open = pre_fullscreen_ui;
                }
            } else if command == "esc" && window.fullscreen().is_some() {
                ui.open = pre_fullscreen_ui;
            }
            message = action(&command, &mut v, &mut gpu, &window, file)
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
            if command == "link" && message.is_empty() {
                sync_note = "Connecting…".into();
            }
            ui_dirty = true;
            dirty = true;
        }
    };
    events.run(handler)
}
