import { Index, Show } from "solid-js";
import type { FixtureLiveColorSegment } from "../fixtureLiveColor";
import type { MappingFixturePhysicalCell2d } from "../mappingRuntime";
import {
  mappingFixtureGridUnit,
  mappingFixtureSegmentCell,
  type MappingFixtureSegmentOrder,
  type MappingFixtureVisualKind,
} from "../fixtureVisuals";
import type { StageFixtureLabelLayout } from "../stageLabelLayout";
import { stageWorldPerCssPixel } from "../stageOverlayLayout";
import type { StageObjectKind } from "../types";

type StageFixtureGlyphProps = {
  visualKind: MappingFixtureVisualKind;
  width: number;
  height: number;
  color: string;
  shapeClass?: string;
  facingLineClass?: string;
  facingMarkClass?: string;
  hitTargetClass?: string;
  hitTargetRadius?: number;
  /** Margin the hit target adds around the drawn body (stage units). */
  hitTargetPadding?: number;
  /** Stage units per CSS pixel; keeps the facing tick screen sized when set. */
  worldPerCssPixel?: number;
  showFacingMark?: boolean;
  /** Turn of the facing mark inside the already rotated body (degrees). */
  facingRotation?: number;
  segments?: FixtureLiveColorSegment[];
  physicalCells?: MappingFixturePhysicalCell2d[];
  /** Picked cells (1-based); null or absent when the fixture is picked whole. */
  pickedCells?: readonly number[] | null;
  segmentColumns?: number;
  segmentRows?: number;
  segmentOrder?: MappingFixtureSegmentOrder;
  title?: string;
};

export const stageFixtureHasFacingTick = (visualKind: MappingFixtureVisualKind) =>
  visualKind === "moving" || visualKind === "laser";

export const stageFixtureFacingTickLength = (width: number, height: number, extension = 1.3) =>
  Math.max(width, height) / 2 + extension;

/** Stage-unit size for a screen-pixel size, never above the stage-unit cap. */
const screenSizedStageUnits = (px: number, stageCap: number, worldPerCssPixel?: number) =>
  worldPerCssPixel !== undefined && Number.isFinite(worldPerCssPixel) && worldPerCssPixel > 0
    ? Math.min(stageCap, px * worldPerCssPixel)
    : stageCap;

export function StageFixtureGlyph(props: StageFixtureGlyphProps) {
  const shapeClass = () => props.shapeClass ?? "stageFixtureShape";
  // The facing tick is a marker, not geometry: past a few pixels it hides
  // the plan, so its overhang and dot stop growing when zoomed in.
  const tickLength = () => stageFixtureFacingTickLength(
    props.width,
    props.height,
    screenSizedStageUnits(7, 1.3, props.worldPerCssPixel),
  );
  const facingMarkRadius = () => screenSizedStageUnits(3, 0.6, props.worldPerCssPixel);
  const segments = () => props.segments?.length && props.segments.length > 1 ? props.segments : null;
  const segmentColumns = () => {
    const count = segments()?.length ?? 1;
    return Math.max(1, Math.min(count, Math.floor(props.segmentColumns ?? count)));
  };
  const segmentRows = () => {
    const count = segments()?.length ?? 1;
    return Math.max(Math.ceil(count / segmentColumns()), Math.floor(props.segmentRows ?? 1));
  };
  const segmentPitchX = () => props.width / segmentColumns();
  const segmentPitchY = () => props.height / segmentRows();
  const segmentCell = (index: number) => mappingFixtureSegmentCell(
    { columns: segmentColumns(), rows: segmentRows() },
    index,
    props.segmentOrder,
  );
  const segmentX = (index: number) => {
    const cell = segmentCell(index);
    return -props.width / 2 + cell.column * segmentPitchX();
  };
  const segmentY = (index: number) => {
    const cell = segmentCell(index);
    return -props.height / 2 + cell.row * segmentPitchY();
  };
  // Cells fill their whole grid unit and sit edge to edge, like Daslight's
  // patch cells; the cell outline separates neighbours instead of a gap.
  const segmentWidth = () => segmentPitchX();
  const segmentHeight = () => segmentPitchY();
  const fixtureCornerRadius = () => Math.min(0.8, props.height * 0.2);
  const physicalCells = () => props.physicalCells?.length ? props.physicalCells : null;
  const physicalBounds = () => {
    const cells = physicalCells();
    if (!cells) {
      return {
        minX: -props.width / 2,
        maxX: props.width / 2,
        minZ: -props.height / 2,
        maxZ: props.height / 2,
      };
    }
    return cells.reduce(
      (bounds, cell) => ({
        minX: Math.min(bounds.minX, cell.x - cell.width / 2),
        maxX: Math.max(bounds.maxX, cell.x + cell.width / 2),
        minZ: Math.min(bounds.minZ, cell.z - cell.height / 2),
        maxZ: Math.max(bounds.maxZ, cell.z + cell.height / 2),
      }),
      { minX: Infinity, maxX: -Infinity, minZ: Infinity, maxZ: -Infinity },
    );
  };
  const hitTargetPadding = () => props.hitTargetPadding ?? 1.5;
  const cellIsPicked = (cell: number | null) =>
    cell !== null && (props.pickedCells?.includes(cell) ?? false);
  const cellNumber = (cell: MappingFixturePhysicalCell2d) =>
    cell.logicalSegmentIndex === null ? null : cell.logicalSegmentIndex + 1;
  const physicalCellColor = (cell: MappingFixturePhysicalCell2d) => {
    if (cell.logicalSegmentIndex === null) return props.color;
    return props.segments?.[cell.logicalSegmentIndex]?.color ?? props.color;
  };

  return (
    <>
      <Show when={props.hitTargetRadius}>
        {(radius) => (
          <rect
            class={props.hitTargetClass ?? "stageFixtureHitTarget"}
            x={Math.min(-radius(), physicalBounds().minX - hitTargetPadding())}
            y={Math.min(-radius(), physicalBounds().minZ - hitTargetPadding())}
            width={Math.max(radius(), physicalBounds().maxX + hitTargetPadding())
              - Math.min(-radius(), physicalBounds().minX - hitTargetPadding())}
            height={Math.max(radius(), physicalBounds().maxZ + hitTargetPadding())
              - Math.min(-radius(), physicalBounds().minZ - hitTargetPadding())}
            rx="1"
            ry="1"
          />
        )}
      </Show>
      <Show
        when={physicalCells()}
        fallback={
          <Show
            when={segments()}
            fallback={
              <rect
                data-stage-fixture-shape
                data-stage-fixture-grid-world-size={mappingFixtureGridUnit}
                class={shapeClass()}
                x={-props.width / 2}
                y={-props.height / 2}
                width={props.width}
                height={props.height}
                rx={fixtureCornerRadius()}
                ry={fixtureCornerRadius()}
                fill={props.color}
              />
            }
          >
            {(liveSegments) => (
              <g data-stage-live-segment-space="stage">
                <rect
                  data-stage-fixture-shape
                  data-stage-fixture-outline
                  data-stage-fixture-grid-world-size={mappingFixtureGridUnit}
                  class={`${shapeClass()} stageFixtureSegmentOutline`}
                  x={-props.width / 2}
                  y={-props.height / 2}
                  width={props.width}
                  height={props.height}
                  rx={fixtureCornerRadius()}
                  ry={fixtureCornerRadius()}
                  fill="none"
                />
                {/* Index keeps the cells in place: live colours arrive many times a second. */}
                <Index each={liveSegments()}>{(segment, index) => (
                  <rect
                    data-stage-fixture-segment={index + 1}
                    data-stage-fixture-cell={index + 1}
                    data-stage-fixture-cell-picked={cellIsPicked(index + 1) ? "true" : undefined}
                    data-stage-fixture-segment-column={segmentCell(index).column + 1}
                    data-stage-fixture-segment-row={segmentCell(index).row + 1}
                    class={cellIsPicked(index + 1) ? "stageFixtureSegment cellPick" : "stageFixtureSegment"}
                    x={segmentX(index)}
                    y={segmentY(index)}
                    width={segmentWidth()}
                    height={segmentHeight()}
                    fill={segment().color}
                  />
                )}</Index>
              </g>
            )}
          </Show>
        }
      >
        {(cells) => (
          <g data-stage-physical-cell-space="fixture-local">
            <Index each={cells()}>{(cell) => (
              <rect
                data-stage-fixture-shape
                data-stage-physical-beam-index={cell().beamIndex}
                data-stage-logical-segment-index={cell().logicalSegmentIndex ?? "none"}
                data-stage-fixture-cell={
                  cells().length > 1 ? cellNumber(cell()) ?? undefined : undefined
                }
                data-stage-fixture-cell-picked={cellIsPicked(cellNumber(cell())) ? "true" : undefined}
                class={`${shapeClass()} stageFixturePhysicalCell${
                  cellIsPicked(cellNumber(cell())) ? " cellPick" : ""
                }`}
                x={cell().x - cell().width / 2}
                y={cell().z - cell().height / 2}
                width={cell().width}
                height={cell().height}
                rx={cells().length > 1 ? 0 : Math.min(0.8, cell().height * 0.2)}
                ry={cells().length > 1 ? 0 : Math.min(0.8, cell().height * 0.2)}
                fill={physicalCellColor(cell())}
              />
            )}</Index>
          </g>
        )}
      </Show>
      <Show when={stageFixtureHasFacingTick(props.visualKind)}>
        <g data-stage-fixture-facing transform={`rotate(${props.facingRotation ?? 0})`}>
          <line
            class={props.facingLineClass ?? "stageFixtureCenterLine"}
            x1="0"
            y1="0"
            x2="0"
            y2={-tickLength()}
          />
          <Show when={props.showFacingMark !== false}>
            <circle
              class={props.facingMarkClass ?? "stageFixtureLaserMark"}
              cx="0"
              cy={-tickLength()}
              r={facingMarkRadius()}
            />
          </Show>
        </g>
      </Show>
      <Show when={props.title}>
        {(title) => <title>{title()}</title>}
      </Show>
    </>
  );
}

type StageFixtureLabelProps = {
  layout: StageFixtureLabelLayout;
  worldPerCssPixel: number;
  class?: string;
};

export const stageFixtureLabelScreenFontSizePx = 13;

export const stageFixtureLabelWorldPerCssPixel = stageWorldPerCssPixel;

type StageScreenFixedLabelProps = {
  x: number;
  y: number;
  label: string;
  fullLabel?: string;
  worldPerCssPixel?: number;
  kind: "fixture" | "projection-surface" | "stage-object";
  fixtureId?: number;
  class?: string;
};

function StageScreenFixedLabel(props: StageScreenFixedLabelProps) {
  const screenFixed = () => props.worldPerCssPixel !== undefined;
  const className = () => [
    props.class,
    screenFixed() ? "stageScreenFixedLabel" : "",
  ].filter(Boolean).join(" ");
  return (
    <text
      data-no-localize
      data-stage-screen-fixed-label={screenFixed() ? props.kind : undefined}
      data-stage-fixture-label-id={props.fixtureId}
      data-stage-label-screen-font-size={screenFixed() ? stageFixtureLabelScreenFontSizePx : undefined}
      class={className() || undefined}
      x={props.x}
      y={props.y}
      style={screenFixed()
        ? { "font-size": `${stageFixtureLabelScreenFontSizePx * props.worldPerCssPixel!}px` }
        : undefined}
      ref={(element) => element.setAttribute("title", props.fullLabel ?? props.label)}
    >
      {props.label}
    </text>
  );
}

export function StageFixtureLabel(props: StageFixtureLabelProps) {
  return (
    <StageScreenFixedLabel
      x={props.layout.x}
      y={props.layout.z}
      label={props.layout.displayLabel}
      fullLabel={props.layout.fullLabel}
      worldPerCssPixel={props.worldPerCssPixel}
      kind="fixture"
      fixtureId={props.layout.fixtureId}
      class={props.class ?? "stageLabel"}
    />
  );
}

type StageProjectionSurfaceGlyphProps = {
  width: number;
  label: string;
  showLabel?: boolean;
  worldPerCssPixel?: number;
};

export const stageProjectionSurfaceHalfWidth = (width: number) => Math.max(1.2, width / 2);

export const stageProjectionSurfaceFacingLength = (width: number) =>
  Math.max(2, Math.min(3.2, width / 3));

export function StageProjectionSurfaceGlyph(props: StageProjectionSurfaceGlyphProps) {
  const halfWidth = () => stageProjectionSurfaceHalfWidth(props.width);
  const facingLength = () => stageProjectionSurfaceFacingLength(props.width);

  return (
    <>
      <line class="stageVideoSurfaceHit" x1={-halfWidth()} y1="0" x2={halfWidth()} y2="0" />
      <line class="stageVideoSurfaceLine" x1={-halfWidth()} y1="0" x2={halfWidth()} y2="0" />
      <line class="stageVideoSurfaceEndCap" x1={-halfWidth()} y1={-0.9} x2={-halfWidth()} y2={0.9} />
      <line class="stageVideoSurfaceEndCap" x1={halfWidth()} y1={-0.9} x2={halfWidth()} y2={0.9} />
      <line class="stageVideoSurfaceFacing" x1="0" y1="0" x2="0" y2={-facingLength()} />
      <circle class="stageVideoSurfaceFacingMark" cx="0" cy={-facingLength()} r="0.6" />
      <Show when={props.showLabel !== false}>
        <StageScreenFixedLabel
          x={-halfWidth() + 0.6}
          y={2.6}
          label={props.label}
          worldPerCssPixel={props.worldPerCssPixel}
          kind="projection-surface"
        />
      </Show>
      <title data-no-localize>{props.label}</title>
    </>
  );
}

type StageObjectGlyphProps = {
  kind: StageObjectKind;
  width: number;
  depth: number;
  color: string;
  label: string;
  showLabel?: boolean;
  worldPerCssPixel?: number;
};

export const stageObjectRenderDepth = (kind: StageObjectKind, depth: number) =>
  kind === "Screen" ? Math.min(depth, 1) : depth;

export function StageObjectGlyph(props: StageObjectGlyphProps) {
  const renderDepth = () => stageObjectRenderDepth(props.kind, props.depth);

  return (
    <>
      <rect
        x={-props.width / 2}
        y={-renderDepth() / 2}
        width={props.width}
        height={renderDepth()}
        fill={props.color}
      >
        <title data-no-localize>{props.label} / {props.kind}</title>
      </rect>
      <line x1={-props.width / 2} y1="0" x2={props.width / 2} y2="0" />
      <Show when={props.kind !== "Screen"}>
        <line x1="0" y1={-renderDepth() / 2} x2="0" y2={renderDepth() / 2} />
      </Show>
      <Show when={props.showLabel !== false}>
        <StageScreenFixedLabel
          x={-props.width / 2 + 1}
          y={-renderDepth() / 2 - 1}
          label={props.label}
          worldPerCssPixel={props.worldPerCssPixel}
          kind="stage-object"
        />
      </Show>
    </>
  );
}
