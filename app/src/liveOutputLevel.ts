import type { OutputControlTargetRole } from "./outputControlController";
import type { FrontendTauriInvoke } from "./tauriInvokeCommands";

/** The operator's own live controls. They only change the level of a running output. */
export type LiveOutputLevel =
  | { kind: "blackout"; target: OutputControlTargetRole; enabled: boolean }
  | { kind: "lighting_master"; level: number }
  | { kind: "group_submaster"; group_id: string; level: number }
  | { kind: "video_master"; level: number };

/**
 * Send one live level straight to the engine. The backend still refuses a
 * machine that does not own the output; a blackout resolves once it is visible.
 * Engaging a blackout has its own command because it is the one live level an
 * Operator Full Lock lets through; releasing it stays locked.
 */
export const setLiveOutputLevel = (invoke: FrontendTauriInvoke, level: LiveOutputLevel): Promise<void> =>
  level.kind === "blackout" && level.enabled
    ? invoke<void>("engage_live_blackout_v1", { target: level.target })
    : invoke<void>("set_live_output_level_v1", { level });

type LiveFaderLevel = Exclude<LiveOutputLevel, { kind: "blackout" }>;

const faderLanes = new Map<string, { next: LiveFaderLevel | null; done: Promise<void> }>();

/**
 * Drive one fader. Concurrent IPC calls may finish out of order, so each fader
 * sends one value at a time, skips the ones it was overtaken by and always
 * ends on the last value.
 */
export const setLiveFaderLevel = (invoke: FrontendTauriInvoke, level: LiveFaderLevel): Promise<void> => {
  const key = level.kind === "group_submaster" ? `group:${level.group_id}` : level.kind;
  const active = faderLanes.get(key);
  if (active) {
    active.next = level;
    return active.done;
  }
  const lane = { next: level as LiveFaderLevel | null, done: Promise.resolve() };
  faderLanes.set(key, lane);
  lane.done = (async () => {
    try {
      while (lane.next) {
        const current = lane.next;
        lane.next = null;
        await setLiveOutputLevel(invoke, current);
      }
    } finally {
      faderLanes.delete(key);
    }
  })();
  return lane.done;
};
