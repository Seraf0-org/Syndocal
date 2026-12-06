import { Index, Show } from "solid-js";
import type { ControlCategory } from "../uiModes";

export interface AttributeCategoryRow {
  id: ControlCategory;
  label: string;
  count: number;
  hasVisual: boolean;
  hasWritten?: boolean;
}

interface AttributeCategoryRailProps {
  categories: AttributeCategoryRow[];
  activeCategory: ControlCategory;
  className: string;
  ariaLabel: string;
  showWrittenState?: boolean;
  onCategory: (category: ControlCategory) => void;
}

export function AttributeCategoryRail(props: AttributeCategoryRailProps) {
  return (
    <nav class={props.className} aria-label={props.ariaLabel}>
      {/* Index, not For: the rows are rebuilt whenever counts or written
          state change, and keying by object identity would replace the
          button between pointerdown and pointerup, losing the click. */}
      <Index each={props.categories}>
        {(row) => {
          const category = () => row();
          return (
          <button
            classList={{
              active: props.activeCategory === category().id,
              written: Boolean(props.showWrittenState && category().hasWritten),
            }}
            disabled={!category().hasVisual && category().count === 0}
            onClick={() => props.onCategory(category().id)}
            aria-pressed={props.activeCategory === category().id}
            title={props.showWrittenState ? (category().hasWritten ? "Written values" : "No written values") : undefined}
          >
            <span>
              <Show when={props.showWrittenState}>
                <i class="attributeCategoryWriteDot" aria-hidden="true" />
              </Show>
              {category().label}
            </span>
            <small>{category().count}</small>
          </button>
          );
        }}
      </Index>
    </nav>
  );
}
