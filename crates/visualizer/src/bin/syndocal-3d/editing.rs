use super::{
    geometry::V,
    gpu::{Camera, Gpu},
    layout::Layout,
    pick::{self, Pick},
    Mode, Result, Viewer,
};
use crate::{
    catalog::Kind,
    structure::{DeckStyle, RiserStyle, Support},
};
use protocol::StageObjectKind;
use std::path::PathBuf;

pub struct Drag {
    camera: Camera,
    start: [f32; 2],
    anchor: V,
    pick: Pick,
    initial: Layout,
    vertical: bool,
    started: bool,
}

impl Viewer {
    fn editing(&mut self) -> Result<()> {
        if self.mode == Mode::Demo {
            return Err("Open .sdc (O) or connect Web Remote (R) to edit a layout".into());
        }
        if self.inspect.is_some() {
            self.preset(0);
        }
        self.orbit = false;
        self.editor.enabled = true;
        Ok(())
    }
    pub fn selection_mark(&self) -> [f32; 4] {
        if self.editor.enabled && self.inspect.is_none() {
            if let Some([x, y, z]) = self
                .editor
                .selected
                .and_then(|p| pick::anchor(p, &self.show, &self.stage))
            {
                return [x, y, z, 1.];
            }
        }
        [0.; 4]
    }
    pub fn begin_drag(&mut self, mouse: [f32; 2], dims: [u32; 2], vertical: bool) -> Option<Drag> {
        let camera = self.camera(dims);
        self.editor.selected = pick::hit(camera, mouse, &self.show, &self.stage);
        let pick = self.editor.selected?;
        let anchor = pick::anchor(pick, &self.show, &self.stage)?;
        self.orbit = false;
        Some(Drag {
            camera,
            start: mouse,
            anchor,
            pick,
            initial: Layout::of(&self.show),
            vertical: vertical && matches!(pick, Pick::Lamp(_)),
            started: false,
        })
    }

    pub fn move_drag(&mut self, drag: &mut Drag, to: [f32; 2]) -> bool {
        if !drag.started {
            if (drag.start[0] - to[0]).hypot(drag.start[1] - to[1]) < 3. {
                return false;
            }
            self.editor.remember(drag.initial.clone());
            drag.started = true;
        }
        let mut next = drag.initial.clone();
        let delta = pick::drag(drag.camera, drag.start, to, drag.anchor, drag.vertical);
        next.move_by(drag.pick, delta, 0., 0., [0.; 2]);
        self.place(&next)
    }
    pub fn edit_status(&self) -> String {
        if !self.editor.enabled {
            return String::new();
        }
        let label = match self.editor.selected {
            Some(Pick::Lamp(id)) => self.show.source_ids.iter().position(|s| *s == id).map(|i| {
                let f = &self.show.patch.fixtures[i];
                format!(
                    "{} · {}{}  U{} / {}   X {:.2}   Y {:.2}   Z {:.2}   yaw {:.0}°   pitch {:.0}°",
                    f.label,
                    Kind::for_lamp(&self.show, i).spec().name,
                    if self.show.style.tripods.contains(&id) {
                        " + tripod"
                    } else {
                        ""
                    },
                    f.universe,
                    f.address,
                    f.position.x,
                    f.position.y,
                    f.position.z,
                    f.rotation.yaw,
                    f.rotation.pitch
                )
            }),
            Some(Pick::Object(id)) => self
                .show
                .patch
                .stage_objects
                .iter()
                .find(|o| o.id == id)
                .map(|o| {
                    let style = &self.show.style;
                    let mut info = String::new();
                    if o.kind == StageObjectKind::Truss {
                        info = format!(
                            " · {} {:?}",
                            if style.flat.contains(&id) {
                                "Flat"
                            } else {
                                "Box"
                            },
                            style.support(id, &o.label)
                        );
                    } else if o.kind == StageObjectKind::Stage {
                        let kind = match style.deck_style(id, &o.label) {
                            DeckStyle::Accordion => "Accordion",
                            DeckStyle::Skirted => "Skirted",
                        };
                        info = format!(" · {kind} · {:.2} m", style.stage_height(id));
                    } else if o.kind == StageObjectKind::Riser {
                        info = format!(" · {}", style.riser_style(id, &o.label).label());
                    }
                    if o.kind != StageObjectKind::Stage {
                        if let Some(h) = style.heights.get(&id) {
                            info.push_str(&format!(" · top {h:.2} m"));
                        }
                    }
                    format!(
                        "{}{info}   X {:.2}   Z {:.2}   {:.2} × {:.2}   {:.0}°",
                        o.label, o.x, o.z, o.width, o.depth, o.rotation_deg
                    )
                }),
            None => None,
        };
        format!(
            "3D EDIT  ·  {}",
            label.unwrap_or_else(|| "Drag X/Z · Shift+drag height · Right drag orbit".into())
        )
    }

    pub fn edit_command(&mut self, id: &str, file: Option<PathBuf>, gpu: &mut Gpu) -> Result<()> {
        if id == "edit" && self.editor.enabled {
            self.editor.enabled = false;
            self.editor.selected = None;
            return Ok(());
        }
        if id == "save-layout" {
            if self.mode == Mode::Demo {
                return Err("Open a show first".into());
            }
            if let Some(mut path) = rfd::FileDialog::new()
                .add_filter("3D layout", &["s3d"])
                .set_file_name("Stage.s3d")
                .save_file()
            {
                if path.extension().is_none() {
                    path.set_extension("s3d");
                }
                Layout::of(&self.show).save(&path)?;
                self.editor.dirty = false;
            }
            return Ok(());
        }
        self.editing()?;
        let selected = self.editor.selected;
        let upload = match id {
            "edit" => false,
            "select-next" => {
                let picks: Vec<_> = self
                    .show
                    .source_ids
                    .iter()
                    .copied()
                    .map(Pick::Lamp)
                    .chain(
                        self.show
                            .patch
                            .stage_objects
                            .iter()
                            .map(|o| Pick::Object(o.id)),
                    )
                    .collect();
                let n = picks.len().max(1);
                let next = picks
                    .iter()
                    .position(|&p| Some(p) == selected)
                    .map_or(0, |i| (i + 1) % n);
                self.editor.selected = picks.get(next).copied();
                false
            }
            "align" | "align-lamps" => self.align(None, id == "align")?,
            "align-one" => self.align(Some(selected.ok_or("Select an item first")?), false)?,
            "undo" | "redo" => {
                let next = self
                    .editor
                    .history(Layout::of(&self.show), id == "redo")
                    .ok_or("No layout history")?;
                self.editor.selected = None;
                self.place(&next)
            }
            "load-layout" => {
                let Some(path) = file.or_else(|| {
                    rfd::FileDialog::new()
                        .add_filter("3D layout", &["s3d"])
                        .pick_file()
                }) else {
                    return Ok(());
                };
                let layout = Layout::read(&path)?;
                self.editor.remember(Layout::of(&self.show));
                self.editor.selected = None;
                self.apply_layout(&layout, true);
                self.editor.dirty = false;
                true
            }
            _ => {
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                match id {
                    "deck" | "truss" | "riser" | "screen" | "mask" => {
                        let kind = match id {
                            "deck" => StageObjectKind::Stage,
                            "truss" => StageObjectKind::Truss,
                            "riser" => StageObjectKind::Riser,
                            "screen" => StageObjectKind::Screen,
                            _ => StageObjectKind::Mask,
                        };
                        self.editor.selected = Some(next.insert(kind, self.stage.center));
                    }
                    "tower" => self.editor.selected = Some(next.insert_tower(self.stage.center)),
                    "prop-console" => {
                        self.editor.selected = Some(next.insert_prop(
                            "M32R",
                            RiserStyle::Console,
                            [0.52, 0.62],
                            self.stage.center,
                        ))
                    }
                    "prop-speaker" => {
                        self.editor.selected = Some(next.insert_prop(
                            "PA Speaker",
                            RiserStyle::Speaker,
                            [0.44, 0.42],
                            self.stage.center,
                        ))
                    }
                    "prop-sub" => {
                        self.editor.selected = Some(next.insert_prop(
                            "Subwoofer",
                            RiserStyle::Subwoofer,
                            [0.68, 0.64],
                            self.stage.center,
                        ))
                    }
                    "prop-stairs" => {
                        self.editor.selected = Some(next.insert_prop(
                            "Stairs",
                            RiserStyle::Stairs,
                            [1.0, 0.9],
                            self.stage.center,
                        ))
                    }
                    "prop-mist" => {
                        self.editor.selected = Some(next.insert_prop(
                            "MM-500S",
                            RiserStyle::Mist,
                            [0.47, 0.24],
                            self.stage.center,
                        ))
                    }
                    "stage-50" | "stage-80" | "stage-100" => {
                        let Some(Pick::Object(n)) = selected else {
                            return Err("Select a stage first".into());
                        };
                        let h = match id {
                            "stage-50" => 0.50,
                            "stage-80" => 0.80,
                            _ => 1.00,
                        };
                        next.set_stage_height(n, h);
                    }
                    "deck-style" => {
                        let Some(Pick::Object(n)) = selected else {
                            return Err("Select a stage or riser first".into());
                        };
                        next.toggle_stage_style(n);
                    }
                    "both" | "start-post" | "end-post" | "suspend" | "rail" | "flat" => {
                        let Some(Pick::Object(n)) = selected else {
                            return Err("Select a truss first".into());
                        };
                        next.support_mode(
                            n,
                            match id {
                                "both" => Some(Support::Both),
                                "start-post" => Some(Support::Start),
                                "end-post" => Some(Support::End),
                                "suspend" => Some(Support::Suspended),
                                "rail" => Some(Support::Rail),
                                _ => None,
                            },
                        );
                    }
                    "up" | "down" if matches!(selected, Some(Pick::Object(_))) => {
                        if let Some(Pick::Object(n)) = selected {
                            next.change_height(
                                n,
                                self.stage.rig.truss_height,
                                if id == "up" { 0.1 } else { -0.1 },
                            );
                        }
                    }
                    "tripod" => {
                        let Some(Pick::Lamp(n)) = selected else {
                            return Err("Select a fixture first".into());
                        };
                        if !next.style.tripods.insert(n) {
                            next.style.tripods.remove(&n);
                        }
                    }
                    cmd if cmd.starts_with("model-") => {
                        let Some(Pick::Lamp(n)) = selected else {
                            return Err("Select a fixture first".into());
                        };
                        if cmd == "model-auto" {
                            next.style.models.remove(&n);
                        } else {
                            let k = cmd[6..].parse::<usize>()?;
                            next.style
                                .models
                                .insert(n, *Kind::ALL.get(k).ok_or("Unknown model")?);
                        }
                    }
                    "remove" => {
                        let Some(Pick::Object(n)) = selected else {
                            return Err(
                                "Select a stage object. Fixtures are controlled by the patch."
                                    .into(),
                            );
                        };
                        next.remove(n);
                        self.editor.selected = None;
                    }
                    _ => {
                        let pick = selected.ok_or("Select a fixture or stage object first")?;
                        let mut delta = [0.; 3];
                        let mut yaw = 0.;
                        let mut pitch = 0.;
                        let mut size = [0.; 2];
                        match id {
                            "up" => delta[1] = 0.1,
                            "down" => delta[1] = -0.1,
                            "left-yaw" => yaw = -5.,
                            "right-yaw" => yaw = 5.,
                            "pitch-up" => pitch = -5.,
                            "pitch-down" => pitch = 5.,
                            "wider" => size[0] = 0.1,
                            "narrower" => size[0] = -0.1,
                            "deeper" => size[1] = 0.1,
                            "shallower" => size[1] = -0.1,
                            _ => return Ok(()),
                        }
                        next.move_by(pick, delta, yaw, pitch, size);
                    }
                }
                if before == next {
                    return Err("This tool does not apply to the selection".into());
                }
                self.editor.remember(before);
                self.place(&next)
            }
        };
        if upload {
            gpu.upload(&mut self.stage);
        }
        Ok(())
    }

    pub fn ui_action(
        &mut self,
        act: crate::ui::UiAction,
        gpu: &mut Gpu,
    ) -> Result<Option<&'static str>> {
        use crate::ui::UiAction;
        match act {
            UiAction::Command(cmd) => return Ok(Some(cmd)),
            UiAction::ToggleUi | UiAction::SetFilter(_) => return Ok(None),
            UiAction::Select(pick) => {
                if self.mode != Mode::Demo {
                    self.editing()?;
                }
                self.editor.selected = Some(pick);
                return Ok(None);
            }
            UiAction::InspectSelected => {
                if let Some(Pick::Lamp(id)) = self.editor.selected {
                    if let Some(idx) = self.show.source_ids.iter().position(|&s| s == id) {
                        self.inspect(idx)?;
                    }
                }
                return Ok(None);
            }
            UiAction::Nudge {
                delta,
                yaw,
                pitch,
                size,
            } => {
                self.editing()?;
                let pick = self
                    .editor
                    .selected
                    .ok_or("Select a fixture or stage object first")?;
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                next.move_by(pick, delta, yaw, pitch, size);
                if before != next {
                    self.editor.remember(before);
                    if self.place(&next) {
                        gpu.upload(&mut self.stage);
                    }
                }
            }
            UiAction::HeightStep(step) => {
                self.editing()?;
                let Some(Pick::Object(n)) = self.editor.selected else {
                    return Err("Select a stage object first".into());
                };
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                next.change_height(n, self.stage.rig.truss_height, step);
                if before != next {
                    self.editor.remember(before);
                    if self.place(&next) {
                        gpu.upload(&mut self.stage);
                    }
                }
            }
            UiAction::SetDeckStyle(style) => {
                self.editing()?;
                let Some(Pick::Object(n)) = self.editor.selected else {
                    return Err("Select a stage first".into());
                };
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                next.set_deck_style(n, style);
                if before != next {
                    self.editor.remember(before);
                    if self.place(&next) {
                        gpu.upload(&mut self.stage);
                    }
                }
            }
            UiAction::SetRiserStyle(style) => {
                self.editing()?;
                let Some(Pick::Object(n)) = self.editor.selected else {
                    return Err("Select a riser first".into());
                };
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                next.set_riser_style(n, style);
                if before != next {
                    self.editor.remember(before);
                    if self.place(&next) {
                        gpu.upload(&mut self.stage);
                    }
                }
            }
            UiAction::CycleModel(dir) => {
                self.editing()?;
                let Some(Pick::Lamp(n)) = self.editor.selected else {
                    return Err("Select a fixture first".into());
                };
                let Some(idx) = self.show.source_ids.iter().position(|&s| s == n) else {
                    return Ok(None);
                };
                let current = Kind::for_lamp(&self.show, idx);
                let pos = Kind::ALL
                    .iter()
                    .position(|&k| k == current)
                    .unwrap_or(0) as isize;
                let total = Kind::ALL.len() as isize;
                let next_idx = ((pos + dir as isize) % total + total) % total;
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                next.style.models.insert(n, Kind::ALL[next_idx as usize]);
                if before != next {
                    self.editor.remember(before);
                    if self.place(&next) {
                        gpu.upload(&mut self.stage);
                    }
                }
            }
            UiAction::ModelAuto => {
                self.editing()?;
                let Some(Pick::Lamp(n)) = self.editor.selected else {
                    return Err("Select a fixture first".into());
                };
                let before = Layout::of(&self.show);
                let mut next = before.clone();
                next.style.models.remove(&n);
                if before != next {
                    self.editor.remember(before);
                    if self.place(&next) {
                        gpu.upload(&mut self.stage);
                    }
                }
            }
        }
        Ok(None)
    }
}

pub fn may_discard(v: &Viewer) -> bool {
    !v.editor.dirty
        || rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Syndocal 3D")
            .set_description("3D配置が未保存です。変更を破棄しますか？")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
}
