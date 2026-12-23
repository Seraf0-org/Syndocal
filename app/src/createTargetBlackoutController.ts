import type { FrontendTauriInvoke } from "./tauriInvokeCommands";
import { BLACKOUT_STATUS_KEY, blackoutNotAppliedMessage, type OutputDriveStatus } from "./outputDriveStatus";
import { setLiveOutputLevel } from "./liveOutputLevel";
import type { OutputControlTargetRole } from "./outputControlController";

/** Operator blackout is authored target state (Lighting, Video or both). */
export function createTargetBlackoutController(options: {
  invoke: FrontendTauriInvoke;
  /**
   * Blackout is saved with the project, so the UI's project identity is one
   * step behind afterwards. Converging it must not hold the next key press.
   */
  refreshProjectAuthority?: () => Promise<unknown>;
  refreshSnapshot: () => Promise<unknown>;
  setMessage: (message: string, key?: string) => unknown;
  /** Drop the footer message owned by `key` (a no-op when another message replaced it). */
  clearMessage?: (key: string) => unknown;
  /**
   * Fresh read of whether this machine can change output state. A blocked
   * answer stops a blackout before any command is sent and names the reason;
   * an unknown answer never blocks.
   */
  checkOutputDrive?: () => Promise<OutputDriveStatus>;
}) {
  let pending = false;
  const blockedDrive = async (): Promise<Extract<OutputDriveStatus, { kind: "blocked" }> | null> => {
    if (!options.checkOutputDrive) return null;
    try {
      const drive = await options.checkOutputDrive();
      return drive.kind === "blocked" ? drive : null;
    } catch { return null; }
  };
  const set = async (target: OutputControlTargetRole, enabled: boolean) => {
    if (pending) return;
    pending = true;
    try {
      if (options.checkOutputDrive) {
        const blocked = await blockedDrive();
        if (blocked) {
          options.setMessage(blackoutNotAppliedMessage(blocked), BLACKOUT_STATUS_KEY);
          return;
        }
      }
      await setLiveOutputLevel(options.invoke, { kind: "blackout", target, enabled });
      void options.refreshProjectAuthority?.().catch((error) => options.setMessage(String(error)));
      await options.refreshSnapshot();
      options.clearMessage?.(BLACKOUT_STATUS_KEY);
    } catch (error) {
      // A refusal caused by the output role is explained as such, not as the
      // raw lease error; the keyed message is retired when the state changes.
      const blocked = await blockedDrive();
      options.setMessage(blocked ? blackoutNotAppliedMessage(blocked) : String(error), BLACKOUT_STATUS_KEY);
    } finally {
      pending = false;
    }
  };
  return {
    setLightingBlackout: (enabled: boolean) => set("lighting", enabled),
    setVideoBlackout: (enabled: boolean) => set("video", enabled),
    setAllBlackout: (enabled: boolean) => set("both", enabled),
  };
}
