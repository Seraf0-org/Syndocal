import { createMemo, createSignal, For, Show } from "solid-js";
import {
  builtinFxColorPalettes,
  cloneFxPaletteStops,
  customFxColorPalettes,
  DASLIGHT_FX_PALETTE_MAX_STOPS,
  DASLIGHT_FX_PALETTE_MIN_STOPS,
  fxPaletteColorToHex,
  normalizeFxPaletteStops,
  type FxColorPaletteDefinition,
} from "../fxColorPalettes";
import type { ColorEffectStop, EffectKind, ReferencePaletteSummary } from "../types";
import { FxFold } from "./FxEditorControls";

export interface FxColorPaletteLibraryPanelProps {
  effectType: EffectKind;
  palettes: ReferencePaletteSummary[];
  onApply: (palette: FxColorPaletteDefinition) => void | Promise<void>;
  onCreate: (label: string, stops: ColorEffectStop[]) => Promise<number | null>;
  onUpdate: (paletteId: number, label: string, stops: ColorEffectStop[]) => void | Promise<void>;
  onRemove: (paletteId: number, label: string) => boolean | Promise<boolean>;
}

const initialPalette = builtinFxColorPalettes[0];

export function FxColorPaletteLibraryPanel(props: FxColorPaletteLibraryPanelProps) {
  const [selectedId, setSelectedId] = createSignal(initialPalette.id);
  const [markedId, setMarkedId] = createSignal<string | null>(null);
  const [draftLabel, setDraftLabel] = createSignal(`${initialPalette.label} Custom`);
  const [draftStops, setDraftStops] = createSignal(cloneFxPaletteStops(initialPalette.stops));
  const [status, setStatus] = createSignal("");
  const [busy, setBusy] = createSignal(false);

  const palettes = createMemo(() => [
    ...builtinFxColorPalettes,
    ...customFxColorPalettes(props.palettes),
  ]);
  const selectedPalette = createMemo(() =>
    palettes().find((palette) => palette.id === selectedId()) ?? palettes()[0]);
  const selectedCustomId = createMemo(() => selectedPalette()?.customPaletteId ?? null);
  const orderedDraftStops = createMemo(() => normalizeFxPaletteStops(draftStops()));
  const draftError = createMemo(() => {
    const stops = orderedDraftStops();
    if (stops.length < DASLIGHT_FX_PALETTE_MIN_STOPS || stops.length > DASLIGHT_FX_PALETTE_MAX_STOPS) return "FX palettes require 1 to 255 color stops.";
    if (stops.some((stop, index) => index > 0 && stop.position <= stops[index - 1].position)) {
      return "Each color stop needs a unique position.";
    }
    if (!draftLabel().trim()) return "Palette label is required.";
    return "";
  });
  const loadPalette = (palette: FxColorPaletteDefinition) => {
    setSelectedId(palette.id);
    setMarkedId(palette.id);
    setDraftLabel(palette.customPaletteId ? palette.label : `${palette.label} Custom`);
    setDraftStops(cloneFxPaletteStops(palette.stops));
    setStatus(`${palette.label}: ${palette.stops.length} colors loaded.`);
  };

  const updateStop = (index: number, patch: Partial<ColorEffectStop>) => {
    setDraftStops(orderedDraftStops().map((stop, candidateIndex) =>
      candidateIndex === index
        ? {
            ...stop,
            ...patch,
            color: patch.color ? { ...patch.color } : { ...stop.color },
          }
        : { ...stop, color: { ...stop.color } }));
  };

  const addStop = () => {
    const stops = orderedDraftStops();
    if (stops.length >= DASLIGHT_FX_PALETTE_MAX_STOPS) return;
    if (stops.length === 1) {
      const position = stops[0].position < 0.5 ? 1 : 0;
      setDraftStops([...stops, { position, color: { ...stops[0].color } }]);
      return;
    }
    let left = stops[0];
    let right = stops[1];
    let largestGap = (right?.position ?? 1) - (left?.position ?? 0);
    for (let index = 1; index < stops.length - 1; index += 1) {
      const gap = stops[index + 1].position - stops[index].position;
      if (gap > largestGap) {
        largestGap = gap;
        left = stops[index];
        right = stops[index + 1];
      }
    }
    if (!left || !right) return;
    setDraftStops([...stops, {
      position: (left.position + right.position) / 2,
      color: {
        red: Math.round((left.color.red + right.color.red) / 2),
        green: Math.round((left.color.green + right.color.green) / 2),
        blue: Math.round((left.color.blue + right.color.blue) / 2),
      },
    }]);
  };

  const runBusy = async (operation: () => Promise<void>) => {
    if (busy()) return;
    setBusy(true);
    try {
      await operation();
    } finally {
      setBusy(false);
    }
  };

  const createPalette = () => runBusy(async () => {
    if (draftError()) return;
    const paletteId = await props.onCreate(draftLabel().trim(), orderedDraftStops());
    if (paletteId === null) return;
    setSelectedId(`custom:${paletteId}`);
    setMarkedId(`custom:${paletteId}`);
    setStatus(`Created ${draftLabel().trim()} with ${orderedDraftStops().length} colors.`);
  });

  const updatePalette = () => runBusy(async () => {
    const paletteId = selectedCustomId();
    if (paletteId === null || draftError()) return;
    await props.onUpdate(paletteId, draftLabel().trim(), orderedDraftStops());
    setStatus(`Updated ${draftLabel().trim()}.`);
  });

  const applyPalette = (palette: FxColorPaletteDefinition | undefined) => runBusy(async () => {
    if (!palette) return;
    await props.onApply({ ...palette, stops: cloneFxPaletteStops(palette.stops) });
    setStatus(`${palette.label} applied to ${props.effectType}.`);
  });

  const removePalette = () => runBusy(async () => {
    const paletteId = selectedCustomId();
    if (paletteId === null) return;
    const removed = await props.onRemove(paletteId, selectedPalette()?.label ?? draftLabel());
    if (!removed) return;
    loadPalette(initialPalette);
    setStatus(`Removed custom palette ${paletteId}.`);
  });

  // Colour FX use the library directly. Other families only use it to add a
  // separate Colour layer, so it stays one folded row there.
  const ownsPalette = () => props.effectType === "Color" || props.effectType === "ColorMapping";

  // Daslight's palette menu: every palette with its colors, one press applies
  // it. The pressed palette is also the one the editor below starts from.
  const paletteMenu = () => (
    <div class="fxColorPaletteMenu" role="group" aria-label={`Palette for ${props.effectType} FX`}>
      <For each={palettes()}>
        {(palette) => (
          <button
            type="button"
            data-fx-color-palette={palette.id}
            aria-pressed={palette.id === markedId()}
            disabled={busy()}
            onClick={() => {
              loadPalette(palette);
              void applyPalette(palette);
            }}
          >
            <span data-no-localize>{palette.label}</span>
            <i aria-hidden="true">
              <For each={palette.stops}>
                {(stop) => <b style={{ background: fxPaletteColorToHex(stop.color) }} />}
              </For>
            </i>
          </button>
        )}
      </For>
    </div>
  );

  const paletteSelect = () => (
    <>
      <header>
        <label>
          Palette
          <select
            value={selectedPalette()?.id ?? initialPalette.id}
            aria-label={`Palette for ${props.effectType} FX`}
            onInput={(event) => {
              const palette = palettes().find((candidate) => candidate.id === event.currentTarget.value);
              if (palette) loadPalette(palette);
            }}
          >
            <optgroup label="Built-in">
              <For each={builtinFxColorPalettes}>
                {(palette) => <option value={palette.id} data-no-localize>{palette.label}</option>}
              </For>
            </optgroup>
            <Show when={customFxColorPalettes(props.palettes).length > 0}>
              <optgroup label="Project custom">
                <For each={customFxColorPalettes(props.palettes)}>
                  {(palette) => <option value={palette.id} data-no-localize>{palette.label}</option>}
                </For>
              </optgroup>
            </Show>
          </select>
        </label>
        <button type="button" disabled={busy()} onClick={() => void applyPalette(selectedPalette())}>
          Add Colour layer
        </button>
      </header>
      <div class="fxColorPaletteSwatches" aria-label={`${selectedPalette()?.label ?? "Palette"} colors`}>
        <For each={selectedPalette()?.stops ?? []}>
          {(stop, index) => (
            <span
              style={{ background: fxPaletteColorToHex(stop.color) }}
              title={`${Math.round(stop.position * 100)}% ${fxPaletteColorToHex(stop.color)}`}
              aria-label={`Color ${index() + 1}: ${fxPaletteColorToHex(stop.color)}`}
            />
          )}
        </For>
      </div>
    </>
  );

  const library = () => (
    <section
      class="fxColorPaletteLibrary"
      aria-label={`Color palettes for ${props.effectType} FX`}
      data-fx-color-palette-library={props.effectType}
      data-built-in-palette-count={builtinFxColorPalettes.length}
    >
      <Show when={ownsPalette()} fallback={paletteSelect()}>
        {paletteMenu()}
      </Show>
      <details class="fxColorPaletteEditorDisclosure">
        <summary>Edit / create palette</summary>
        <div class="fxColorPaletteEditor" data-fx-color-palette-editor>
          <label class="fxColorPaletteLabel">
            Palette label
            <input
              maxlength="64"
              value={draftLabel()}
              onInput={(event) => setDraftLabel(event.currentTarget.value)}
            />
          </label>
          <div class="fxColorPaletteStopList" aria-label="Editable FX palette colors">
            <For each={orderedDraftStops()}>
              {(stop, index) => (
                <div class="fxColorPaletteStopRow">
                  <span class="tabularNums">{index() + 1}</span>
                  <input
                    type="color"
                    value={fxPaletteColorToHex(stop.color)}
                    aria-label={`FX palette color ${index() + 1}`}
                    onInput={(event) => {
                      const hex = event.currentTarget.value.slice(1);
                      updateStop(index(), { color: {
                        red: Number.parseInt(hex.slice(0, 2), 16) * 257,
                        green: Number.parseInt(hex.slice(2, 4), 16) * 257,
                        blue: Number.parseInt(hex.slice(4, 6), 16) * 257,
                      } });
                    }}
                  />
                  <output class="tabularNums">{fxPaletteColorToHex(stop.color)}</output>
                  <label>
                    Position
                    <input
                      class="tabularNums"
                      type="number"
                      min="0"
                      max="1"
                      step="0.0001"
                      value={stop.position.toFixed(4)}
                      onChange={(event) => updateStop(index(), { position: Number(event.currentTarget.value) })}
                    />
                  </label>
                  <button
                    type="button"
                    aria-label={`Remove FX palette color ${index() + 1}`}
                    title="Remove color"
                    disabled={orderedDraftStops().length <= DASLIGHT_FX_PALETTE_MIN_STOPS}
                    onClick={() => setDraftStops(orderedDraftStops()
                      .filter((_, candidate) => candidate !== index()))}
                  >
                    <span aria-hidden="true">×</span>
                  </button>
                </div>
              )}
            </For>
          </div>
          <div class="fxColorPaletteEditorActions">
            <button type="button" disabled={orderedDraftStops().length >= DASLIGHT_FX_PALETTE_MAX_STOPS} onClick={addStop}>Add color</button>
            <button type="button" class="primary" disabled={busy() || Boolean(draftError())} onClick={() => void createPalette()}>
              Save as new
            </button>
            <button type="button" disabled={busy() || selectedCustomId() === null || Boolean(draftError())} onClick={() => void updatePalette()}>
              Update custom
            </button>
            <button
              type="button"
              class="danger"
              disabled={busy() || selectedCustomId() === null}
              onClick={() => void removePalette()}
            >
              Remove custom
            </button>
          </div>
          <Show when={draftError()}>
            {(error) => <p class="fieldError textPretty" role="alert">{error()}</p>}
          </Show>
          <Show when={status()}>
            <p class="hint textPretty" role="status">{status()}</p>
          </Show>
        </div>
      </details>
    </section>
  );

  return (
    <Show
      when={ownsPalette()}
      fallback={<FxFold name="colour-layer" label="Add Colour layer">{library()}</FxFold>}
    >
      <Show
        when={props.effectType === "Color"}
        fallback={<FxFold name="palette" label="Fill with a palette">{library()}</FxFold>}
      >
        {library()}
      </Show>
    </Show>
  );
}
