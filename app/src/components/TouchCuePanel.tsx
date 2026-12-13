import { createComputed, createEffect, createMemo, createSignal, For, Show, onCleanup } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import type { CueSummary, EngineSnapshot } from "../types";
import { cueIdentityCss } from "../identityColor";
import { authoredCueLiveModifier } from "../cueLiveModifier";
import { bankAuthorityIssueMessage, type FullBankAuthoritySnapshot } from "../bankAuthority";
import {
  computeScenePlaybackIndicator,
  formatScenePlaybackTime,
  sceneHasDynamicPlayback,
} from "../scenePlaybackProgress";
import { createHeldFlashScenes } from "../heldFlashScenes";
import { touchSceneActive, touchSceneBanks } from "../touchScenePanel";
import "./TouchCuePanel.css";

type MaybePromise = void | Promise<void>;

interface TouchSceneBankRow {
  id: number;
  label: string;
  cues: CueSummary[];
}

interface TouchCuePanelProps {
  bankAuthority: FullBankAuthoritySnapshot;
  snapshot: EngineSnapshot;
  onTriggerCue: (cueId: number) => MaybePromise;
  onReleaseCue: (cueId: number) => MaybePromise;
}

/**
 * Control > Lighting Scene panel: every Scene grouped by Bank, scrolled inside
 * the panel. Press fires; pressing an active Scene releases it; Flash Scenes
 * are momentary, matching the Edit > Lighting Scene matrix.
 */
export function TouchCuePanel(props: TouchCuePanelProps) {
  const { begin: beginFlash, release: releaseFlash } = createHeldFlashScenes({
    available: () => props.bankAuthority.issue === null,
    onTrigger: (cueId) => props.onTriggerCue(cueId),
    onRelease: (cueId) => props.onReleaseCue(cueId),
  });
  // Every engine snapshot deserializes fresh Bank and Cue objects. Keep the
  // rows keyed by id, or each poll remounts the pads and a press that spans
  // one loses its click or its Flash release.
  const [banks, setBanks] = createStore<TouchSceneBankRow[]>([]);
  const bankRows = () => touchSceneBanks(props.bankAuthority)
    .map(({ bank, cues }) => ({ id: bank.id, label: bank.label, cues }));
  createComputed(() => setBanks(reconcile(bankRows(), { key: "id" })));
  const effectsById = createMemo(
    () => new Map((props.snapshot.effects ?? []).map((effect) => [effect.id, effect] as const)),
  );
  const directChildTransportByCueId = createMemo(
    () => new Map((props.snapshot.direct_child_timeline_transports ?? []).map((transport) => [transport.cue_id, transport] as const)),
  );
  const cueActivatedAt = new Map<number, number>();
  let directChildSampledAt = typeof performance !== "undefined" ? performance.now() : 0;
  createEffect(() => {
    void props.snapshot.direct_child_timeline_transports;
    directChildSampledAt = typeof performance !== "undefined" ? performance.now() : 0;
  });
  const activeDynamicCueIds = createMemo(() => {
    const now = typeof performance !== "undefined" ? performance.now() : 0;
    const activeSet = new Set<number>();
    const dynamicIds: number[] = [];
    for (const entry of banks) {
      for (const cue of entry.cues) {
        if (!touchSceneActive(cue, props.snapshot)) continue;
        activeSet.add(cue.id);
        if (!cueActivatedAt.has(cue.id)) {
          cueActivatedAt.set(cue.id, now);
        }
        if (sceneHasDynamicPlayback(cue)) {
          dynamicIds.push(cue.id);
        }
      }
    }
    for (const cueId of [...cueActivatedAt.keys()]) {
      if (!activeSet.has(cueId)) {
        cueActivatedAt.delete(cueId);
      }
    }
    return dynamicIds;
  });
  const [playbackNowMs, setPlaybackNowMs] = createSignal(
    typeof performance !== "undefined" ? performance.now() : 0,
  );
  createEffect(() => {
    if (activeDynamicCueIds().length === 0) return;
    if (typeof window === "undefined" || typeof window.requestAnimationFrame !== "function") return;
    setPlaybackNowMs(performance.now());
    let frameId = 0;
    const step = () => {
      setPlaybackNowMs(performance.now());
      frameId = window.requestAnimationFrame(step);
    };
    frameId = window.requestAnimationFrame(step);
    onCleanup(() => window.cancelAnimationFrame(frameId));
  });
  const playbackIndicator = (cue: CueSummary) => computeScenePlaybackIndicator({
    cue,
    nowMs: playbackNowMs(),
    activatedAtMs: cueActivatedAt.get(cue.id) ?? playbackNowMs(),
    bpm: props.snapshot.clock.bpm,
    effectsById: effectsById(),
    activeFade: props.snapshot.active_fade,
    cueLiveModifiers: props.snapshot.cue_live_modifiers,
    directChildTransport: directChildTransportByCueId().get(cue.id) ?? null,
    directChildSampledAtMs: directChildSampledAt,
  });

  return (
    <section class="touchScenePanel" aria-label="Scenes" data-touch-scene-panel>
      <Show
        when={props.bankAuthority.issue === null}
        fallback={
          <p class="empty" role="alert" data-bank-authority-unavailable={props.bankAuthority.issue?.kind}>
            {props.bankAuthority.issue ? bankAuthorityIssueMessage(props.bankAuthority.issue) : ""}
          </p>
        }
      >
        <Show when={banks.length > 0} fallback={<p class="empty">No scenes. Store one in Edit &gt; Lighting.</p>}>
          <For each={banks}>
            {(entry) => (
              <section class="touchSceneBank" aria-label={entry.label} data-touch-scene-bank={entry.id}>
                <h3 data-no-localize>{entry.label}</h3>
                <div class="touchSceneButtons">
                  <For each={entry.cues}>
                    {(cue: CueSummary) => {
                      const flash = () => authoredCueLiveModifier(cue).flash;
                      const active = () => touchSceneActive(cue, props.snapshot);
                      return (
                        <button
                          type="button"
                          class="touchSceneButton"
                          classList={{ active: active(), flash: flash() }}
                          aria-pressed={active()}
                          data-touch-scene={cue.id}
                          title={cue.label}
                          style={{
                            "--identity": cueIdentityCss(
                              cue.id,
                              cue.color,
                              "text",
                              cue.group_id,
                              cue.group_id ? props.snapshot.group_colors?.[cue.group_id] : null,
                            ),
                          }}
                          onPointerDown={(event) => {
                            if (!flash()) return;
                            event.preventDefault();
                            event.currentTarget.setPointerCapture(event.pointerId);
                            beginFlash(cue.id);
                          }}
                          onPointerUp={() => releaseFlash(cue.id)}
                          onPointerCancel={() => releaseFlash(cue.id)}
                          onKeyDown={(event) => {
                            if (!flash() || event.repeat || (event.key !== " " && event.key !== "Enter")) return;
                            event.preventDefault();
                            beginFlash(cue.id);
                          }}
                          onKeyUp={(event) => {
                            if (!flash() || (event.key !== " " && event.key !== "Enter")) return;
                            event.preventDefault();
                            releaseFlash(cue.id);
                          }}
                          onClick={(event) => {
                            if (flash()) {
                              event.preventDefault();
                              return;
                            }
                            void (active() ? props.onReleaseCue(cue.id) : props.onTriggerCue(cue.id));
                          }}
                        >
                          <span class="touchSceneButtonRow">
                            <span data-no-localize>{cue.cue_number || cue.id}</span>
                            <strong data-no-localize>{cue.label}</strong>
                          </span>
                          <Show when={active() && playbackIndicator(cue).showBar}>
                            {(() => {
                              const indicator = () => playbackIndicator(cue);
                              return (
                                <span class="touchSceneProgress" data-touch-scene-progress={cue.id}>
                                  <Show when={indicator().elapsedMs !== null}>
                                    <span class="touchSceneProgressMeta">
                                      <span class="tabularNums" data-no-localize>
                                        {formatScenePlaybackTime(indicator().elapsedMs!)}
                                      </span>
                                      <Show when={indicator().looping}>
                                        <span aria-hidden="true" data-no-localize>↻</span>
                                      </Show>
                                    </span>
                                  </Show>
                                  <progress
                                    max="1"
                                    value={indicator().progress}
                                    aria-label={`Scene ${cue.label} progress`}
                                  />
                                </span>
                              );
                            })()}
                          </Show>
                        </button>
                      );
                    }}
                  </For>
                </div>
              </section>
            )}
          </For>
        </Show>
      </Show>
    </section>
  );
}
