/**
 * Keeps a `<select>` showing the value the app last assigned to it.
 *
 * Solid assigns a bound `value` as soon as the element exists. When the
 * options come from `<For>` (or any later insert) the matching option does not
 * exist yet, the assignment silently falls back to the first option, and the
 * binding never re-runs because its value did not change. After a workspace
 * switch the Perform transition read "Cut" while Take still ran the stored
 * Crossfade, and a layer blended Screen read "Normal".
 *
 * The HTMLSelectElement value setter is wrapped once (as `rangeFill` does for
 * ranges) to remember each programmatic value; one MutationObserver re-applies
 * it when options are added or replaced. An operator's own pick (input/change)
 * clears the memory, so the select never fights the operator.
 */

const selectValueSyncInstalled = Symbol.for("syndocal.selectValueSyncInstalled");

export function installSelectValueSync(doc: Document = document) {
  const view = doc.defaultView as (Window & typeof globalThis) | null;
  if (!view) return;
  const prototype = view.HTMLSelectElement.prototype as HTMLSelectElement & {
    [selectValueSyncInstalled]?: true;
  };
  if (prototype[selectValueSyncInstalled]) return;
  const descriptor = Object.getOwnPropertyDescriptor(view.HTMLSelectElement.prototype, "value");
  if (!descriptor?.get || !descriptor.set) return;
  const { get, set } = descriptor;
  const assigned = new WeakMap<HTMLSelectElement, string>();

  Object.defineProperty(view.HTMLSelectElement.prototype, "value", {
    configurable: true,
    enumerable: descriptor.enumerable,
    get,
    set(this: HTMLSelectElement, value: string) {
      set.call(this, value);
      assigned.set(this, String(value));
    },
  });
  Object.defineProperty(prototype, selectValueSyncInstalled, { value: true });

  const forget = (event: Event) => {
    if (event.target instanceof view.HTMLSelectElement) assigned.delete(event.target);
  };
  doc.addEventListener("input", forget, true);
  doc.addEventListener("change", forget, true);

  const reapply = (select: HTMLSelectElement) => {
    const wanted = assigned.get(select);
    if (wanted === undefined || get.call(select) === wanted) return;
    for (const option of select.options) {
      if (option.value === wanted) {
        set.call(select, wanted);
        return;
      }
    }
  };
  const isOptionNode = (node: Node) =>
    node instanceof view.HTMLOptionElement || node instanceof view.HTMLOptGroupElement;

  new view.MutationObserver((records) => {
    let touched: Set<HTMLSelectElement> | null = null;
    for (const record of records) {
      if (record.type !== "childList") continue;
      const target = record.target;
      const select = target instanceof view.HTMLSelectElement
        ? target
        : target instanceof view.HTMLOptGroupElement || target instanceof view.HTMLOptionElement
          ? target.closest("select")
          : null;
      if (select) {
        (touched ??= new Set()).add(select);
        continue;
      }
      // A select inserted with its options already inside it.
      record.addedNodes.forEach((node) => {
        if (node instanceof view.HTMLSelectElement) (touched ??= new Set()).add(node);
        else if (node instanceof view.Element && !isOptionNode(node)) {
          for (const nested of node.getElementsByTagName("select")) (touched ??= new Set()).add(nested);
        }
      });
    }
    touched?.forEach(reapply);
  }).observe(doc.documentElement, { subtree: true, childList: true });
}
