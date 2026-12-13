import { splitProps, type JSX } from "solid-js";
import { dmxReadout, dmxValueFromReadout } from "../dmxReadout";

type DmxValueInputProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "type" | "min" | "max" | "step" | "value" | "onInput" | "onChange"> & {
  value: number;
  onValue: (value: number) => void;
  /** Write once on Enter or blur instead of at each keystroke. */
  commitOnChange?: boolean;
};

/** Number field in DMX 0-255; the value it reads and writes is the stored 16-bit one. */
export function DmxValueInput(props: DmxValueInputProps) {
  const [local, inputProps] = splitProps(props, ["value", "onValue", "commitOnChange"]);
  const write = (event: Event & { currentTarget: HTMLInputElement }) =>
    local.onValue(dmxValueFromReadout(Number(event.currentTarget.value)));
  return (
    <input
      {...inputProps}
      type="number"
      min="0"
      max="255"
      step="1"
      value={dmxReadout(local.value)}
      onInput={(event) => { if (!local.commitOnChange) write(event); }}
      onChange={(event) => { if (local.commitOnChange) write(event); }}
    />
  );
}
