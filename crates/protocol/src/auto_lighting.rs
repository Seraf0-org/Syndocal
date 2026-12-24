//! Auto Lighting: scenes chosen from the live sound, on the beat.

use serde::{Deserialize, Serialize};

use crate::CueId;

pub const MAX_AUTO_LIGHTING_SCENES_PER_LEVEL: usize = 64;
pub const MAX_AUTO_LIGHTING_EXCLUDED_GROUPS: usize = 64;
pub const MAX_AUTO_LIGHTING_BEATS_PER_CHANGE: u16 = 256;
pub const MAX_AUTO_LIGHTING_FADE_MS: u64 = 60_000;

/// How full the music is, compared with the last two minutes.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SongLevel {
    Calm,
    #[default]
    Normal,
    Peak,
}

/// Saved with the project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AutoLightingConfig {
    pub calm_cue_ids: Vec<CueId>,
    pub normal_cue_ids: Vec<CueId>,
    pub peak_cue_ids: Vec<CueId>,
    /// Beats between scenes while the level stays the same.
    pub beats_per_change: u16,
    /// Fade into every scene; `None` keeps each scene's own fade.
    pub fade_ms: Option<u64>,
    /// 0 to 100: how readily the music counts as `Peak`.
    pub sensitivity: u8,
    /// A scene that lights a fixture of these groups is never chosen.
    pub excluded_group_ids: Vec<String>,
    /// Set the desk clock from the music whenever live audio is running and
    /// neither a timeline nor another clock is in charge.
    pub follow_tempo: bool,
}

impl Default for AutoLightingConfig {
    fn default() -> Self {
        Self {
            calm_cue_ids: Vec::new(),
            normal_cue_ids: Vec::new(),
            peak_cue_ids: Vec::new(),
            beats_per_change: 16,
            fade_ms: None,
            sensitivity: 50,
            excluded_group_ids: Vec::new(),
            follow_tempo: false,
        }
    }
}

impl AutoLightingConfig {
    pub fn scenes(&self, level: SongLevel) -> &[CueId] {
        match level {
            SongLevel::Calm => &self.calm_cue_ids,
            SongLevel::Normal => &self.normal_cue_ids,
            SongLevel::Peak => &self.peak_cue_ids,
        }
    }

    pub fn all_scenes(&self) -> impl Iterator<Item = CueId> + '_ {
        [SongLevel::Calm, SongLevel::Normal, SongLevel::Peak]
            .into_iter()
            .flat_map(|level| self.scenes(level).iter().copied())
    }

    pub fn validate(&self) -> Result<(), String> {
        for level in [SongLevel::Calm, SongLevel::Normal, SongLevel::Peak] {
            let scenes = self.scenes(level);
            if scenes.len() > MAX_AUTO_LIGHTING_SCENES_PER_LEVEL {
                return Err(format!(
                    "Auto Lighting takes at most {MAX_AUTO_LIGHTING_SCENES_PER_LEVEL} scenes per level"
                ));
            }
            for (index, cue_id) in scenes.iter().enumerate() {
                if *cue_id == 0 || scenes[..index].contains(cue_id) {
                    return Err(format!(
                        "Auto Lighting scene {cue_id} is invalid or listed twice in one level"
                    ));
                }
            }
        }
        if !(1..=MAX_AUTO_LIGHTING_BEATS_PER_CHANGE).contains(&self.beats_per_change) {
            return Err(format!(
                "Auto Lighting beats per change must be from 1 to {MAX_AUTO_LIGHTING_BEATS_PER_CHANGE}"
            ));
        }
        if self.fade_ms.is_some_and(|fade| fade > MAX_AUTO_LIGHTING_FADE_MS) {
            return Err(format!(
                "Auto Lighting fade must not exceed {MAX_AUTO_LIGHTING_FADE_MS} ms"
            ));
        }
        if self.sensitivity > 100 {
            return Err("Auto Lighting sensitivity must be from 0 to 100".to_string());
        }
        if self.excluded_group_ids.len() > MAX_AUTO_LIGHTING_EXCLUDED_GROUPS {
            return Err(format!(
                "Auto Lighting takes at most {MAX_AUTO_LIGHTING_EXCLUDED_GROUPS} excluded groups"
            ));
        }
        Ok(())
    }

    /// What a project file may restore: a damaged setting falls back to its
    /// default instead of stopping the load.
    pub fn sanitized(mut self) -> Self {
        for scenes in [
            &mut self.calm_cue_ids,
            &mut self.normal_cue_ids,
            &mut self.peak_cue_ids,
        ] {
            let mut kept = Vec::new();
            for cue_id in scenes.drain(..) {
                if cue_id != 0
                    && !kept.contains(&cue_id)
                    && kept.len() < MAX_AUTO_LIGHTING_SCENES_PER_LEVEL
                {
                    kept.push(cue_id);
                }
            }
            *scenes = kept;
        }
        let defaults = Self::default();
        if !(1..=MAX_AUTO_LIGHTING_BEATS_PER_CHANGE).contains(&self.beats_per_change) {
            self.beats_per_change = defaults.beats_per_change;
        }
        self.fade_ms = self.fade_ms.map(|fade| fade.min(MAX_AUTO_LIGHTING_FADE_MS));
        self.sensitivity = self.sensitivity.min(100);
        self.excluded_group_ids
            .truncate(MAX_AUTO_LIGHTING_EXCLUDED_GROUPS);
        self
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum AutoLightingMode {
    #[default]
    Off,
    Running,
    /// Somebody pressed Hold or used a scene or blackout by hand.
    Hold,
    /// A timeline or external timecode took over; it stays on hold afterwards.
    Timeline,
    /// On, but no live sound is arriving. The current scene stays.
    NoSound,
}

/// Never saved.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AutoLightingStatus {
    pub mode: AutoLightingMode,
    /// What the sound says, also while nothing is switched.
    pub heard_level: SongLevel,
    /// Set by the operator; `None` follows the sound.
    pub fixed_level: Option<SongLevel>,
    pub current_cue_id: Option<CueId>,
    pub change_count: u64,
    pub next_change_beat: Option<u64>,
    /// The desk clock currently comes from the music.
    pub following_tempo: bool,
    /// Listed scenes that cannot be chosen: deleted, moving on by themselves,
    /// or lighting an excluded group.
    pub unusable_cue_ids: Vec<CueId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AutoLightingSnapshot {
    pub config: AutoLightingConfig,
    pub status: AutoLightingStatus,
}

impl AutoLightingSnapshot {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Live operation of Auto Lighting. Nothing here is saved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AutoLightingAction {
    Start,
    /// Leaves the current scene on.
    Stop,
    Hold,
    Resume,
    /// Change to another scene on the next beat.
    Next,
    FixLevel {
        level: Option<SongLevel>,
    },
}
