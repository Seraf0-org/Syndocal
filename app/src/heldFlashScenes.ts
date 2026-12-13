import { createEffect, onCleanup } from "solid-js";

type MaybePromise = void | Promise<void>;

/**
 * Momentary Flash Scenes currently held on one surface. The release is the
 * safety-lowering half of an activation already issued, so it is never gated:
 * it also runs when the surface loses its Bank authority or unmounts, because
 * the pad that would have received pointer-up or key-up is then gone.
 */
export const createHeldFlashScenes = (options: {
  available: () => boolean;
  onTrigger: (cueId: number) => MaybePromise;
  onRelease: (cueId: number) => MaybePromise;
}) => {
  const held = new Set<number>();
  const release = (cueId: number) => {
    if (!held.delete(cueId)) return;
    void options.onRelease(cueId);
  };
  const begin = (cueId: number) => {
    if (held.has(cueId)) return;
    held.add(cueId);
    void options.onTrigger(cueId);
  };
  const releaseAll = () => {
    for (const cueId of [...held]) release(cueId);
  };
  createEffect(() => {
    if (!options.available()) releaseAll();
  });
  onCleanup(releaseAll);
  return { begin, release };
};
