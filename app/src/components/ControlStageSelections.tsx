import { Index, Show, createSignal } from "solid-js";

export interface ControlStageSelectionRow {
  id: number;
  label: string;
  /** Members whose fixture still exists in the patch. */
  memberCount: number;
}

export interface ControlStageSelectionsProps {
  rows: ControlStageSelectionRow[];
  activeSelectionId: number | null;
  canCreate: boolean;
  onCreate: () => void;
  onRecall: (selectionId: number) => void;
  onRename: (selectionId: number, label: string) => void;
  onDelete: (selectionId: number) => void;
}

/**
 * Saved fixture selections beside the EDIT stage, as Daslight's SELECTIONS
 * list: "+" saves the current pick, a row recalls it in its saved order, a
 * double-click (or F2) renames it and Delete removes it. Every edit is one
 * undoable project step, so none asks for confirmation.
 */
export function ControlStageSelections(props: ControlStageSelectionsProps) {
  const [editingId, setEditingId] = createSignal<number | null>(null);

  const commitRename = (row: ControlStageSelectionRow, value: string) => {
    setEditingId(null);
    const label = value.trim();
    if (label.length > 0 && label !== row.label) props.onRename(row.id, label);
  };

  const handleRowKeyDown = (event: KeyboardEvent, row: ControlStageSelectionRow) => {
    if (event.key === "F2") {
      event.preventDefault();
      setEditingId(row.id);
    } else if (event.key === "Delete") {
      event.preventDefault();
      props.onDelete(row.id);
    }
  };

  return (
    <section
      class="controlStageSelections"
      data-control-stage-chrome-operation="selections"
      data-control-stage-selection-list
      data-persistent-band-part="selections"
      aria-label="Saved fixture selections"
    >
      <div class="controlStageSelectionsHeader">
        <strong>Selections</strong>
        <button
          type="button"
          class="controlStageSelectionAdd"
          data-control-stage-selection-create
          title="Save the current pick as a selection"
          aria-label="Save the current pick as a selection"
          disabled={!props.canCreate}
          onClick={() => props.onCreate()}
        >
          +
        </button>
      </div>
      <div class="controlStageSelectionNames" role="list">
        <Show
          when={props.rows.length > 0}
          fallback={<span class="empty">No saved selections</span>}
        >
          {/* Index, not For: rows are rebuilt from every engine snapshot, and
              keying by object identity would replace the button between
              pointerdown and pointerup, so a click would never land. */}
          <Index each={props.rows}>
            {(rowAccessor) => {
              const row = () => rowAccessor();
              return (
              <div
                role="listitem"
                class="controlStageSelectionRow"
                classList={{ active: props.activeSelectionId === row().id }}
                data-fixture-selection-id={row().id}
              >
                <Show
                  when={editingId() === row().id}
                  fallback={
                    <button
                      type="button"
                      class="controlStageSelectionRecall"
                      data-fixture-selection-recall
                      aria-pressed={props.activeSelectionId === row().id}
                      title={row().label}
                      onClick={() => props.onRecall(row().id)}
                      onDblClick={() => setEditingId(row().id)}
                      onKeyDown={(event) => handleRowKeyDown(event, row())}
                    >
                      <span data-no-localize>{row().label}</span>
                      <small data-no-localize>{row().memberCount}</small>
                    </button>
                  }
                >
                  <input
                    class="controlStageSelectionRename"
                    data-fixture-selection-rename
                    aria-label="Selection name"
                    maxLength={80}
                    // Uncontrolled: snapshot updates re-run row(), and a bound
                    // value would reset the text while it is being typed.
                    ref={(input) => {
                      input.value = row().label;
                      queueMicrotask(() => { input.focus(); input.select(); });
                    }}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") commitRename(row(), event.currentTarget.value);
                      else if (event.key === "Escape") setEditingId(null);
                    }}
                    onBlur={(event) => {
                      if (editingId() === row().id) commitRename(row(), event.currentTarget.value);
                    }}
                  />
                </Show>
                <button
                  type="button"
                  class="controlStageSelectionDelete"
                  data-fixture-selection-delete
                  title="Delete selection"
                  aria-label="Delete selection"
                  onClick={() => props.onDelete(row().id)}
                >
                  ×
                </button>
              </div>
              );
            }}
          </Index>
        </Show>
      </div>
    </section>
  );
}
