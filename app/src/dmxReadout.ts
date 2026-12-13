import type { ChannelFunctionSummary } from "./types";

export const clampDmxValue = (value: number) =>
  Math.min(65_535, Math.max(0, Math.round(Number.isFinite(value) ? value : 0)));

/**
 * The 0-255 a console shows for a stored 16-bit value. It is the high byte,
 * which is what the engine outputs on the channel (the coarse one at 16 bits).
 */
export const dmxReadout = (value: number) => clampDmxValue(value) >> 8;

export const dmxValueFromReadout = (shown: number) => clampDmxValue(shown * 257);

/** The channel values a function answers to, as the fixture's manual lists them. */
export const dmxFunctionRange = (fn: Pick<ChannelFunctionSummary, "dmx_from" | "dmx_to">) => {
  const first = Math.ceil(clampDmxValue(Math.min(fn.dmx_from, fn.dmx_to)) / 257);
  const last = Math.floor(clampDmxValue(Math.max(fn.dmx_from, fn.dmx_to)) / 257);
  return `${first}-${Math.max(first, last)}`;
};
