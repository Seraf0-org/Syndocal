import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import ts from 'typescript';
import { OPERATOR_OPERATIONS, OPERATOR_SECTIONS, operationNeedsProject } from '../../tools/syndocal-mcp/operator-operations.mjs';
import { runCommand, splitArguments } from '../../tools/syndocal-mcp/cli.mjs';

const read = (name) => readFile(new URL(name, import.meta.url), 'utf8');
const load = async (name) => {
  const { outputText } = ts.transpileModule(await read(`../src/${name}.ts`), { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } });
  const exports = {};
  new Function('require', 'exports', outputText)((dependency) => assert.fail(`${name} must stay free of runtime imports: ${dependency}`), exports);
  return exports;
};
const { AGENT_OPERATOR_OPERATIONS: handlers, executeAgentOperatorOperation, readAgentOperatorState } = await load('agentBridgeOperations');
const { AGENT_OPERATOR_CAPABILITIES, agentDeskPresetGrants } = await load('agentOperatorGrants');

// The native table, the renderer, the grant button and the sidecar name the same operations and risks.
const rust = await read('../src-tauri/src/agent_operator_operations.rs');
const table = [...rust.matchAll(/^    \("([a-z._]+)", OperationRisk::(R\d)\),$/gm)].map(([, name, risk]) => [name, risk]);
const capability = { R1: 'runtime', R2: 'live', R3: 'authored', R4: 'output', R5: 'file' };
assert.equal(table.length, 41);
assert.deepEqual(Object.keys(handlers).sort(), table.map(([name]) => name));
assert.deepEqual(Object.entries(OPERATOR_OPERATIONS).map(([name, { risk }]) => [name, risk]), table);
assert.deepEqual(Object.entries(AGENT_OPERATOR_CAPABILITIES), table.map(([name, risk]) => [name, capability[risk]]));
assert.deepEqual([...rust.match(/STATE_SECTIONS[^=]*= &\[([^\]]*)\]/)[1].matchAll(/"(\w+)"/g)].map((match) => match[1]), OPERATOR_SECTIONS);
for (const [name, handler] of Object.entries(handlers)) {
  const { args } = OPERATOR_OPERATIONS[name];
  for (const key of Object.keys(handler.args)) assert.ok(args.includes(key), `${name} does not document ${key}`);
}
const presets = [...agentDeskPresetGrants('lighting'), ...agentDeskPresetGrants('video')].map((grant) => grant.operation_id);
assert.equal(new Set(presets).size, table.length + 4);
assert.ok(presets.length <= 128, 'both presets must fit one client');

const project = { project_epoch: 3, project_revision: 8, checkpoint_hash: 'a'.repeat(64) };
const layerState = () => ({
  enabled: true, solo: false, opacity: 1, speed: 1, playing: false, position_ms: 0, loop_enabled: false, loop_start_ms: 0, loop_end_ms: 0,
  bpm_sync: {}, cue_points: [{ position_ms: 500, label: '' }], cue_points_ms: [500], transform: { x: 0, y: 0, scale: 1 }, color: { hue: 0 }, fx: { blur: 0 },
});
const port = (name) => ({ name, port_type: 'USB' });
function createDesk() {
  const calls = [];
  const state = {
    lock: null, message: 'Ready', project: { ...project },
    inputs: {
      serialPorts: [port('COM5'), port('COM6')],
      usbDmx: { bindings: [{ universe: 0, identity: { port_name: 'COM5' }, state: 'selected_and_present' }], cables: [], persistenceError: null },
      midiInputs: [{ index: 0, name: 'APC mini mk2' }, { index: 1, name: 'APC mini mk2 Notes' }, { index: 2, name: 'Keys' }],
      midiOutputs: [{ index: 4, name: 'APC mini mk2' }], midiControlConnected: false, midiFeedbackConnected: false, midiMappingCount: 9,
      oscRunning: false, oscBindIp: '0.0.0.0', oscPort: 9000, oscMappingCount: 1,
    },
    deck: { deckA: null, deckB: null, mix: 0, recording: { active: false }, clipRuntime: { layers: [] }, windows: [] },
    snapshot: {
      blackout: false, lighting_master: 1, submasters: [], clock: { bpm: 120 }, cue_lists: [], active_cue_id: null,
      cues: [{ id: 7, cue_list_id: 1, cue_number: '1', label: 'Open' }],
      timeline: { id: 1, label: 'A', playing: false, position_ms: 0, duration_ms: 1000 },
      timeline_bank: [{ id: 1, label: 'A', duration_ms: 1000 }, { id: 2, label: 'B', duration_ms: 2000 }],
      video: {
        blackout: false, master_opacity: 1,
        layers: [1, 2].map((id) => ({ id, label: `Layer ${id}`, blend_mode: 'Normal', state: layerState(), clip_slots: [{ id: 10 + id, media_asset_id: 5 }] })),
        media_assets: [{ id: 5, label: 'Clip', source: { kind: 'File', path: 'C:/private/clip.mp4' } }],
        compositions: [{ id: 1, label: 'Main', layer_ids: [1], output_ids: [3] }],
        outputs: [{ id: 3, label: 'LED', kind: 'Display', enabled: true, composition_id: 1, width: 1920, height: 768, blackout: false, opacity: 1 }],
      },
    },
  };
  const { video } = state.snapshot;
  const layer = (id) => video.layers.find((candidate) => candidate.id === id);
  const desk = {
    project: () => state.project, operatorLock: () => state.lock, message: () => state.message, snapshot: () => state.snapshot,
    inputs: () => state.inputs, videoDesk: () => state.deck, networkRoutes: () => [], usbRows: () => [{ universe: 0, enabled: false }],
    refreshSnapshot: async () => {}, refreshDmx: async () => {}, refreshMidi: async () => {},
    validateUniverses: () => {},
    applyUniverses: async (plan) => { state.inputs.usbDmx.cables = plan.usb.map((row) => ({ universe: row.universe, active: row.enabled })); },
    connectMidiControl: async () => { state.inputs.midiControlConnected = true; }, disconnectMidiControl: async () => { state.inputs.midiControlConnected = false; },
    connectMidiFeedback: async () => { state.inputs.midiFeedbackConnected = true; }, disconnectMidiFeedback: async () => { state.inputs.midiFeedbackConnected = false; },
    startOsc: async () => { state.inputs.oscRunning = true; }, stopOsc: async () => { state.inputs.oscRunning = false; },
    triggerCue: async () => true, releaseCue: async () => true, seekTimeline: async () => true, stopClip: async () => true,
    selectTimeline: async (id, playing) => { Object.assign(state.snapshot.timeline, { id, playing }); },
    assignDeck: (deck, id) => { state.deck[`deck${deck}`] = id; }, launchDeck: async () => true, mixDecks: async () => true,
    createSlot: async () => ({ focus_slot_id: 20 }), assignSlot: async () => ({}), removeSlot: async () => ({}), launchSlot: async () => ({}),
    queueSlot: async () => ({}), cancelQueuedSlot: async () => ({}), seekSlot: async () => ({}), jumpCuePoint: async () => true,
    addCuePoint: async (id, position_ms) => { layer(id).state.cue_points.push({ position_ms, label: '' }); },
    removeCuePoint: async (id, position_ms) => { layer(id).state.cue_points = layer(id).state.cue_points.filter((point) => point.position_ms !== position_ms); },
    setLayerState: async (id, next) => { layer(id).state = next; }, setLayerBlend: async (id, blend) => { layer(id).blend_mode = blend; },
    setLayerLabel: async (id, label) => { layer(id).label = label; },
    moveLayer: async () => { video.layers.reverse(); }, removeLayer: async (id) => { video.layers = video.layers.filter((entry) => entry.id !== id); },
    duplicateLayer: async () => { video.layers.push({ ...layer(1), id: 9 }); }, addGeneratorLayer: async () => { video.layers.push({ ...layer(1), id: 8 }); },
    importMedia: async () => ({ imported: 1, reused: 0, skipped: 0, failed: 0 }), addMediaLayers: async (_kind, paths) => paths.map((_, index) => index + 30),
    addComposition: async (label, layer_ids) => { video.compositions.push({ id: 2, label, layer_ids, output_ids: [] }); },
    removeComposition: async (id) => { video.compositions = video.compositions.filter((entry) => entry.id !== id); },
    setCompositionLayers: async (id, ids) => { video.compositions.find((entry) => entry.id === id).layer_ids = ids; },
    startRecording: async (_id, path) => ({ active: true, path }), stopRecording: async () => ({ active: false, last_error: null }),
  };
  const reads = new Set(['project', 'operatorLock', 'message', 'snapshot', 'inputs', 'videoDesk', 'networkRoutes', 'usbRows', 'refreshSnapshot', 'refreshDmx', 'refreshMidi', 'validateUniverses']);
  for (const [name, action] of Object.entries(desk)) if (!reads.has(name)) desk[name] = (...args) => { calls.push([name, ...args]); return action(...args); };
  return { desk, state, calls };
}
const run = async (operation, args, { setup, expectedProject } = {}) => {
  const fake = createDesk();
  setup?.(fake);
  let started = 0;
  const outcome = await executeAgentOperatorOperation(fake.desk, { operation, args, expectedProject }, () => { started++; })
    .catch((error) => ({ ok: false, thrown: error.message }));
  return { ...fake, outcome, started };
};

// Every operation succeeds with valid arguments, and reports a desk that did nothing as unconfirmed.
const valid = {
  'cue.release': { cueId: 7 }, 'cue.trigger': { cueId: 7 }, 'dmx.apply_universes': { usb: [{ universe: 0, enabled: true, port: 'com5' }] }, 'dmx.refresh': {},
  'midi.control.connect': { input: 'APC mini mk2' }, 'midi.control.disconnect': {}, 'midi.feedback.connect': { output: 4 }, 'midi.feedback.disconnect': {}, 'midi.refresh': {},
  'osc.start': {}, 'osc.stop': {}, 'timeline.seek': { positionMs: 10 }, 'timeline.select': { timelineId: 2, play: true },
  'video.clip.stop': { layerId: 1 }, 'video.composition.add': { label: 'New', layerIds: [2] }, 'video.composition.remove': { compositionId: 1 },
  'video.composition.set_layers': { compositionId: 1, layerIds: [2, 1] }, 'video.cue_point.add': { layerId: 1, positionMs: 900 },
  'video.cue_point.jump': { layerId: 1, index: 0 }, 'video.cue_point.remove': { layerId: 1, positionMs: 500 },
  'video.deck.assign': { deck: 'A', layerId: 2 }, 'video.deck.launch': { deck: 'B' }, 'video.deck.mix': { mix: 0.5 },
  'video.layer.add_generator': { label: 'Red', generator: { Solid: { color: [1, 0, 0, 1] } } }, 'video.layer.duplicate': { layerId: 1 },
  'video.layer.move': { layerId: 1, direction: 'down' }, 'video.layer.remove': { layerId: 1 }, 'video.layer.set_blend': { layerId: 1, blend: 'Add' },
  'video.layer.set_label': { layerId: 1, label: 'Back' }, 'video.layer.set_state': { layerId: 1, state: { opacity: 0.25, transform: { x: 0.5 } } },
  'video.media.add_layers': { kind: 'File', paths: ['C:/a.mp4'] }, 'video.media.import': { paths: ['C:/a.mp4', '/media/b.png'] },
  'video.recording.start': { outputId: 3, path: 'C:/take.mp4' }, 'video.recording.stop': {}, 'video.slot.assign': { layerId: 1, slotId: 11, mediaAssetId: 5 },
  'video.slot.cancel_queue': { layerId: 1 }, 'video.slot.create': { layerId: 1, mediaAssetId: 5 }, 'video.slot.launch': { layerId: 1, slotId: 11 },
  'video.slot.queue': { layerId: 1, slotId: 11 }, 'video.slot.remove': { layerId: 1, slotId: 11 }, 'video.slot.seek': { layerId: 1, positionMs: 5 },
};
assert.deepEqual(Object.keys(valid).sort(), Object.keys(handlers).sort());
const deckB = ({ state }) => { state.deck.deckB = 2; };
for (const [operation, args] of Object.entries(valid)) {
  const good = await run(operation, args, { setup: deckB, expectedProject: project });
  assert.equal(good.outcome.ok, true, `${operation}: ${JSON.stringify(good.outcome)}`);
  assert.equal(good.started, 1);
  assert.deepEqual(good.outcome.project, project);
  assert.equal((await run(operation, { ...args, surprise: 1 }, { setup: deckB })).calls.length, 0, `${operation} must reject unknown arguments`);
  const locked = await run(operation, args, { setup: (fake) => { deckB(fake); fake.state.lock = 'Full'; } });
  assert.match(locked.outcome.thrown, /Full Lock/);
  assert.equal(locked.calls.length + locked.started, 0, `${operation} must not run under Full Lock`);
  const stale = await run(operation, args, { setup: deckB, expectedProject: { ...project, project_revision: 7 } });
  assert.match(stale.outcome.thrown, /project changed/);
  assert.equal(stale.calls.length + stale.started, 0);
  // The desk swallows the action: nothing that has a visible result may claim success.
  if (['dmx.refresh', 'midi.refresh'].includes(operation)) continue;
  const dead = await run(operation, args, {
    setup: (fake) => {
      deckB(fake);
      Object.assign(fake.state.inputs, operation.endsWith('disconnect') ? { midiControlConnected: true, midiFeedbackConnected: true } : {}, operation === 'osc.stop' ? { oscRunning: true } : {});
      fake.state.message = 'Refused by the backend';
      for (const name of Object.keys(fake.desk)) if (/^(apply|connect|disconnect|start|stop|trigger|release|select|seek|assign|launch|mix|create|remove|queue|cancel|add|jump|set|move|duplicate|import)/.test(name)) {
        fake.desk[name] = async () => ['triggerCue', 'releaseCue', 'seekTimeline', 'stopClip', 'launchDeck', 'mixDecks', 'jumpCuePoint'].includes(name) ? false : null;
      }
    },
  });
  assert.equal(dead.outcome.ok, false, `${operation} claimed success although the desk did nothing`);
  assert.equal(dead.outcome.error?.code, 'verification_failed', `${operation}: ${JSON.stringify(dead.outcome)}`);
  assert.match(dead.outcome.error.message, /Refused by the backend/);
}

const refused = async (operation, args, pattern, options) => {
  const { outcome, started, calls } = await run(operation, args, options);
  assert.match(outcome.thrown ?? '', pattern, `${operation} ${JSON.stringify(args)}: ${JSON.stringify(outcome)}`);
  assert.equal(started + calls.length, 0, `${operation} must refuse before acting`);
};
await refused('cue.trigger', { cueId: 99 }, /does not exist/);
await refused('cue.trigger', { cueId: '7' }, /integer/);
await refused('timeline.select', { timelineId: 3 }, /does not exist/);
await refused('midi.control.connect', { input: 'apc' }, /More than one/);
await refused('midi.control.connect', { input: 'missing' }, /No MIDI input/);
await refused('dmx.apply_universes', {}, /Give args/);
await refused('dmx.apply_universes', { usb: [{ universe: 1, enabled: true, port: 'COM9' }] }, /COM9 was not found/);
await refused('dmx.apply_universes', { network: [] }, /invalid plan/, { setup: ({ desk }) => { desk.validateUniverses = () => { throw new Error('invalid plan'); }; } });
await refused('video.layer.set_state', { layerId: 1, state: { transform: { unknown: 1 } } }, /existing number/);
await refused('video.layer.set_state', { layerId: 1, state: { cue_points: [] } }, /not a settable/);
await refused('video.layer.set_state', { layerId: 1, state: { opacity: 2 } }, /0 to 1/);
await refused('video.layer.move', { layerId: 1, direction: 'up' }, /already at that end/);
await refused('video.slot.launch', { layerId: 2, slotId: 11 }, /does not exist on layer 2/);
for (const path of ['relative.mp4', '\\\\server\\share\\b.png', '//server/share/b.png', '/\\server/b.png', '\\\\?\\C:\\b.png']) {
  await refused('video.media.import', { paths: [path] }, /absolute path on a local drive/);
}
await refused('video.recording.start', { outputId: 9, path: 'C:/take.mp4' }, /does not exist/);
await refused('video.deck.launch', { deck: 'A' }, /has no layer/);
await refused('constructor', {}, /Unknown operator operation/);

// A port already bound to the universe is not rebound; a different one is.
const applied = (await run('dmx.apply_universes', { usb: [{ universe: 0, enabled: true, port: 'COM5' }, { universe: 1, enabled: true, port: 'COM6' }] })).calls[0][1];
assert.deepEqual(applied.usb, [{ universe: 0, enabled: true }, { universe: 1, enabled: true, port: port('COM6') }]);
const networkOnly = (await run('dmx.apply_universes', { network: [{ enabled: true, protocol: 'ArtNet', target_ip: '127.0.0.1', port: 6454, universe: 0 }] })).calls[0][1];
assert.deepEqual(networkOnly.usb, [{ universe: 0, enabled: false }], 'an omitted table is kept');
// A partial layer edit keeps every other field.
const edited = (await run('video.layer.set_state', { layerId: 1, state: { opacity: 0.25, transform: { x: 0.5 } } })).calls[0][2];
assert.deepEqual(edited, { ...layerState(), opacity: 0.25, transform: { x: 0.5, y: 0, scale: 1 } });

for (const section of OPERATOR_SECTIONS) {
  const state = await readAgentOperatorState(createDesk().desk, { section });
  assert.equal(state.ok, true);
  assert.deepEqual(state.project, project);
  assert.equal(JSON.stringify(state).includes('private'), false, 'state must not carry media paths');
}
await assert.rejects(readAgentOperatorState(createDesk().desk, { section: 'secrets' }), /Unknown/);

// Command line: edits fetch the project first, a pending answer is looked up and never resent.
const scripted = (...replies) => { const sent = []; return { sent, send: async (...call) => { sent.push(call); return replies.shift() ?? assert.fail('unexpected request'); } }; };
const now = async () => {};
const completed = (result) => ({ status: 'completed', result });
const edit = scripted(completed({ ok: true, project }), { status: 'pending' }, completed({ ok: true }));
assert.equal((await runCommand(['run', 'video.layer.remove', '{"layerId":1}'], edit.send, now)).code, 0);
assert.deepEqual(edit.sent.map(([method]) => method), ['operator.get_state', 'operator.execute', 'request.status']);
assert.deepEqual(edit.sent[1][1], { operation: 'video.layer.remove', args: { layerId: 1 }, expectedProject: project });
assert.equal(edit.sent[2][1].requestId, edit.sent[1][2]);
const live = scripted({ status: 'unknown' }, { status: 'rejected' }, completed({ ok: false }));
assert.equal((await runCommand(['run', 'cue.trigger', '{"cueId":7}'], live.send, now)).code, 1);
assert.deepEqual(live.sent.map(([method]) => method), ['operator.execute', 'request.status', 'request.status']);
assert.equal((await runCommand(['run', 'cue.trigger', '{'], assert.fail)).code, 2);
assert.equal((await runCommand(['run', 'nope'], assert.fail)).code, 2);
assert.equal((await runCommand(['state', 'nope'], assert.fail)).code, 2);
assert.deepEqual(splitArguments(['--principal-id', 'x', 'list'], { SYNDOCAL_PRINCIPAL_ID: 'y', SYNDOCAL_EXECUTABLE: 'C:/s.exe' }),
  { options: ['--principal-id', 'x', '--expected-executable', 'C:/s.exe'], command: ['list'] });
assert.ok(table.every(([name, risk]) => operationNeedsProject(name) === ['R3', 'R4', 'R5'].includes(risk)));
console.log(`Agent operator operations: ${table.length} operations verified.`);
