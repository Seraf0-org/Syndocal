//! Coordinate updates from the two read-only sources without coupling the
//! editor camera, selection or independent layout to the incoming patch.
use super::{
    layout::Layout, link::Link, pick::Pick, scene, show::Show, watch::Watch, Mode, Result, Viewer,
};

pub enum Source {
    File(Watch),
    Editor(Link),
}
impl Source {
    pub fn poll(&self) -> Option<std::result::Result<Show, String>> {
        match self {
            Self::File(w) => w.poll(),
            Self::Editor(l) => l.poll(),
        }
    }
}

#[derive(PartialEq, Debug)]
pub enum Change {
    None,
    Frame,
    Mesh,
}

impl Viewer {
    pub fn sync(&mut self, mut next: Show) -> Change {
        let incoming = Layout::of(&next);
        let first = self.mode == Mode::Demo;
        let moved = self.editor.source.as_ref() != Some(&incoming);
        self.editor.source = Some(incoming);
        if !first {
            // A newly patched ID keeps its mapped coordinates. Existing IDs
            // use local placements even if the patch was reordered.
            Layout::of(&self.show).apply(&mut next);
        }
        let mode = match self.mode {
            Mode::Demo => Mode::Saved,
            Mode::Cue(i) => match next.matching_cue(&self.show, i) {
                Some(n) if next.cue(n).is_ok() => Mode::Cue(n),
                _ => Mode::Saved,
            },
            mode => mode,
        };
        let changed = super::remount::retain(&mut self.models, &self.show, &mut next);
        if !first && self.show == next && mode == self.mode {
            return if moved { Change::Frame } else { Change::None };
        }
        if let Some(r) = &self.live {
            r.repatch(&next.patch);
        }
        if let Some(i) = self.inspect {
            self.inspect = if first {
                None
            } else {
                self.show
                    .source_ids
                    .get(i)
                    .and_then(|id| next.source_ids.iter().position(|n| n == id))
            };
            if self.inspect.is_none() {
                self.preset(0);
            }
        }
        if let Some(Pick::Lamp(id)) = self.editor.selected {
            if !next.source_ids.contains(&id) {
                self.editor.selected = None;
            }
        }
        let rebuild = first
            || changed
            || self.show.patch.stage_objects != next.patch.stage_objects
            || self.show.patch.video_outputs != next.patch.video_outputs
            || self.show.source_ids != next.source_ids
            || self
                .show
                .patch
                .fixtures
                .iter()
                .zip(&next.patch.fixtures)
                .any(|(a, b)| {
                    a.manufacturer != b.manufacturer
                        || a.profile_name != b.profile_name
                        || a.mode_name != b.mode_name
                        || a.label != b.label
                        || a.geometries != b.geometries
                        || a.controls != b.controls
                        || a.stage_layout != b.stage_layout
                        || a.plan_length != b.plan_length
                });
        self.mode = mode;
        self.show = next;
        if first {
            self.catalog = false;
            self.paused = false;
        }
        if rebuild {
            self.reload();
            if first {
                self.stage_view();
            }
            Change::Mesh
        } else {
            Change::Frame
        }
    }

    pub fn place(&mut self, layout: &Layout) -> bool {
        self.apply_layout(layout, false)
    }

    pub fn apply_layout(&mut self, layout: &Layout, fit: bool) -> bool {
        let surfaces = self.show.patch.video_outputs.clone();
        let previous = self.show.patch.stage_objects.clone();
        let mut reload = !self.show.style.tripods.is_empty()
            || !self.models.is_empty()
            || self.show.style != layout.style;
        if self.models.is_empty() {
            layout.apply(&mut self.show);
        } else {
            let mut next = self.show.clone();
            layout.apply(&mut next);
            super::remount::retain(&mut self.models, &self.show, &mut next);
            self.show = next;
        }
        if fit {
            self.reload();
            self.stage_view();
            return true;
        }
        reload |= previous != self.show.patch.stage_objects
            || surfaces != self.show.patch.video_outputs
            || !self.stage.rig.compatible(&self.show);
        if reload {
            // Keep the camera fixed as a drag changes the stage bounds.
            let (center, span, scale) = (self.stage.center, self.stage.span, self.stage.scale);
            self.reload();
            self.stage.center = center;
            self.stage.span = span;
            self.stage.scale = scale;
        } else {
            self.stage.rig.reposition(&self.show, &scene(&self.show));
        }
        reload
    }

    pub fn align(&mut self, only: Option<Pick>, include_stage: bool) -> Result<bool> {
        let source = self
            .editor
            .source
            .as_ref()
            .ok_or("Open a show or link the editor first")?;
        let current = Layout::of(&self.show);
        let mut next = current.clone();
        if !next.align(source, only, include_stage) {
            return Err("No matching object in 2D".into());
        }
        if current == next {
            return Ok(false);
        }
        self.editor.remember(current);
        if only.is_none() {
            self.editor.selected = None;
        }
        Ok(self.apply_layout(&next, only.is_none()))
    }
}
