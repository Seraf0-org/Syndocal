import type { CueSummary } from "./types";

export type SceneCueKind = "TIMELINE" | "FX" | "STATIC";

export function sceneCueKind(
  cue: Pick<CueSummary, "child_timeline" | "effect_targets" | "inert_effects">,
): SceneCueKind {
  if (cue.child_timeline) return "TIMELINE";
  // A scene that holds effects is an FX scene even when none of them outputs
  // anything (an empty Media path, a zero-target rack), as Daslight labels it.
  return cue.effect_targets.length > 0 || (cue.inert_effects ?? 0) > 0 ? "FX" : "STATIC";
}
