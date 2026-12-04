/**
 * Pan/tilt pads place 0% and 100% on an inner field inset by the cursor
 * radius, so the cursor stays whole at the pad edges and corners instead of
 * being clipped to a quarter circle. Pointer input maps through the same field.
 */
export const panTiltPadPointerFraction = (event: PointerEvent) => {
  const pad = event.currentTarget as HTMLElement;
  const field = pad.querySelector<HTMLElement>(".panTiltField") ?? pad;
  const bounds = field.getBoundingClientRect();
  const clamp = (value: number) => Math.min(1, Math.max(0, value));
  return {
    x: clamp((event.clientX - bounds.left) / Math.max(1, bounds.width)),
    y: clamp((event.clientY - bounds.top) / Math.max(1, bounds.height)),
  };
};
