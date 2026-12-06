export interface ControlStagePickToolsProps {
  canPick: boolean;
  hasPick: boolean;
  onSelectAll: () => void;
  onInvert: () => void;
  onKeepEvery: (step: 2 | 3 | 4) => void;
  onStep: (direction: -1 | 1) => void;
}

/**
 * Daslight's selection column beside the CONTROL stage. Every tool works on
 * the cell pick: invert flips each cell, ½ ⅓ ¼ keep every 2nd, 3rd or 4th
 * picked cell in pick order, and ↓ ↑ move each picked cell to the previous or
 * next cell in patch order.
 */
export function ControlStagePickTools(props: ControlStagePickToolsProps) {
  const keepButtons = [
    { step: 2 as const, label: "½", title: "Keep every 2nd picked cell" },
    { step: 3 as const, label: "⅓", title: "Keep every 3rd picked cell" },
    { step: 4 as const, label: "¼", title: "Keep every 4th picked cell" },
  ];
  return (
    <div
      class="controlStagePickTools"
      role="toolbar"
      aria-orientation="vertical"
      aria-label="Selection tools"
      data-control-stage-pick-tools
    >
      <button
        type="button"
        data-control-stage-pick-tool="all"
        title="Select all"
        aria-label="Select all"
        disabled={!props.canPick}
        onClick={() => props.onSelectAll()}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M2.5 2.5h4v4h-4zM9.5 2.5h4v4h-4zM2.5 9.5h4v4h-4zM9.5 9.5h4v4h-4z" />
        </svg>
      </button>
      <button
        type="button"
        data-control-stage-pick-tool="invert"
        title="Invert selection"
        aria-label="Invert selection"
        disabled={!props.canPick}
        onClick={() => props.onInvert()}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M5 13.5V2.5M2.5 5 5 2.5 7.5 5M11 2.5v11M8.5 11l2.5 2.5 2.5-2.5" />
        </svg>
      </button>
      {keepButtons.map((entry) => (
        <button
          type="button"
          data-control-stage-pick-tool={`keep-${entry.step}`}
          title={entry.title}
          aria-label={entry.title}
          disabled={!props.hasPick}
          onClick={() => props.onKeepEvery(entry.step)}
        >
          <span data-no-localize>{entry.label}</span>
        </button>
      ))}
      <button
        type="button"
        data-control-stage-pick-tool="previous"
        title="Move pick to the previous cell"
        aria-label="Move pick to the previous cell"
        disabled={!props.hasPick}
        onClick={() => props.onStep(-1)}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M8 2.5v11M3.5 9 8 13.5 12.5 9" />
        </svg>
      </button>
      <button
        type="button"
        data-control-stage-pick-tool="next"
        title="Move pick to the next cell"
        aria-label="Move pick to the next cell"
        disabled={!props.hasPick}
        onClick={() => props.onStep(1)}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M8 13.5v-11M3.5 7 8 2.5 12.5 7" />
        </svg>
      </button>
    </div>
  );
}
