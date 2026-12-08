/**
 * Renderer mirror of `protocol::move_reference_axis`: ASCII alphanumeric
 * normalization, Tilt taking precedence over Pan, substring aliases, and
 * movement modifiers (`PanTiltSpeed`, `PanMode`, `TiltRotate`) never counted
 * as a position axis.
 */
export type MovementAxis = "pan" | "tilt";

const MOVEMENT_MODIFIERS = ["speed", "time", "mode", "rotat"];

export const movementAxis = (attribute: string): MovementAxis | null => {
  const normalized = attribute.toLowerCase().replace(/[^a-z0-9]/g, "");
  const tilt = normalized.includes("tilt");
  const pan = normalized.includes("pan");
  if ((pan && tilt) || MOVEMENT_MODIFIERS.some((word) => normalized.includes(word))) return null;
  if (tilt) return "tilt";
  if (pan) return "pan";
  return null;
};

export const hasSinglePanTiltPair = (controls: readonly { attribute: string }[]) => {
  let pan = 0;
  let tilt = 0;
  for (const control of controls) {
    const axis = movementAxis(control.attribute);
    if (axis === "pan") pan += 1;
    else if (axis === "tilt") tilt += 1;
  }
  return pan === 1 && tilt === 1;
};
