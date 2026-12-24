import { defaultAutoLightingStatus } from "./projectSnapshot.ts";
import type { AutoLightingConfig, AutoLightingSnapshot, SongLevel } from "./types";

export const SONG_LEVELS: readonly SongLevel[] = ["Calm", "Normal", "Peak"];

export const defaultAutoLighting = (): AutoLightingSnapshot => ({
  config: {
    calm_cue_ids: [],
    normal_cue_ids: [],
    peak_cue_ids: [],
    beats_per_change: 16,
    fade_ms: null,
    sensitivity: 50,
    excluded_group_ids: [],
    follow_tempo: false,
  },
  status: defaultAutoLightingStatus(),
});

const sceneKeys = { Calm: "calm_cue_ids", Normal: "normal_cue_ids", Peak: "peak_cue_ids" } as const;

export const autoLightingScenes = (config: AutoLightingConfig, level: SongLevel): number[] => config[sceneKeys[level]];

/** Add the scene to a level, or take it out if it is already there. */
export const toggleAutoLightingScene = (config: AutoLightingConfig, level: SongLevel, cueId: number): AutoLightingConfig => {
  const scenes = autoLightingScenes(config, level);
  return {
    ...config,
    [sceneKeys[level]]: scenes.includes(cueId) ? scenes.filter((id) => id !== cueId) : [...scenes, cueId],
  };
};

const DANGEROUS_GROUP = /laser|strobe|レーザー|ストロボ/i;

/** Fixture groups that Auto Lighting leaves out unless the operator says otherwise. */
export const groupsToLeaveOut = (groupIds: readonly string[]): string[] =>
  groupIds.filter((groupId) => DANGEROUS_GROUP.test(groupId));

/**
 * The stored settings. Until a scene or a group is chosen, laser and strobe
 * groups are proposed as left out; the first change stores that.
 */
export const currentAutoLighting = (
  snapshot: { auto_lighting?: AutoLightingSnapshot | null; fixtures: readonly { group_ids: string[] }[] },
): AutoLightingSnapshot => {
  const stored = snapshot.auto_lighting ?? defaultAutoLighting();
  const untouched = stored.config.excluded_group_ids.length === 0
    && SONG_LEVELS.every((level) => autoLightingScenes(stored.config, level).length === 0);
  if (!untouched) return stored;
  const groupIds = [...new Set(snapshot.fixtures.flatMap((fixture) => fixture.group_ids))].sort();
  return { ...stored, config: { ...stored.config, excluded_group_ids: groupsToLeaveOut(groupIds) } };
};
