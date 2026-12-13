import { createEffect, createMemo, createSignal, For, Index, onCleanup, onMount, Show, type JSX } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { groupIdentityCss, groupIdentityHue } from "../identityColor";
import { handleHorizontalWheel } from "../horizontalWheel";
import { displayNumber } from "../numberDisplay";
import { sceneCueKind } from "../sceneCueKind";
import {
  computeScenePlaybackIndicator,
  formatScenePlaybackTime,
  sceneHasDynamicPlayback,
} from "../scenePlaybackProgress";
import type {
  ActiveFadeSummary,
  CueLiveDirection,
  CueLiveModifierState,
  CueListSummary,
  CueSummary,
  DirectChildTimelineTransportSummary,
  EffectSummary,
  TimelineTrackKind,
} from "../types";
import type { TimelineCueDragPoint } from "../timelineCueDrag";
import { authoredCueLiveModifier } from "../cueLiveModifier";
import { createHeldFlashScenes } from "../heldFlashScenes";
import { CueLiveModifierStrip } from "./CueLiveModifierStrip";
import { controlMappingTargetData } from "../controlMappingLearn";
import { bankAuthorityIssueMessage, type FullBankAuthoritySnapshot } from "../bankAuthority";

interface SceneMatrixPanelProps {
  toolbar?: JSX.Element;
  bankAuthority: FullBankAuthoritySnapshot;
  /** Authoritative backend rejection text for a failed Bank create/rename. */
  bankMutationFailureMessage?: string;
  projectEpoch?: number;
  selectedCueListId: number | null;
  onSelectCueList: (cueListId: number) => void;
  onCueListLabel: (label: string) => void;
  onCreateCueList: () => void | boolean | Promise<void | boolean>;
  onRenameCueList: () => void | boolean | Promise<void | boolean>;
  onRemoveCueList?: (cueListId?: number, confirmed?: boolean) => void | boolean | Promise<void | boolean>;
  onReorderCueLists?: (orderedCueListIds: number[]) => void | boolean | Promise<void | boolean>;
  onCreateSceneForCueList?: (cueListId: number) => void | boolean | Promise<void | boolean>;
  onRenameCue?: (cueId: number, label: string) => boolean | Promise<boolean>;
  onDuplicateCue?: (cue: CueSummary) => void | Promise<void>;
  onRemoveCue?: (cueId: number, confirmed?: boolean) => void | boolean | Promise<void | boolean>;
  cueRemovalImpact?: (cueId: number) => {
    linkedPlacements: number;
    incomingJumps: number;
  };
  groupColors?: Record<string, string>;
  onSetGroupColor?: (groupId: string, color: string | null) => void | Promise<void>;
  groupIds: string[];
  activeCueId: number | null | undefined;
  activeGroupCueIds: Record<string, number>;
  selectedCueId?: number | null;
  activeFade?: ActiveFadeSummary | null;
  bpm?: number;
  effects?: readonly EffectSummary[];
  directChildTransports?: readonly DirectChildTimelineTransportSummary[];
  cueLiveModifiers?: CueLiveModifierState[];
  onSetCueLiveModifier?: (
    cueId: number,
    speed: number,
    size: number,
    phase: number,
    direction: CueLiveDirection,
    segment: number,
  ) => void | Promise<void>;
  onClearCueLiveModifier?: (cueId: number) => void | Promise<void>;
  onReleaseCue: (cueId: number) => void | Promise<void>;
  /** Steps a bank to its previous/next scene (Daslight bank header transport). */
  onTriggerCueList?: (cueListId: number, direction: "next" | "previous") => void | Promise<void>;
  onTriggerCue: (cueId: number) => void | Promise<void>;
  onSelectCue: (cueId: number) => void;
  onOpenSuperScene: (cueId: number) => void | Promise<void>;
  onOpenCueEditor: () => void;
  onBeginTimelineCueDrag: (
    cue: CueSummary,
    point: TimelineCueDragPoint,
    sourceSurface?: "scene-matrix",
  ) => void;
  onMoveTimelineCueDrag: (point: TimelineCueDragPoint) => void;
  onEndTimelineCueDrag: (point: TimelineCueDragPoint, moved: boolean, canceled: boolean) => void;
  timelineTrack: TimelineTrackKind;
}

interface SceneMatrixColumn {
  id: string;
  cueListId: number;
  label: string;
  cues: CueSummary[];
}

const SCENE_MATRIX_STRIP_DRAG_THRESHOLD_PX = 4;

export function SceneMatrixPanel(props: SceneMatrixPanelProps) {
  const [dragCueId, setDragCueId] = createSignal<number | null>(null);
  const [activeBankId, setActiveBankId] = createSignal("Show");
  const [bankEditorMode, setBankEditorMode] = createSignal<"create" | "rename" | null>(null);
  const [bankDraft, setBankDraft] = createSignal("");
  const [bankEditorError, setBankEditorError] = createSignal<string | null>(null);
  const [bankEditorSubmitting, setBankEditorSubmitting] = createSignal(false);
  const [bankContextMenu, setBankContextMenu] = createSignal<{
    cueListId: number;
    left: number;
    top: number;
  } | null>(null);
  const [sceneContextMenu, setSceneContextMenu] = createSignal<{
    cueId: number;
    left: number;
    top: number;
  } | null>(null);
  const [bankDragId, setBankDragId] = createSignal<number | null>(null);
  const [bankDropTargetId, setBankDropTargetId] = createSignal<number | null>(null);
  const [dropTargetColumnId, setDropTargetColumnId] = createSignal<string | null>(null);
  const [dropIndicator, setDropIndicator] = createSignal<{
    cueId: number;
    position: "before" | "after";
  } | null>(null);
  let scrollerElement: HTMLDivElement | undefined;
  let bankInputElement: HTMLInputElement | undefined;
  let bankContextMenuElement: HTMLDivElement | undefined;
  let bankContextMenuInvoker: HTMLElement | null = null;
  let sceneContextMenuElement: HTMLDivElement | undefined;
  let sceneContextMenuInvoker: HTMLElement | null = null;
  let preferredBankId: string | null = null;
  let dragPointer: {
    pointerId: number;
    startClientX: number;
    startClientY: number;
    moved: boolean;
    cue: CueSummary;
  } | null = null;
  let suppressClickCueId: number | null = null;
  let sceneMatrixMounted = true;
  onCleanup(() => {
    sceneMatrixMounted = false;
  });

  const heldFlash = createHeldFlashScenes({
    available: () => props.bankAuthority.issue === null,
    onTrigger: (cueId) => props.onTriggerCue(cueId),
    onRelease: (cueId) => props.onReleaseCue(cueId),
  });

  // Engine snapshots deserialize every Cue into a fresh object. Keep the
  // rendered Cue objects keyed by id so a polling-only snapshot cannot remount
  // an active card and dismiss its native select/input interaction.
  const [stableCues, setStableCues] = createStore<CueSummary[]>(
    props.bankAuthority.issue === null ? [...props.bankAuthority.cues] : [],
  );
  createEffect(() => {
    setStableCues(reconcile(
      props.bankAuthority.issue === null ? [...props.bankAuthority.cues] : [],
      { key: "id" },
    ));
  });

  const [sceneRename, setSceneRename] = createSignal<{ cueId: number; projectEpoch: number | undefined; label: string; originalLabel: string; error: string | null; saving: boolean } | null>(null);
  const beginSceneRename = (cue: CueSummary) => {
    if (!props.onRenameCue || props.bankAuthority.issue || sceneRename()?.saving) return;
    props.onSelectCue(cue.id);
    setSceneRename({ cueId: cue.id, projectEpoch: props.projectEpoch, label: cue.label, originalLabel: cue.label, error: null, saving: false });
    queueMicrotask(() => {
      const input = scrollerElement?.querySelector<HTMLInputElement>('[data-scene-matrix-rename-input]');
      input?.focus(); input?.select();
    });
  };
  const saveSceneRename = async () => {
    const edit = sceneRename();
    if (!edit || edit.saving || !props.onRenameCue) return;
    const label = edit.label.trim();
    if (!label) { setSceneRename({ ...edit, error: 'Enter a scene name.' }); return; }
    if (label === edit.originalLabel) { setSceneRename(null); return; }
    const submission = { ...edit, saving: true, error: null };
    setSceneRename(submission);
    try {
      const saved = await props.onRenameCue(edit.cueId, label);
      if (!sceneMatrixMounted || sceneRename() !== submission) return;
      if (saved) setSceneRename(null);
      else setSceneRename({ ...edit, saving: false, error: 'Could not save the scene name. Try again.' });
    } catch (error) {
      if (sceneMatrixMounted && sceneRename() === submission) setSceneRename({ ...edit, saving: false, error: String(error) });
    }
  };
  createEffect(() => {
    const edit = sceneRename();
    if (edit && (edit.projectEpoch !== props.projectEpoch
      || (!props.bankAuthority.issue && !stableCues.some(cue => cue.id === edit.cueId)))) setSceneRename(null);
  });

  // Persisted Bank labels are the display authority. Never rewrite an authored
  // `Main` label to `Bank 1` in only one surface.
  const cueLists = createMemo<readonly CueListSummary[]>(() => props.bankAuthority.issue
    ? []
    : props.bankAuthority.cueLists);
  const selectedCueList = createMemo<CueListSummary | null>(() =>
    cueLists().find((cueList) => cueList.id === props.selectedCueListId)
      ?? null,
  );
  createEffect(() => {
    if (!props.bankAuthority.issue) return;
    // Keep an already-open create/rename form visible. Its authoritative
    // callback can reject for this operator-lock transition, and closing it
    // would discard both the draft and the actionable inline failure.
    setBankContextMenu(null);
    setSceneContextMenu(null);
    setBankDragId(null);
    setBankDropTargetId(null);
    setDropTargetColumnId(null);
    setDropIndicator(null);
  });
  const cancelBankEditor = () => {
    if (bankEditorSubmitting()) {
      if (sceneMatrixMounted) bankInputElement?.focus();
      return;
    }
    const selected = selectedCueList();
    if (bankEditorMode() === "rename" && selected) props.onCueListLabel(selected.label);
    setBankEditorMode(null);
    setBankDraft("");
    setBankEditorError(null);
  };
  const selectCueList = (cueListId: number) => {
    if (bankEditorMode()) cancelBankEditor();
    props.onSelectCueList(cueListId);
    preferredBankId = null;
    setActiveBankId(String(cueListId));
  };
  const nextAutomaticBankLabel = () => {
    const labels = new Set(cueLists().map((cueList) => cueList.label.trim().toLowerCase()));
    let index = 1;
    while (labels.has(`bank ${index}`)) index += 1;
    return `Bank ${index}`;
  };
  const beginCreateBank = () => {
    if (props.bankAuthority.issue) return;
    setBankEditorMode("create");
    setBankDraft(nextAutomaticBankLabel());
    setBankEditorError(null);
    setBankContextMenu(null);
  };
  const beginRenameBank = () => {
    const selected = selectedCueList();
    if (!selected) return;
    setBankEditorMode("rename");
    setBankDraft(selected.label);
    setBankEditorError(null);
    setBankContextMenu(null);
  };
  const requestContextMenu = (event: MouseEvent | KeyboardEvent, cueListId: number) => {
    event.preventDefault();
    const bank = cueLists().find((cueList) => cueList.id === cueListId);
    if (!bank) return;
    const anchor = event.currentTarget instanceof HTMLElement
      ? event.currentTarget.getBoundingClientRect()
      : null;
    const pointerX = event instanceof MouseEvent
      ? event.clientX
      : anchor?.left ?? 0;
    const pointerY = event instanceof MouseEvent
      ? event.clientY
      : anchor?.bottom ?? 0;
    selectCueList(cueListId);
    bankContextMenuInvoker = event.currentTarget instanceof HTMLElement
      ? event.currentTarget
      : null;
    closeSceneContextMenu(false);
    setBankContextMenu({
      cueListId,
      left: Math.max(8, Math.min(pointerX, window.innerWidth - 188)),
      top: Math.max(8, Math.min(pointerY, window.innerHeight - 164)),
    });
    queueMicrotask(() => {
      const menu = bankContextMenuElement;
      const target = bankContextMenu();
      if (menu && target) {
        const rect = menu.getBoundingClientRect();
        setBankContextMenu({
          ...target,
          left: Math.max(8, Math.min(target.left, window.innerWidth - rect.width - 8)),
          top: Math.max(8, Math.min(target.top, window.innerHeight - rect.height - 8)),
        });
      }
      menu?.querySelector<HTMLButtonElement>("[role=menuitem]:not(:disabled)")?.focus();
    });
  };
  const closeContextMenu = (restoreFocus = true) => {
    const invoker = bankContextMenuInvoker;
    bankContextMenuInvoker = null;
    setBankContextMenu(null);
    if (restoreFocus) queueMicrotask(() => invoker?.focus());
  };
  const beginContextRename = () => {
    const target = bankContextMenu();
    if (!target) return;
    selectCueList(target.cueListId);
    closeContextMenu(false);
    beginRenameBank();
  };
  const createContextScene = () => {
    const target = bankContextMenu();
    if (!target) return;
    closeContextMenu(false);
    createScene(target.cueListId);
  };
  const requestContextDelete = () => {
    const target = bankContextMenu();
    if (!target) return;
    const bank = cueLists().find((cueList) => cueList.id === target.cueListId);
    closeContextMenu();
    if (!bank || cueLists().length <= 1 || !props.onRemoveCueList) return;
    selectCueList(bank.id);
    void props.onRemoveCueList(bank.id, true);
  };
  const requestSceneContextMenu = (event: MouseEvent | KeyboardEvent, cue: CueSummary) => {
    event.preventDefault();
    const anchor = event.currentTarget instanceof HTMLElement
      ? event.currentTarget.getBoundingClientRect()
      : null;
    const pointerX = event instanceof MouseEvent ? event.clientX : anchor?.left ?? 0;
    const pointerY = event instanceof MouseEvent ? event.clientY : anchor?.bottom ?? 0;
    closeContextMenu(false);
    props.onSelectCue(cue.id);
    sceneContextMenuInvoker = event.currentTarget instanceof HTMLElement
      ? event.currentTarget
      : null;
    setSceneContextMenu({
      cueId: cue.id,
      left: Math.max(8, Math.min(pointerX, window.innerWidth - 188)),
      top: Math.max(8, Math.min(pointerY, window.innerHeight - 212)),
    });
    queueMicrotask(() => {
      const menu = sceneContextMenuElement;
      const target = sceneContextMenu();
      if (menu && target) {
        const rect = menu.getBoundingClientRect();
        setSceneContextMenu({
          ...target,
          left: Math.max(8, Math.min(target.left, window.innerWidth - rect.width - 8)),
          top: Math.max(8, Math.min(target.top, window.innerHeight - rect.height - 8)),
        });
      }
      menu?.querySelector<HTMLButtonElement>("[role=menuitem]:not(:disabled)")?.focus();
    });
  };
  const closeSceneContextMenu = (restoreFocus = true) => {
    const invoker = sceneContextMenuInvoker;
    sceneContextMenuInvoker = null;
    setSceneContextMenu(null);
    if (restoreFocus) queueMicrotask(() => invoker?.focus());
  };
  const sceneContextCue = () => {
    const target = sceneContextMenu();
    return target ? stableCues.find((cue) => cue.id === target.cueId) ?? null : null;
  };
  const renameContextScene = () => {
    const cue = sceneContextCue();
    closeSceneContextMenu(false);
    if (cue) beginSceneRename(cue);
  };
  const duplicateContextScene = () => {
    const cue = sceneContextCue();
    closeSceneContextMenu(false);
    if (cue && props.onDuplicateCue) void props.onDuplicateCue(cue);
  };
  const openContextSceneTimeline = () => {
    const cue = sceneContextCue();
    closeSceneContextMenu(false);
    if (cue?.child_timeline) void props.onOpenSuperScene(cue.id);
  };
  const requestContextSceneDelete = () => {
    const cue = sceneContextCue();
    closeSceneContextMenu(false);
    if (cue && props.onRemoveCue) void props.onRemoveCue(cue.id, true);
  };
  const handleContextMenuKeyDown = (
    event: KeyboardEvent & { currentTarget: HTMLDivElement },
    close: (restoreFocus?: boolean) => void,
  ) => {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key === "Tab") {
      window.setTimeout(() => close(false), 0);
      return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>(
      '[role="menuitem"]:not(:disabled)',
    )];
    if (items.length === 0) return;
    event.preventDefault();
    const current = Math.max(0, items.indexOf(document.activeElement as HTMLButtonElement));
    const next = event.key === "Home"
      ? 0
      : event.key === "End"
        ? items.length - 1
        : (current + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
    items[next]?.focus();
  };
  const createScene = (cueListId: number) => {
    props.onSelectCueList(cueListId);
    if (props.onCreateSceneForCueList) void props.onCreateSceneForCueList(cueListId);
    else void props.onOpenCueEditor();
  };
  const reorderCueLists = async (sourceId: number, targetId: number) => {
    if (sourceId === targetId || !props.onReorderCueLists) return;
    const ordered = cueLists().map((cueList) => cueList.id);
    const sourceIndex = ordered.indexOf(sourceId);
    const targetIndex = ordered.indexOf(targetId);
    if (sourceIndex < 0 || targetIndex < 0) return;
    ordered.splice(sourceIndex, 1);
    ordered.splice(ordered.indexOf(targetId), 0, sourceId);
    setBankDragId(null);
    setBankDropTargetId(null);
    await props.onReorderCueLists(ordered);
  };
  const submitBankEditor = async (event: SubmitEvent) => {
    event.preventDefault();
    if (bankEditorSubmitting()) return;
    const label = bankDraft().trim();
    if (!label) {
      setBankEditorError("Bank name is required.");
      bankInputElement?.focus();
      return;
    }
    const selected = selectedCueList();
    if (bankEditorMode() === "rename" && !selected) {
      setBankEditorError("The selected Bank is no longer available.");
      return;
    }
    const editingId = bankEditorMode() === "rename" ? selected!.id : null;
    const duplicate = cueLists().some((cueList) =>
      cueList.id !== editingId && cueList.label.trim().toLowerCase() === label.toLowerCase(),
    );
    if (duplicate) {
      setBankEditorError("That Bank name is already in use.");
      bankInputElement?.focus();
      bankInputElement?.select();
      return;
    }
    const mode = bankEditorMode();
    if (mode === null) {
      setBankEditorError("Bank editing is no longer available.");
      bankInputElement?.focus();
      return;
    }
    const failureMessage = (error?: unknown) => {
      const authoritative = props.bankMutationFailureMessage?.trim();
      if (authoritative) return authoritative;
      const operationSpecific = mode === "create"
        ? "Unable to create this Bank. Please try again."
        : "Unable to rename this Bank. Please try again.";
      if (operationSpecific) return operationSpecific;
      return String(error);
    };
    setBankEditorError(null);
    setBankEditorSubmitting(true);
    try {
      props.onCueListLabel(label);
      if (!sceneMatrixMounted) return;
      if (mode === "create") {
        const result = await props.onCreateCueList();
        if (!sceneMatrixMounted) return;
        if (result === false) {
          setBankEditorError(failureMessage());
          if (!sceneMatrixMounted) return;
          bankInputElement?.focus();
          return;
        }
      } else {
        const result = await props.onRenameCueList();
        if (!sceneMatrixMounted) return;
        if (result === false) {
          setBankEditorError(failureMessage());
          if (!sceneMatrixMounted) return;
          bankInputElement?.focus();
          return;
        }
      }
      setBankEditorMode(null);
      if (!sceneMatrixMounted) return;
      setBankDraft("");
      if (!sceneMatrixMounted) return;
      setBankEditorError(null);
    } catch (error) {
      if (!sceneMatrixMounted) return;
      setBankEditorError(failureMessage(error));
      if (!sceneMatrixMounted) return;
      bankInputElement?.focus();
    } finally {
      if (sceneMatrixMounted) setBankEditorSubmitting(false);
    }
  };
  createEffect(() => {
    if (bankEditorMode()) queueMicrotask(() => {
      if (!sceneMatrixMounted) return;
      bankInputElement?.focus();
      bankInputElement?.select();
    });
  });

  const calculatedColumns = createMemo<SceneMatrixColumn[]>(() => {
    return cueLists().map((cueList) => ({
      id: String(cueList.id),
      cueListId: cueList.id,
      label: cueList.label,
      cues: stableCues.filter((cue) => cue.cue_list_id === cueList.id),
    }));
  });
  const [stableColumns, setStableColumns] = createStore<SceneMatrixColumn[]>([]);
  createEffect(() => {
    setStableColumns(reconcile(calculatedColumns(), { key: "id" }));
  });
  const columns = () => stableColumns;

  // Rows a bank track can hold before wrapping into the next track. Measured
  // from the shared card scrollport height and the natural (unstretched) card
  // height; null until first measurement keeps the single-track fallback.
  const [matrixRows, setMatrixRows] = createSignal<number | null>(null);
  const bankTracks = (cueCount: number) => {
    const rows = matrixRows();
    return rows === null ? 1 : Math.max(1, Math.ceil(cueCount / rows));
  };
  // Each track is an independent vertical stack, so an expanded card (live
  // modifiers) only pushes the scenes below it in its own track instead of
  // stretching a row shared by every track.
  const bankTrackCues = (cues: CueSummary[]) => {
    const rows = matrixRows();
    if (rows === null || cues.length <= rows) return [cues];
    const tracks: CueSummary[][] = [];
    for (let start = 0; start < cues.length; start += rows) {
      tracks.push(cues.slice(start, start + rows));
    }
    return tracks;
  };
  const measureMatrixRows = () => {
    if (!scrollerElement) return;
    const cardsElement = scrollerElement.querySelector<HTMLElement>("[data-scene-matrix-column-scroll]");
    const cards = [...scrollerElement.querySelectorAll<HTMLElement>("[data-scene-matrix-cue-id]")];
    if (!cardsElement || cards.length === 0) return;
    const style = getComputedStyle(cardsElement);
    const available = cardsElement.clientHeight
      - (Number.parseFloat(style.paddingTop) || 0)
      - (Number.parseFloat(style.paddingBottom) || 0);
    const gap = Number.parseFloat(style.rowGap) || 0;
    const cellHeight = Math.min(...cards.map((card) => card.offsetHeight).filter((height) => height > 0));
    if (!Number.isFinite(cellHeight) || cellHeight <= 0 || available <= 0) return;
    const rows = Math.max(1, Math.floor((available + gap) / (cellHeight + gap)));
    if (rows !== matrixRows()) setMatrixRows(rows);
  };
  // The bank scroller hides its native horizontal scrollbar: a layout
  // scrollbar takes ~10px from the card height, so opening the Scene settings
  // pane (which narrows the matrix until it overflows) re-measured 4 rows as 3
  // and moved every scene. This overlay shows and drives the same position
  // without taking layout space, so scene positions stay put as in Daslight.
  const [scrollIndicator, setScrollIndicator] = createSignal<{ left: number; width: number } | null>(null);
  const updateScrollIndicator = () => {
    if (!scrollerElement) return;
    const { scrollWidth, clientWidth, scrollLeft } = scrollerElement;
    if (scrollWidth <= clientWidth + 1) {
      if (scrollIndicator() !== null) setScrollIndicator(null);
      return;
    }
    const width = Math.max(0.06, clientWidth / scrollWidth);
    const left = Math.min(1, Math.max(0, scrollLeft / (scrollWidth - clientWidth))) * (1 - width);
    const current = scrollIndicator();
    if (current && Math.abs(current.left - left) < 0.0005 && Math.abs(current.width - width) < 0.0005) return;
    setScrollIndicator({ left, width });
  };
  let indicatorDrag: { pointerId: number; startX: number; startScroll: number } | null = null;
  const scrollPerIndicatorPixel = (track: HTMLElement) => {
    if (!scrollerElement) return 0;
    const width = scrollIndicator()?.width ?? 1;
    const travel = track.getBoundingClientRect().width * (1 - width);
    return travel > 0 ? (scrollerElement.scrollWidth - scrollerElement.clientWidth) / travel : 0;
  };
  const startIndicatorDrag = (event: PointerEvent & { currentTarget: HTMLDivElement }) => {
    if (!scrollerElement || event.button !== 0) return;
    event.preventDefault();
    const track = event.currentTarget;
    const indicator = scrollIndicator();
    if (indicator && !(event.target instanceof Element && event.target.closest("[data-scene-matrix-scroll-thumb]"))) {
      // A track press centers the thumb under the pointer, then drags from there.
      const rect = track.getBoundingClientRect();
      const thumbLeft = (event.clientX - rect.left) / rect.width - indicator.width / 2;
      const ratio = Math.min(1, Math.max(0, thumbLeft / Math.max(0.0001, 1 - indicator.width)));
      scrollerElement.scrollLeft = ratio * (scrollerElement.scrollWidth - scrollerElement.clientWidth);
    }
    indicatorDrag = { pointerId: event.pointerId, startX: event.clientX, startScroll: scrollerElement.scrollLeft };
    try {
      track.setPointerCapture(event.pointerId);
    } catch {
      // Capture is best effort; moves over the track still drag.
    }
  };
  const moveIndicatorDrag = (event: PointerEvent & { currentTarget: HTMLDivElement }) => {
    if (!scrollerElement || !indicatorDrag || indicatorDrag.pointerId !== event.pointerId) return;
    scrollerElement.scrollLeft =
      indicatorDrag.startScroll + (event.clientX - indicatorDrag.startX) * scrollPerIndicatorPixel(event.currentTarget);
  };
  const endIndicatorDrag = (event: PointerEvent & { currentTarget: HTMLDivElement }) => {
    if (indicatorDrag?.pointerId !== event.pointerId) return;
    indicatorDrag = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };
  let measureFrame = 0;
  const scheduleMeasureMatrixRows = () => {
    if (measureFrame) return;
    measureFrame = window.requestAnimationFrame(() => {
      measureFrame = 0;
      measureMatrixRows();
      syncVisibleBank();
      updateScrollIndicator();
    });
  };
  createEffect(() => {
    // Re-measure when the set of rendered cards changes.
    columns().reduce((total, column) => total + column.cues.length, 0);
    scheduleMeasureMatrixRows();
  });
  onCleanup(() => {
    if (measureFrame) window.cancelAnimationFrame(measureFrame);
  });

  const syncVisibleBank = () => {
    if (!scrollerElement) return;
    const scrollerRect = scrollerElement.getBoundingClientRect();
    if (preferredBankId) {
      const preferredColumn = [...scrollerElement.querySelectorAll<HTMLElement>(
        "[data-scene-matrix-column]",
      )].find((column) => column.dataset.sceneMatrixColumn === preferredBankId);
      if (preferredColumn) {
        const preferredRect = preferredColumn.getBoundingClientRect();
        const preferredVisibleWidth = Math.max(
          0,
          Math.min(preferredRect.right, scrollerRect.right) -
            Math.max(preferredRect.left, scrollerRect.left),
        );
        if (preferredVisibleWidth >= 2) {
          setActiveBankId(preferredBankId);
          return;
        }
      }
      preferredBankId = null;
    }
    let bestColumnId = columns()[0]?.id ?? "";
    let bestVisibleWidth = -1;
    for (const column of scrollerElement.querySelectorAll<HTMLElement>("[data-scene-matrix-column]")) {
      const rect = column.getBoundingClientRect();
      const visibleWidth = Math.max(
        0,
        Math.min(rect.right, scrollerRect.right) - Math.max(rect.left, scrollerRect.left),
      );
      if (visibleWidth > bestVisibleWidth) {
        bestVisibleWidth = visibleWidth;
        bestColumnId = column.dataset.sceneMatrixColumn ?? "Show";
      }
    }
    setActiveBankId(bestColumnId);
  };

  const jumpToBank = (columnId: string) => {
    if (!scrollerElement) return;
    const target = [...scrollerElement.querySelectorAll<HTMLElement>("[data-scene-matrix-column]")]
      .find((column) => column.dataset.sceneMatrixColumn === columnId);
    if (!target) return;
    preferredBankId = columnId;
    scrollerElement.scrollTo({
      left: Math.max(0, target.offsetLeft - 3),
      behavior: "auto",
    });
    setActiveBankId(columnId);
    window.requestAnimationFrame(syncVisibleBank);
  };

  const handleMatrixWheel = (event: WheelEvent & { currentTarget: HTMLDivElement }) => {
    if (bankContextMenu()) closeContextMenu(false);
    if (sceneContextMenu()) closeSceneContextMenu(false);
    const columnScroller = event.target instanceof Element
      ? event.target.closest<HTMLElement>("[data-scene-matrix-column-scroll]")
      : null;
    const verticalWheelDominant = Math.abs(event.deltaY) >= Math.abs(event.deltaX);
    if (
      !event.shiftKey &&
      verticalWheelDominant &&
      columnScroller &&
      columnScroller.scrollHeight > columnScroller.clientHeight + 1
    ) {
      return;
    }
    handleHorizontalWheel(event);
  };

  onMount(() => {
    syncVisibleBank();
    scheduleMeasureMatrixRows();
    const resizeObserver = new ResizeObserver(scheduleMeasureMatrixRows);
    if (scrollerElement) {
      resizeObserver.observe(scrollerElement);
      const content = scrollerElement.querySelector<HTMLElement>(".sceneMatrixColumns");
      if (content) resizeObserver.observe(content);
    }
    const closeMenuOnOutsidePointer = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (bankContextMenuElement?.contains(target) || sceneContextMenuElement?.contains(target)) return;
      const targetElement = target instanceof Element ? target : target.parentElement;
      if (
        event.button === 2 &&
        targetElement?.closest("[data-scene-matrix-bank-jump], [data-scene-matrix-column-header]")
      ) return;
      if (bankContextMenu()) {
        const focusableOutside = targetElement?.closest(
          "button, a[href], input, select, textarea, [tabindex]:not([tabindex='-1'])",
        );
        closeContextMenu(!focusableOutside);
      }
      if (sceneContextMenu()) {
        const focusableOutside = targetElement?.closest(
          "button, a[href], input, select, textarea, [tabindex]:not([tabindex='-1'])",
        );
        closeSceneContextMenu(!focusableOutside);
      }
    };
    const closeMenuOnAncestorScroll = (event: Event) => {
      const target = event.target;
      // Context menus are fixed to their opening point. Their own content is
      // not a scrollport, but keep the exclusion symmetrical with Timeline so
      // a future bounded menu body cannot be mistaken for an outside scroll.
      if (target instanceof Node && (bankContextMenuElement?.contains(target) || sceneContextMenuElement?.contains(target))) {
        return;
      }
      if (bankContextMenu()) closeContextMenu(false);
      if (sceneContextMenu()) closeSceneContextMenu(false);
    };
    document.addEventListener("pointerdown", closeMenuOnOutsidePointer);
    window.addEventListener("scroll", closeMenuOnAncestorScroll, { capture: true, passive: true });
    onCleanup(() => {
      resizeObserver.disconnect();
      document.removeEventListener("pointerdown", closeMenuOnOutsidePointer);
      window.removeEventListener("scroll", closeMenuOnAncestorScroll, { capture: true });
    });
  });

  const beginDrag = (event: PointerEvent & { currentTarget: HTMLElement }, cue: CueSummary) => {
    if (event.button !== 0 || !event.isPrimary) return;
    dragPointer = {
      pointerId: event.pointerId,
      startClientX: event.clientX,
      startClientY: event.clientY,
      moved: false,
      cue,
    };
  };

  const updateDropIndicator = (
    event: PointerEvent & { currentTarget: HTMLElement },
  ) => {
    if (!dragPointer?.moved) {
      setDropIndicator(null);
      setDropTargetColumnId(null);
      return;
    }
    const sourceCard = event.currentTarget.closest<HTMLElement>("[data-scene-matrix-cue-id]");
    const hitElement = document.elementFromPoint(event.clientX, event.clientY);
    const targetCard = hitElement
      ?.closest<HTMLElement>("[data-scene-matrix-cue-id]");
    const sourceColumn = sourceCard?.closest<HTMLElement>("[data-scene-matrix-column]");
    const targetColumn = hitElement?.closest<HTMLElement>("[data-scene-matrix-column]");
    const sourceColumnId = sourceColumn?.dataset.sceneMatrixColumn;
    const targetColumnId = targetColumn?.dataset.sceneMatrixColumn;
    const targetCueId = Number(targetCard?.dataset.sceneMatrixCueId);
    const sameColumn = sourceColumnId === targetColumnId;
    if (
      !targetColumnId ||
      (sameColumn && !targetCard) ||
      (targetCard && (!Number.isFinite(targetCueId) || targetCueId === dragPointer.cue.id))
    ) {
      setDropIndicator(null);
      setDropTargetColumnId(null);
      return;
    }
    setDropTargetColumnId(targetColumnId);
    if (!targetCard) {
      setDropIndicator(null);
      return;
    }
    const targetRect = targetCard.getBoundingClientRect();
    const targetScrollerRect = targetCard
      .closest<HTMLElement>(".sceneMatrixCards")
      ?.getBoundingClientRect();
    const targetVisibleTop = targetScrollerRect
      ? Math.max(targetRect.top, targetScrollerRect.top)
      : targetRect.top;
    const targetVisibleBottom = targetScrollerRect
      ? Math.min(targetRect.bottom, targetScrollerRect.bottom)
      : targetRect.bottom;
    const targetVisibleMidpoint = targetVisibleBottom > targetVisibleTop
      ? targetVisibleTop + (targetVisibleBottom - targetVisibleTop) / 2
      : targetRect.top + targetRect.height / 2;
    setDropIndicator({
      cueId: targetCueId,
      position: event.clientY < targetVisibleMidpoint ? "before" : "after",
    });
  };

  const moveDrag = (event: PointerEvent & { currentTarget: HTMLElement }) => {
    if (!dragPointer || dragPointer.pointerId !== event.pointerId) return;
    const crossedThreshold = Math.hypot(
        event.clientX - dragPointer.startClientX,
        event.clientY - dragPointer.startClientY,
      ) > SCENE_MATRIX_STRIP_DRAG_THRESHOLD_PX;
    if (!dragPointer.moved && crossedThreshold) {
      dragPointer.moved = true;
      event.currentTarget.setPointerCapture(event.pointerId);
      setDragCueId(dragPointer.cue.id);
      props.onBeginTimelineCueDrag(
        dragPointer.cue,
        {
          pointerId: event.pointerId,
          clientX: dragPointer.startClientX,
          clientY: dragPointer.startClientY,
        },
        "scene-matrix",
      );
    }
    if (!dragPointer.moved) return;
    event.preventDefault();
    updateDropIndicator(event);
    props.onMoveTimelineCueDrag({
      pointerId: event.pointerId,
      clientX: event.clientX,
      clientY: event.clientY,
    });
  };

  const finishDrag = (
    event: PointerEvent & { currentTarget: HTMLElement },
    canceled: boolean,
  ) => {
    if (!dragPointer || dragPointer.pointerId !== event.pointerId) return;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    const moved = dragPointer.moved;
    const cueId = dragPointer.cue.id;
    dragPointer = null;
    setDragCueId(null);
    setDropTargetColumnId(null);
    setDropIndicator(null);
    if (!moved) {
      if (canceled) return;
      // WebView pointer sequences do not always synthesize a trailing click.
      // Select on pointer-up so the strip remains a reliable click target,
      // then swallow the compatibility click when the browser does emit one.
      event.preventDefault();
      suppressClickCueId = cueId;
      props.onSelectCue(cueId);
      window.setTimeout(() => {
        if (suppressClickCueId === cueId) suppressClickCueId = null;
      }, 0);
      return;
    }
    event.preventDefault();
    suppressClickCueId = cueId;
    window.setTimeout(() => {
      if (suppressClickCueId === cueId) suppressClickCueId = null;
    }, 0);
    props.onEndTimelineCueDrag({
      pointerId: event.pointerId,
      clientX: event.clientX,
      clientY: event.clientY,
    }, moved, canceled);
  };

  const isActive = (cue: CueSummary) => {
    if (cueLists().some((bank) => bank.id === cue.cue_list_id && bank.active_cue_id === cue.id)) {
      return true;
    }
    return cue.group_id
      ? props.activeGroupCueIds[cue.group_id] === cue.id
      : props.activeCueId === cue.id;
  };
  const bankActiveCueId = (cueListId: number): number | null => {
    const bank = cueLists().find((candidate) => candidate.id === cueListId);
    if (bank?.active_cue_id !== null && bank?.active_cue_id !== undefined) return bank.active_cue_id;
    const column = columns().find((candidate) => candidate.cueListId === cueListId);
    return column?.cues.find(isActive)?.id ?? null;
  };
  const effectsById = createMemo(() => new Map((props.effects ?? []).map((effect) => [effect.id, effect] as const)));
  const directChildTransportByCueId = createMemo(
    () => new Map((props.directChildTransports ?? []).map((transport) => [transport.cue_id, transport] as const)),
  );
  const cueActivatedAt = new Map<number, number>();
  let directChildSampledAt = typeof performance !== "undefined" ? performance.now() : 0;
  createEffect(() => {
    void props.directChildTransports;
    directChildSampledAt = typeof performance !== "undefined" ? performance.now() : 0;
  });
  const activeDynamicCueIds = createMemo(() => {
    const now = typeof performance !== "undefined" ? performance.now() : 0;
    const activeSet = new Set<number>();
    const dynamicIds: number[] = [];
    for (const cue of props.bankAuthority.cues) {
      if (!isActive(cue)) continue;
      activeSet.add(cue.id);
      if (!cueActivatedAt.has(cue.id)) {
        cueActivatedAt.set(cue.id, now);
      }
      if (sceneHasDynamicPlayback(cue)) {
        dynamicIds.push(cue.id);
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
    bpm: props.bpm ?? 120,
    effectsById: effectsById(),
    activeFade: props.activeFade,
    cueLiveModifiers: props.cueLiveModifiers,
    directChildTransport: directChildTransportByCueId().get(cue.id) ?? null,
    directChildSampledAtMs: directChildSampledAt,
  });

  return (
    <section
      class="sceneMatrixPanel"
      aria-label="Scene matrix grouped by scene bank"
      data-timeline-track={props.timelineTrack}
    >
      <header class="sceneMatrixSurfaceHeader">
        <div class="sceneMatrixCueListHeader sceneMatrixBankToolbarRow">
          <nav
            class="sceneMatrixCueListTabs sceneMatrixBankJumpStrip"
            aria-label="Scene bank navigation"
            data-wheel-scroll-surface="scene-cue-list-tabs"
            onWheel={handleHorizontalWheel}
          >
            <For each={cueLists()}>
              {(cueList, index) => (
                <button
                  type="button"
                  draggable={Boolean(props.onReorderCueLists)}
                  classList={{
                    active: activeBankId() === String(cueList.id),
                    bankDropTarget: bankDropTargetId() === cueList.id,
                  }}
                  data-scene-matrix-cue-list-tab={cueList.id}
                  data-scene-matrix-bank-jump={cueList.id}
                  aria-current={activeBankId() === String(cueList.id) ? "true" : undefined}
                  aria-label={`Jump to bank ${cueList.label}`}
                  style={{ "--group-identity-text": groupIdentityCss(`bank:${cueList.id}`, undefined, "text") }}
                  tabIndex={0}
                  onClick={() => {
                    selectCueList(cueList.id);
                    jumpToBank(String(cueList.id));
                  }}
                  onContextMenu={(event) => requestContextMenu(event, cueList.id)}
                  onDragStart={() => setBankDragId(cueList.id)}
                  onDragOver={(event) => {
                    if (!props.onReorderCueLists || bankDragId() === null || bankDragId() === cueList.id) return;
                    event.preventDefault();
                    setBankDropTargetId(cueList.id);
                  }}
                  onDrop={(event) => {
                    event.preventDefault();
                    const sourceId = bankDragId();
                    if (sourceId !== null) void reorderCueLists(sourceId, cueList.id);
                  }}
                  onDragEnd={() => {
                    setBankDragId(null);
                    setBankDropTargetId(null);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
                      event.preventDefault();
                      requestContextMenu(event, cueList.id);
                      return;
                    }
                    if (event.key === "Escape" && bankEditorMode()) {
                      event.preventDefault();
                      cancelBankEditor();
                      return;
                    }
                    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
                    event.preventDefault();
                    const list = cueLists();
                    const nextIndex = event.key === "Home"
                      ? 0
                      : event.key === "End"
                        ? list.length - 1
                        : Math.max(0, Math.min(
                          list.length - 1,
                          index() + (event.key === "ArrowLeft" ? -1 : 1),
                        ));
                    const next = list[nextIndex];
                    if (!next) return;
                    selectCueList(next.id);
                    jumpToBank(String(next.id));
                    queueMicrotask(() => document.querySelector<HTMLButtonElement>(
                      `[data-scene-matrix-cue-list-tab="${next.id}"]`,
                    )?.focus());
                  }}
                >
                  <span data-no-localize>{cueList.label}</span>
                  <small data-no-localize>{stableCues.filter((cue) => cue.cue_list_id === cueList.id).length}</small>
                </button>
              )}
            </For>
          </nav>
          <div class="sceneMatrixCueListActions">
            <Show when={bankEditorMode() === null}>
              <button
                type="button"
                data-scene-matrix-create-bank
                aria-label="Add bank"
                disabled={Boolean(props.bankAuthority.issue)}
                title={props.bankAuthority.issue
                  ? "Scene Bank editing is unavailable until the invalid Bank identity is repaired."
                  : undefined}
                onClick={beginCreateBank}
              >
                + Bank
              </button>
            </Show>
            <Show when={bankEditorMode()}>
              <form class="sceneMatrixBankEditor" onSubmit={submitBankEditor}>
                <label>
                  <span>Bank name</span>
                  <input
                    ref={(element) => { bankInputElement = element; }}
                    maxlength="64"
                    value={bankDraft()}
                    aria-invalid={Boolean(bankEditorError())}
                    aria-describedby={bankEditorError() ? "scene-matrix-bank-editor-error" : undefined}
                    onInput={(event) => setBankDraft(event.currentTarget.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Escape") {
                        event.preventDefault();
                        cancelBankEditor();
                      }
                    }}
                  />
                </label>
                <button
                  type="submit"
                  data-scene-matrix-save-bank
                  disabled={bankEditorSubmitting()}
                  aria-busy={bankEditorSubmitting() ? "true" : undefined}
                >
                  Save
                </button>
                <button
                  type="button"
                  data-scene-matrix-cancel-bank
                  disabled={bankEditorSubmitting()}
                  onClick={cancelBankEditor}
                >
                  Cancel
                </button>
                <Show when={bankEditorError()}>
                  {(error) => <span id="scene-matrix-bank-editor-error" data-scene-matrix-bank-editor-error role="alert">{error()}</span>}
                </Show>
              </form>
            </Show>
          </div>
          {props.toolbar}
        </div>
        <Show when={bankContextMenu()}>
          <div
            ref={(element) => { bankContextMenuElement = element; }}
            class="sceneMatrixBankContextMenu"
            role="menu"
            aria-label="Bank actions"
            tabindex="-1"
            style={{
              left: `${bankContextMenu()?.left ?? 0}px`,
              top: `${bankContextMenu()?.top ?? 0}px`,
            }}
            onKeyDown={(event) => {
              handleContextMenuKeyDown(event, closeContextMenu);
            }}
          >
            <button
              type="button"
              role="menuitem"
              data-scene-matrix-context-create-scene
              onClick={createContextScene}
            >
              New Scene
            </button>
            <button
              type="button"
              role="menuitem"
              data-scene-matrix-context-rename
              onClick={beginContextRename}
            >
              Rename
            </button>
            <button
              type="button"
              role="menuitem"
              data-scene-matrix-context-delete
              disabled={
                !props.onRemoveCueList ||
                cueLists().length <= 1
              }
              title={
                cueLists().length <= 1 ? "At least one bank is required." : undefined
              }
              onClick={requestContextDelete}
            >
              Delete
            </button>
            <Show when={cueLists().length <= 1}>
              <small class="sceneMatrixContextMenuHint" role="status">
                The last remaining bank cannot be deleted.
              </small>
            </Show>
          </div>
        </Show>
      </header>
      <Show when={sceneContextMenu()}>
        <div
          ref={(element) => { sceneContextMenuElement = element; }}
          class="sceneMatrixBankContextMenu sceneMatrixSceneContextMenu"
          role="menu"
          aria-label="Scene actions"
          tabindex="-1"
          style={{
            left: `${sceneContextMenu()?.left ?? 0}px`,
            top: `${sceneContextMenu()?.top ?? 0}px`,
          }}
          onKeyDown={(event) => handleContextMenuKeyDown(event, closeSceneContextMenu)}
        >
          <button
            type="button"
            role="menuitem"
            data-scene-matrix-scene-context-rename
            disabled={!props.onRenameCue}
            onClick={renameContextScene}
          >
            Rename
          </button>
          <button
            type="button"
            role="menuitem"
            data-scene-matrix-scene-context-duplicate
            disabled={!props.onDuplicateCue}
            onClick={duplicateContextScene}
          >
            Duplicate
          </button>
          <Show when={sceneContextCue()?.child_timeline}>
            <button
              type="button"
              role="menuitem"
              data-scene-matrix-scene-context-open-timeline
              onClick={openContextSceneTimeline}
            >
              Open Timeline
            </button>
          </Show>
          <button
            type="button"
            role="menuitem"
            class="danger"
            data-scene-matrix-scene-context-delete
            disabled={!props.onRemoveCue}
            onClick={requestContextSceneDelete}
          >
            Delete
          </button>
        </div>
      </Show>
      <div
        class="sceneMatrixScroller"
        ref={(element) => {
          scrollerElement = element;
        }}
        onScroll={() => {
          syncVisibleBank();
          updateScrollIndicator();
        }}
        data-wheel-scroll-surface="scene-matrix-banks"
        onWheel={handleMatrixWheel}
      >
        <Show when={props.bankAuthority.issue}>
          {(issue) => (
            <p
              class="sceneMatrixAuthorityUnavailable"
              role="alert"
              data-scene-matrix-bank-authority-unavailable={issue().kind}
            >
              {bankAuthorityIssueMessage(issue())}
            </p>
          )}
        </Show>
        <div class="sceneMatrixColumns" data-scene-matrix-rows={matrixRows() ?? undefined}>
          <For each={columns()}>
            {(column) => {
              // The data attribute keeps the deterministic hash hue for the
              // harness. Bank identity is deliberately separate from cue
              // group_id; group colors remain cue-level metadata.
              const bankIdentity = `bank:${column.cueListId}`;
              const hue = () => groupIdentityHue(bankIdentity);
              const groupCss = (role: "fill" | "text") =>
                groupIdentityCss(bankIdentity, undefined, role);
              return (
                <section
                  class="sceneMatrixColumn"
                  style={{
                    "--group-identity": groupCss("fill"),
                    "--group-identity-text": groupCss("text"),
                    "--scene-matrix-tracks": String(bankTracks(column.cues.length)),
                  }}
                  data-scene-matrix-column={column.id}
                  data-scene-matrix-tracks={bankTracks(column.cues.length)}
                  data-scene-matrix-drop-target={
                    dropTargetColumnId() === column.id ? "true" : undefined
                  }
                  aria-label={`Scene matrix column ${column.label}`}
                >
                  <i class="sceneMatrixBankStrip" aria-hidden="true" />
                  <header
                    class="sceneMatrixColumnHeader"
                    classList={{ bankDropTarget: bankDropTargetId() === column.cueListId }}
                    draggable={Boolean(props.onReorderCueLists)}
                    data-scene-matrix-group-hue={hue()}
                    data-scene-matrix-column-header={column.cueListId}
                    tabIndex={0}
                    onDragStart={() => setBankDragId(column.cueListId)}
                    onDragOver={(event) => {
                      if (!props.onReorderCueLists || bankDragId() === null || bankDragId() === column.cueListId) return;
                      event.preventDefault();
                      setBankDropTargetId(column.cueListId);
                    }}
                    onDrop={(event) => {
                      event.preventDefault();
                      const sourceId = bankDragId();
                      if (sourceId !== null) void reorderCueLists(sourceId, column.cueListId);
                    }}
                    onDragEnd={() => {
                      setBankDragId(null);
                      setBankDropTargetId(null);
                    }}
                    onContextMenu={(event) => requestContextMenu(event, column.cueListId)}
                    onKeyDown={(event) => {
                      if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
                        event.preventDefault();
                        requestContextMenu(event, column.cueListId);
                      }
                    }}
                  >
                    <div class="sceneMatrixColumnHeaderIdentity">
                      <strong data-no-localize>{column.label}</strong>
                      <span>{column.cues.length}</span>
                    </div>
                    <Show when={column.cues.length > 0}>
                      <div class="sceneMatrixBankTransport" data-scene-matrix-bank-transport={column.cueListId}>
                        <button
                          type="button"
                          class="sceneMatrixBankTransportButton"
                          data-scene-matrix-bank-release={column.cueListId}
                          aria-label={`Stop active scene in ${column.label}`}
                          title="Stop active scene"
                          disabled={bankActiveCueId(column.cueListId) === null}
                          onClick={(event) => {
                            event.stopPropagation();
                            const cueId = bankActiveCueId(column.cueListId);
                            if (cueId !== null) void props.onReleaseCue(cueId);
                          }}
                        >
                          <svg viewBox="0 0 12 12" aria-hidden="true"><rect x="2.5" y="2" width="2.5" height="8" /><rect x="7" y="2" width="2.5" height="8" /></svg>
                        </button>
                        <Show when={props.onTriggerCueList}>
                          {(stepBank) => (
                            <>
                              <button
                                type="button"
                                class="sceneMatrixBankTransportButton"
                                data-scene-matrix-bank-step="previous"
                                aria-label={`Previous scene in ${column.label}`}
                                title="Previous scene"
                                onClick={(event) => {
                                  event.stopPropagation();
                                  void stepBank()(column.cueListId, "previous");
                                }}
                              >
                                <svg viewBox="0 0 12 12" aria-hidden="true"><rect x="2" y="2" width="1.8" height="8" /><path d="M10 2v8L4.2 6z" /></svg>
                              </button>
                              <button
                                type="button"
                                class="sceneMatrixBankTransportButton"
                                data-scene-matrix-bank-step="next"
                                aria-label={`Next scene in ${column.label}`}
                                title="Next scene"
                                onClick={(event) => {
                                  event.stopPropagation();
                                  void stepBank()(column.cueListId, "next");
                                }}
                              >
                                <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 2v8l5.8-4z" /><rect x="8.2" y="2" width="1.8" height="8" /></svg>
                              </button>
                            </>
                          )}
                        </Show>
                        <button
                          type="button"
                          class="sceneMatrixCreateScene"
                          data-scene-matrix-create-scene={column.cueListId}
                          aria-label={`Add scene to ${column.label}`}
                          onClick={(event) => {
                            event.stopPropagation();
                            createScene(column.cueListId);
                          }}
                        >
                          + Scene
                        </button>
                      </div>
                    </Show>
                  </header>
                  <div
                    class="sceneMatrixCards"
                    data-scene-matrix-column-scroll
                    data-scene-matrix-column-drop-position={
                      dropTargetColumnId() === column.id && !dropIndicator()
                        ? "after"
                        : undefined
                    }
                  >
                    <Show when={column.cues.length > 0} fallback={
                      <div class="sceneMatrixEmptyAction" data-scene-matrix-empty-bank={column.cueListId}>
                        <button
                          type="button"
                          data-scene-matrix-open-cue-editor={column.cueListId}
                          data-scene-matrix-create-scene={column.cueListId}
                          onClick={() => createScene(column.cueListId)}
                        >
                          + Scene
                        </button>
                      </div>
                    }>
                      <Index each={bankTrackCues(column.cues)}>
                        {(trackCues) => (
                      <div class="sceneMatrixTrack" data-scene-matrix-track>
                      <For each={trackCues()}>
                        {(cue) => {
                          const flashMode = () => authoredCueLiveModifier(cue).flash;
                          const kind = () => sceneCueKind(cue);
                          const flashRelease = (event: PointerEvent) => {
                            if (!flashMode()) return;
                            event.stopPropagation();
                            heldFlash.release(cue.id);
                          };
                          return (
                            <article
                              class="sceneMatrixCard"
                              classList={{
                                active: isActive(cue),
                                selected: props.selectedCueId === cue.id,
                              }}
                              style={{
                                // Scene Matrix is bank-first: a cue's persisted
                                // identity color belongs to the editor/detail
                                // surface, while every card in this column must
                                // share the owning Bank accent after DnD,
                                // Undo/Redo, and reload.
                                "--cue-identity": groupCss("fill"),
                                "--cue-identity-text": groupCss("text"),
                              }}
                              data-scene-matrix-cue-id={cue.id}
                              data-scene-matrix-cue-list-id={cue.cue_list_id}
                              data-scene-matrix-cue-hue={hue()}
                              data-scene-matrix-active={isActive(cue) ? "true" : "false"}
                              data-scene-matrix-selected={props.selectedCueId === cue.id ? "true" : "false"}
                              data-scene-matrix-drop-position={
                                dropIndicator()?.cueId === cue.id
                                  ? dropIndicator()!.position
                                  : undefined
                              }
                              data-timeline-cue-drag-source={cue.id}
                              onContextMenu={(event) => requestSceneContextMenu(event, cue)}
                              onKeyDown={(event) => {
                                if (event.key === "F2") { event.preventDefault(); beginSceneRename(cue); return; }
                                if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
                                  event.preventDefault();
                                  requestSceneContextMenu(event, cue);
                                }
                              }}
                            >
                              <button
                                type="button"
                                class="sceneMatrixTrigger"
                                classList={{ flash: flashMode() }}
                                data-scene-flash-cue={flashMode() ? cue.id : undefined}
                                {...controlMappingTargetData({
                                  action: "TriggerCue",
                                  midi_action: flashMode() ? "FlashCue" : "ToggleCue",
                                  cue_id: cue.id,
                                  label: `Cue ${cue.cue_number || cue.id} ${cue.label}`,
                                })}
                                aria-label={
                                  flashMode()
                                    ? `Flash Cue ${cue.label}`
                                    : isActive(cue)
                                      ? `Release Cue ${cue.label}`
                                      : `Trigger Cue ${cue.label}`
                                }
                                onPointerDown={(event) => {
                                  if (!flashMode()) return;
                                  // Flash pads are momentary: press activates the
                                  // scene, release always releases it, and the
                                  // press never starts a timeline drag.
                                  event.stopPropagation();
                                  event.preventDefault();
                                  event.currentTarget.setPointerCapture(event.pointerId);
                                  heldFlash.begin(cue.id);
                                }}
                                onPointerUp={flashRelease}
                                onPointerCancel={flashRelease}
                                onKeyDown={(event) => {
                                  if (!flashMode() || event.repeat) return;
                                  if (event.key === " " || event.key === "Enter") {
                                    event.preventDefault();
                                    heldFlash.begin(cue.id);
                                  }
                                }}
                                onKeyUp={(event) => {
                                  if (!flashMode()) return;
                                  if (event.key === " " || event.key === "Enter") {
                                    event.preventDefault();
                                    heldFlash.release(cue.id);
                                  }
                                }}
                                onClick={(event) => {
                                  if (flashMode()) {
                                    event.preventDefault();
                                    return;
                                  }
                                  if (suppressClickCueId === cue.id) {
                                    suppressClickCueId = null;
                                    event.preventDefault();
                                    return;
                                  }
                                  if (isActive(cue)) {
                                    void props.onReleaseCue(cue.id);
                                  } else {
                                    void props.onTriggerCue(cue.id);
                                  }
                                }}
                              >
                                <span
                                  class="sceneMatrixCuePrimaryRow"
                                  data-scene-matrix-primary-row
                                >
                                  <span data-no-localize class="sceneMatrixCueNumber">{cue.cue_number || cue.id}</span>
                                  {/* The name is part of the pad: clicking it plays the
                                      scene like the rest of the card (owner 2026-12-12).
                                      Rename is F2 or right-click > Rename, so renaming
                                      never fires a scene on stage. */}
                                  <strong
                                    data-no-localize
                                    data-scene-matrix-cue-name
                                    title={cue.label}
                                  >
                                    {cue.label}
                                  </strong>
                                </span>
                                <span
                                  class="sceneMatrixCueMetaRow"
                                  classList={{ hasSuperScene: Boolean(cue.child_timeline) }}
                                  data-scene-matrix-meta-row
                                >
                                  <span class="sceneMatrixTypeBadges">
                                    <span
                                      class={`sceneMatrixKindBadge uiMicroLabel ${kind() === "TIMELINE" ? "super" : kind().toLowerCase()}`}
                                      data-scene-matrix-kind={kind()}
                                      data-no-localize
                                    >
                                      {kind()}
                                    </span>
                                  </span>
                                  <Show when={flashMode()}>
                                    <span class="sceneMatrixFlashBadge" data-scene-flash-badge={cue.id}>
                                      FLASH
                                    </span>
                                  </Show>
                                  <Show when={(cue.recall_mode ?? "Coexist") === "ReplaceGroup"}>
                                    <span
                                      class="sceneMatrixReplaceBadge"
                                      title="Exclusive: playing this scene releases the other scenes in its group"
                                      aria-label="Exclusive in group"
                                    >
                                      Excl
                                    </span>
                                  </Show>
                                  <small data-scene-matrix-time title={`Fade ${displayNumber(cue.fade_ms, 0)} ms`}>
                                    {displayNumber(cue.fade_ms / 1000, 2)}s
                                  </small>
                                </span>
                              </button>
                              <Show when={sceneRename()?.cueId === cue.id}>
                                <div class="sceneMatrixRenameEditor" data-scene-matrix-rename={cue.id}>
                                  <input
                                    data-scene-matrix-rename-input
                                    aria-label="Scene name"
                                    aria-invalid={Boolean(sceneRename()?.error)}
                                    value={sceneRename()?.label ?? ''}
                                    disabled={sceneRename()?.saving}
                                    onInput={(event) => { const edit = sceneRename(); if (edit) setSceneRename({ ...edit, label: event.currentTarget.value, error: null }); }}
                                    onBlur={() => { if (!sceneRename()?.error) void saveSceneRename(); }}
                                    onKeyDown={(event) => {
                                      event.stopPropagation();
                                      if (event.isComposing) return;
                                      if (event.key === 'Enter') { event.preventDefault(); void saveSceneRename(); }
                                      if (event.key === 'Escape' && !sceneRename()?.saving) { event.preventDefault(); setSceneRename(null); }
                                    }}
                                    onPointerDown={(event) => event.stopPropagation()}
                                    onClick={(event) => event.stopPropagation()}
                                  />
                                  <Show when={sceneRename()?.error}><span role="alert">{sceneRename()?.error}</span></Show>
                                </div>
                              </Show>
                              <Show when={cue.child_timeline}>
                                <button
                                  type="button"
                                  class="sceneMatrixKindBadge superScene sceneMatrixSuperSceneAction"
                                  data-scene-matrix-super-scene={cue.id}
                                  data-no-localize
                                  title={`Open Timeline ${cue.label}`}
                                  aria-label={`Open Timeline ${cue.label}`}
                                  onPointerDown={(event) => event.stopPropagation()}
                                  onPointerMove={(event) => event.stopPropagation()}
                                  onPointerUp={(event) => event.stopPropagation()}
                                  onPointerCancel={(event) => event.stopPropagation()}
                                  onClick={(event) => {
                                    event.preventDefault();
                                    event.stopPropagation();
                                    void props.onOpenSuperScene(cue.id);
                                  }}
                                >
                                  TL
                                </button>
                              </Show>
                              <button
                                type="button"
                                class="sceneMatrixEditStrip"
                                classList={{ dragging: dragCueId() === cue.id }}
                                data-scene-matrix-edit-strip={cue.id}
                                data-scene-matrix-drag-threshold={SCENE_MATRIX_STRIP_DRAG_THRESHOLD_PX}
                                title={`Click to select Cue ${cue.label}; drag to reorder or move between banks`}
                                aria-label={`Edit scene settings for Cue ${cue.label}`}
                                aria-pressed={props.selectedCueId === cue.id}
                                onPointerDown={(event) => {
                                  event.stopPropagation();
                                  beginDrag(event, cue);
                                }}
                                onPointerMove={(event) => {
                                  event.stopPropagation();
                                  moveDrag(event);
                                }}
                                onPointerUp={(event) => {
                                  event.stopPropagation();
                                  finishDrag(event, false);
                                }}
                                onPointerCancel={(event) => {
                                  event.stopPropagation();
                                  finishDrag(event, true);
                                }}
                                onClick={(event) => {
                                  event.stopPropagation();
                                  if (suppressClickCueId === cue.id) {
                                    suppressClickCueId = null;
                                    event.preventDefault();
                                    return;
                                  }
                                  props.onSelectCue(cue.id);
                                }}
                              >
                                <span
                                  class="sceneMatrixEditStripBand"
                                  aria-hidden="true"
                                  data-no-localize
                                />
                              </button>
                              <Show when={isActive(cue) && playbackIndicator(cue).showBar}>
                                {(() => {
                                  const indicator = () => playbackIndicator(cue);
                                  return (
                                    <div
                                      class="sceneMatrixProgress"
                                      classList={{
                                        dynamic: indicator().elapsedMs !== null,
                                        looping: indicator().looping,
                                      }}
                                      data-scene-matrix-progress={cue.id}
                                    >
                                      <div class="sceneMatrixProgressHeader">
                                        <Show
                                          when={indicator().elapsedMs !== null}
                                          fallback={<span class="sceneMatrixProgressLive">LIVE</span>}
                                        >
                                          <span class="sceneMatrixProgressTime tabularNums" data-no-localize>
                                            {formatScenePlaybackTime(indicator().elapsedMs!)}
                                          </span>
                                        </Show>
                                        <Show when={indicator().looping}>
                                          <span
                                            class="sceneMatrixProgressLoop"
                                            title="Looping scene"
                                            aria-hidden="true"
                                            data-no-localize
                                          >
                                            ↻
                                          </span>
                                        </Show>
                                      </div>
                                      <progress
                                        max="1"
                                        value={indicator().progress}
                                        aria-label={`Cue ${cue.label} progress`}
                                      />
                                    </div>
                                  );
                                })()}
                              </Show>
                              <Show
                                when={
                                  isActive(cue) &&
                                  props.onSetCueLiveModifier &&
                                  props.onClearCueLiveModifier
                                }
                              >
                                <CueLiveModifierStrip
                                  cue={cue}
                                  liveStates={props.cueLiveModifiers}
                                  onSetCueLiveModifier={props.onSetCueLiveModifier!}
                                  onClearCueLiveModifier={props.onClearCueLiveModifier!}
                                />
                              </Show>
                            </article>
                          );
                        }}
                      </For>
                      </div>
                        )}
                      </Index>
                    </Show>
                  </div>
                </section>
              );
            }}
          </For>
        </div>
      </div>
      <Show when={scrollIndicator()}>
        {(indicator) => (
          <div
            class="sceneMatrixScrollIndicator"
            data-scene-matrix-scroll-indicator
            aria-hidden="true"
            onPointerDown={startIndicatorDrag}
            onPointerMove={moveIndicatorDrag}
            onPointerUp={endIndicatorDrag}
            onPointerCancel={endIndicatorDrag}
          >
            <span
              class="sceneMatrixScrollThumb"
              data-scene-matrix-scroll-thumb
              style={{ left: `${indicator().left * 100}%`, width: `${indicator().width * 100}%` }}
            />
          </div>
        )}
      </Show>
    </section>
  );
}
