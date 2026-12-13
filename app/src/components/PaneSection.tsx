import { Show, type JSX } from "solid-js";

/** One titled panel of the Scene settings pane. */
export function PaneSection(props: {
  name: string;
  title: string;
  aside?: JSX.Element;
  children: JSX.Element;
}) {
  return (
    <section class="paneSection" data-pane-section={props.name}>
      <header>
        <h4>{props.title}</h4>
        <Show when={props.aside !== undefined}>{props.aside}</Show>
      </header>
      {props.children}
    </section>
  );
}
