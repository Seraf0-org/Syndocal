import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import ts from 'typescript';
// Mirrors the vectors in crates/protocol/src/lib.rs `movement_modifiers_are_not_pan_or_tilt_axes`.
const source = readFileSync(resolve(import.meta.dirname, '../src/movementAxis.ts'), 'utf8');
const module = {exports: {}};
new Function('module', 'exports', ts.transpileModule(source, {compilerOptions: {module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022}}).outputText)(module, module.exports);
const {movementAxis, hasSinglePanTiltPair} = module.exports;
const vectors = [
  ['Pan', 'pan'], ['Tilt', 'tilt'], ['Head 2 Pan', 'pan'], ['Generic: Tilt Fine', 'tilt'],
  ['PanTiltSpeed', null], ['Generic: PanTiltSpeed', null], ['PanMode', null], ['TiltRotate', null],
  ['Pan Time', null], ['PANMODE', null], ['Pan/Tilt Speed', null], ['Model A Pan', 'pan'],
  ['Generic: Model A Pan', 'pan'], ['Timer Pan', 'pan'], ['Pan Fine', 'pan'], ['PositionMSpeed', null],
  ['Pan\u0130ME', 'pan'], ['Dimmer', null],
];
for (const [attribute, axis] of vectors) assert.equal(movementAxis(attribute), axis, attribute);
const mover = ['Pan', 'Tilt', 'Color1', 'Gobo1', 'Shutter1', 'Dimmer', 'Generic: PanTiltSpeed'].map((attribute) => ({attribute}));
assert.equal(hasSinglePanTiltPair(mover), true);
assert.equal(hasSinglePanTiltPair([{attribute: 'Pan'}, {attribute: 'Tilt'}, {attribute: 'Pan 2'}]), false);
console.log(`movement axis: ${vectors.length} Rust-parity vectors and PanTiltSpeed mover pairing passed`);
