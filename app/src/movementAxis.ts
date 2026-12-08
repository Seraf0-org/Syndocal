/**
 * Renderer mirror of `protocol::move_reference_axis`. Words are split at
 * non-ASCII-alphanumeric characters and lower-to-upper CamelCase boundaries,
 * then ASCII-lowercased. Pan/Tilt use substring matching over the joined words
 * so aliases (`Head 2 Pan`, `Model A Pan`) stay axes; Tilt takes precedence.
 * A control naming both axes (`PanTiltSpeed`) or containing a word that ends in
 * a modifier (`PanMode`, `Pan Time`, `TiltRotate`) is never a position axis.
 */
export type MovementAxis = "pan" | "tilt";

const MOVE_MODIFIER_SUFFIXES = ["speed", "time", "mode", "rotate", "rotation"];

const movementWords = (attribute: string) => {
  const words: string[] = [];
  let current = "";
  let previousLowercase = false;
  for (const character of attribute) {
    if (!/^[A-Za-z0-9]$/.test(character)) {
      if (current) words.push(current);
      current = "";
      previousLowercase = false;
      continue;
    }
    const uppercase = character >= "A" && character <= "Z";
    if (previousLowercase && uppercase) {
      words.push(current);
      current = "";
    }
    previousLowercase = character >= "a" && character <= "z";
    current += uppercase ? character.toLowerCase() : character;
  }
  if (current) words.push(current);
  return words;
};

export const movementAxis = (attribute: string): MovementAxis | null => {
  const words = movementWords(attribute);
  const joined = words.join("");
  const tilt = joined.includes("tilt");
  const pan = joined.includes("pan");
  const modifier = words.some((word) => MOVE_MODIFIER_SUFFIXES.some((suffix) => word.endsWith(suffix)));
  if ((pan && tilt) || modifier) return null;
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
