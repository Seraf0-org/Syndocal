import { createMemo, createSignal, Index, onCleanup, onMount, Show } from "solid-js";
import type { FixtureLiveColorSegment } from "../fixtureLiveColor";
import type {
  MappingFixtureSegmentOrder,
  MappingFixtureVisualKind,
} from "../fixtureVisuals";
import { MAPPING_FIXTURE_DRAG_THRESHOLD_PX } from "../createMappingInteractionController";
import type { MappingStageTool } from "../mappingViewPresets";
import type { MappingFixturePhysicalCell2d } from "../mappingRuntime";
import { planStageFixtureLabels, type StageLabelViewport } from "../stageLabelLayout";
import {
  stageFixtureBodyDegrees,
  stageFixtureFacingDegrees,
  stageFixtureYawHandleScreenSizePx,
  stageFixtureYawHandlePoint,
  stageFixtureYawHandleWorldRadius,
  stageOverlayHandleMinimumHitSizePx,
} from "../stageOverlayLayout";
import {
  StageFixtureGlyph,
  StageFixtureLabel,
} from "./StageGlyphs";

export interface MappingFixture2D {
  id: number;
  label: string;
  addressOrder: number;
  dmxLabel: string;
  groupLabel: string;
  typeKey: string;
  visualKind: MappingFixtureVisualKind;
  x: number;
  z: number;
  width: number;
  height: number;
  segmentColumns: number;
  segmentRows: number;
  segmentOrder: MappingFixtureSegmentOrder;
  yaw: number;
  /** Faces along its beam; a row of cells keeps its mark square to the row. */
  facesBeam: boolean;
  /** Drawn as one cell, so the body can turn the same way as the 3D view. */
  singleCell: boolean;
  intensity: number;
  color: string;
  liveColorApplied?: boolean;
  liveColorValueSource?: "preview" | "attribute";
  liveSegments?: FixtureLiveColorSegment[];
  physicalCells?: MappingFixturePhysicalCell2d[];
  inGroupFilter: boolean;
  highlighted: boolean;
  soloed: boolean;
  parked: boolean;
}

export type MappingPlacePreview2D = Pick<
  MappingFixture2D,
  "label" | "dmxLabel" | "groupLabel" | "visualKind" | "width" | "height" | "yaw" | "facesBeam" | "singleCell" | "color"
> & { x: number; z: number };

type MappingFixturesLayerProps = {
  readOnly?: boolean;
  fixtureTransformsEditable?: boolean;
  stageTool: MappingStageTool;
  fixtures: MappingFixture2D[];
  labelFixtures?: MappingFixture2D[];
  selectedFixtureIds: Set<number>;
  pickedCellsFor?: (fixtureId: number) => readonly number[] | null;
  selectedFixtureId: number | null;
  selectedGroupId: string | null;
  selectedTypeKey: string | null;
  showLabels: boolean;
  labelViewport: StageLabelViewport;
  worldPerCssPixel: number;
  showLevels: boolean;
  placePreview: MappingPlacePreview2D | null;
  isDragging: (fixtureId: number) => boolean;
  isYawDragging: (fixtureId: number) => boolean;
  onFixturePointerDown: (event: PointerEvent, fixtureId: number) => void;
  onBeginYawDrag: (event: PointerEvent, fixtureId: number) => void;
};

export function MappingFixturesLayer(props: MappingFixturesLayerProps) {
  // The hit target guarantees a clickable floor on screen, so it is sized in
  // CSS pixels: a stage-unit size grows with zoom and a later fixture's
  // invisible target would cover a neighbour's drawn body.
  const screenUnits = (px: number, stageCap: number) => {
    const perPixel = props.worldPerCssPixel;
    return Number.isFinite(perPixel) && perPixel > 0 ? Math.min(stageCap, px * perPixel) : stageCap;
  };
  const fixtureHitTargetRadius = () => screenUnits(12, 6);
  const fixtureHitTargetPadding = () => screenUnits(4, 1.5);
  // A drawn body always wins over a neighbour's invisible hit margin: when
  // the press lands on a margin, take the topmost fixture whose drawn shape
  // contains the point. Shapes do not take pointer events themselves, so this
  // tests their geometry in each shape's own (rotated) space.
  const drawnFixtureIdAt = (event: PointerEvent, fallbackId: number) => {
    const target = event.target;
    if (!(target instanceof SVGElement) || !target.classList.contains("stageFixtureHitTarget")) return fallbackId;
    const svg = target.ownerSVGElement;
    if (!svg) return fallbackId;
    const shapes = [...svg.querySelectorAll<SVGGeometryElement>(
      "[data-stage-fixture-id] [data-stage-fixture-shape], [data-stage-fixture-id] [data-stage-fixture-cell]",
    )];
    for (let index = shapes.length - 1; index >= 0; index -= 1) {
      const shape = shapes[index];
      const matrix = shape.getScreenCTM?.();
      if (!matrix || typeof shape.isPointInFill !== "function") continue;
      const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
      if (!shape.isPointInFill(point)) continue;
      const drawnId = Number(shape.closest("[data-stage-fixture-id]")?.getAttribute("data-stage-fixture-id"));
      if (Number.isInteger(drawnId) && drawnId > 0) return drawnId;
    }
    return fallbackId;
  };
  let stageMarker: SVGGElement | undefined;
  const [hoveredFixtureId, setHoveredFixtureId] = createSignal<number | null>(null);
  onMount(() => {
    const stage = stageMarker?.ownerSVGElement;
    if (!stage) return;
    const clearHoverOutsideFixture = (event: PointerEvent) => {
      const target = event.target;
      const fixture = target instanceof Element
        ? target.closest("[data-stage-fixture-id]")
        : null;
      if (!fixture || !stage.contains(fixture)) {
        setHoveredFixtureId(null);
      }
    };
    stage.addEventListener("pointermove", clearHoverOutsideFixture, true);
    stage.addEventListener("pointerdown", clearHoverOutsideFixture, true);
    onCleanup(() => {
      stage.removeEventListener("pointermove", clearHoverOutsideFixture, true);
      stage.removeEventListener("pointerdown", clearHoverOutsideFixture, true);
    });
  });
  const labelLayout = createMemo(() =>
    planStageFixtureLabels({
      fixtures: props.labelFixtures ?? props.fixtures,
      viewport: props.labelViewport,
      showLabels: props.showLabels,
      pickedFixtureIds: props.selectedFixtureIds,
      hoveredFixtureId: hoveredFixtureId(),
    }),
  );
  return (
    <>
      <g ref={stageMarker} data-mapping-fixtures-layer-marker="true" pointer-events="none" />
      <Index each={props.fixtures}>
        {(fixture) => {
          const selected = () => props.selectedFixtureIds.has(fixture().id);
          const pickedCells = () => (selected() ? props.pickedCellsFor?.(fixture().id) ?? null : null);
          const className = () => [
            "stageFixture",
            "stageFixtureBlock",
            `kind-${fixture().visualKind}`,
            selected() ? "selected picked" : "",
            pickedCells() ? "cellPicked" : "",
            props.isDragging(fixture().id) ? "dragging" : "",
            props.selectedGroupId && fixture().inGroupFilter ? "groupMatch" : "",
            props.selectedTypeKey && fixture().typeKey === props.selectedTypeKey ? "typeMatch" : "",
            fixture().highlighted ? "highlighted" : "",
            fixture().soloed ? "soloed" : "",
            fixture().parked ? "parked" : "",
          ].filter(Boolean).join(" ");
          return (
            <>
              <g
                class={className()}
                data-stage-fixture-id={fixture().id}
                data-stage-fixture-hovered={hoveredFixtureId() === fixture().id ? "true" : "false"}
                data-live-color-applied={fixture().liveColorApplied ? "true" : "false"}
                data-live-color-source={fixture().liveColorValueSource ?? "none"}
                data-live-segment-count={fixture().liveSegments?.length ?? 1}
                data-live-segment-columns={fixture().segmentColumns}
                data-live-segment-rows={fixture().segmentRows}
                data-live-segment-order={fixture().segmentOrder}
                data-stage-fixture-drag-threshold={MAPPING_FIXTURE_DRAG_THRESHOLD_PX}
                transform={`translate(${fixture().x} ${fixture().z}) rotate(${stageFixtureBodyDegrees(fixture())})`}
                onPointerDown={(event) => props.onFixturePointerDown(event, drawnFixtureIdAt(event, fixture().id))}
                onPointerEnter={() => setHoveredFixtureId(fixture().id)}
                onPointerLeave={() =>
                  setHoveredFixtureId((current) => current === fixture().id ? null : current)
                }
                onMouseOver={() => setHoveredFixtureId(fixture().id)}
                onMouseOut={(event) => {
                  const nextTarget = event.relatedTarget;
                  if (nextTarget instanceof Node && event.currentTarget.contains(nextTarget)) {
                    return;
                  }
                  setHoveredFixtureId((current) => current === fixture().id ? null : current);
                }}
              >
                <StageFixtureGlyph
                  facingRotation={stageFixtureFacingDegrees(fixture()) - stageFixtureBodyDegrees(fixture())}
                  visualKind={fixture().visualKind}
                  width={fixture().width}
                  height={fixture().height}
                  color={fixture().color}
                  segments={fixture().liveSegments}
                  physicalCells={fixture().physicalCells}
                  pickedCells={pickedCells()}
                  segmentColumns={fixture().segmentColumns}
                  segmentRows={fixture().segmentRows}
                  segmentOrder={fixture().segmentOrder}
                  hitTargetRadius={fixtureHitTargetRadius()}
                  hitTargetPadding={fixtureHitTargetPadding()}
                  worldPerCssPixel={props.worldPerCssPixel}
                  title={`${fixture().label} / ${fixture().dmxLabel} / ${fixture().groupLabel}`}
                />
              </g>
              <Show when={props.showLevels}>
                <text class={fixture().inGroupFilter ? "stageLevelLabel" : "stageLevelLabel muted"} x={fixture().x + 3.5} y={fixture().z + 5}>
                  {Math.round(fixture().intensity * 100)}%
                </text>
              </Show>
            </>
          );
        }}
      </Index>
      <Index each={props.fixtures}>
        {(fixture) => {
          const yawDragging = () => props.isYawDragging(fixture().id);
          const controlSelectCanRotate = () =>
            props.fixtureTransformsEditable === true && props.stageTool === "select";
          const showYawHandle = () =>
            (props.fixtureTransformsEditable ?? !props.readOnly) &&
            (yawDragging() || (
              props.selectedFixtureId === fixture().id &&
              (props.stageTool === "rotate" || controlSelectCanRotate())
            ));
          const yawHandlePoint = () => stageFixtureYawHandlePoint(fixture(), props.worldPerCssPixel);
          const yawHandleRadius = () => stageFixtureYawHandleWorldRadius(props.worldPerCssPixel);
          return (
            <Show when={showYawHandle()}>
              <line
                class={yawDragging() ? "stageYawLine dragging" : "stageYawLine"}
                x1={fixture().x}
                y1={fixture().z}
                x2={yawHandlePoint().x}
                y2={yawHandlePoint().z}
              />
              <circle
                data-stage-overlay-handle="fixture-yaw"
                data-stage-overlay-handle-screen-size={stageFixtureYawHandleScreenSizePx}
                data-stage-overlay-handle-min-hit-size={stageOverlayHandleMinimumHitSizePx}
                class={yawDragging() ? "stageYawHandle dragging" : "stageYawHandle"}
                cx={yawHandlePoint().x}
                cy={yawHandlePoint().z}
                r={yawHandleRadius()}
                onPointerDown={(event) => props.onBeginYawDrag(event, fixture().id)}
              >
                <title data-no-localize>{fixture().label} yaw {fixture().yaw} deg</title>
              </circle>
            </Show>
          );
        }}
      </Index>
      <Index each={labelLayout().labels}>
        {(layout) => (
          <StageFixtureLabel
            layout={layout()}
            worldPerCssPixel={props.worldPerCssPixel}
          />
        )}
      </Index>
      <Show when={!props.readOnly && props.placePreview}>
        {(preview) => (
          <g
            class={`stagePlacePreview kind-${preview().visualKind}`}
            transform={`translate(${preview().x} ${preview().z}) rotate(${stageFixtureBodyDegrees(preview())})`}
          >
            <StageFixtureGlyph
              facingRotation={stageFixtureFacingDegrees(preview()) - stageFixtureBodyDegrees(preview())}
              visualKind={preview().visualKind}
              width={preview().width}
              height={preview().height}
              color={preview().color}
              shapeClass="stagePlacePreviewShape"
              facingLineClass="stagePlacePreviewCenterLine"
              showFacingMark={false}
              title={`Place ${preview().label} / ${preview().dmxLabel} / ${preview().groupLabel}`}
            />
            <text x={preview().width / 2 + 1.6} y={-preview().height / 2 - 1}>
              Place {preview().label}
            </text>
          </g>
        )}
      </Show>
    </>
  );
}
