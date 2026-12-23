#!/usr/bin/env node
// One-shot command line for the desk operations in operator-operations.mjs.
import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { OPERATOR_OPERATIONS, OPERATOR_SECTIONS, operationNeedsProject } from './operator-operations.mjs';
import { nativeRequest, parseOptions } from './server.mjs';

const USAGE = `Usage: node cli.mjs [connection options] <command>

  list                         every desk operation and its arguments
  state <${OPERATOR_SECTIONS.join('|')}>  read ids, devices and current state
  run <operation> [json]       perform one operation, e.g. run cue.trigger '{"cueId":12}'
  status <requestId>           read an earlier request

Connection options are the ones server.mjs takes; each may come from the
environment instead: SYNDOCAL_EXECUTABLE, SYNDOCAL_DESCRIPTOR,
SYNDOCAL_PRINCIPAL_ID, SYNDOCAL_PRINCIPAL_INCARNATION, SYNDOCAL_CREDENTIAL_FILE.
Exit codes: 0 done, 1 refused or not confirmed, 2 usage, 3 still unknown.
`;
const ENVIRONMENT = {
  '--expected-executable': 'SYNDOCAL_EXECUTABLE',
  '--descriptor': 'SYNDOCAL_DESCRIPTOR',
  '--principal-id': 'SYNDOCAL_PRINCIPAL_ID',
  '--principal-incarnation': 'SYNDOCAL_PRINCIPAL_INCARNATION',
  '--credential-file': 'SYNDOCAL_CREDENTIAL_FILE',
};

export function splitArguments(argv, env = process.env) {
  const options = [];
  let index = 0;
  while (Object.hasOwn(ENVIRONMENT, argv[index] ?? '')) { options.push(argv[index], argv[index + 1] ?? ''); index += 2; }
  for (const [flag, name] of Object.entries(ENVIRONMENT)) if (!options.includes(flag) && env[name]) options.push(flag, env[name]);
  return { options, command: argv.slice(index) };
}

/** Follow one request to its end. A lost answer is looked up, never sent again. */
export async function settle(send, method, params, requestId, mutation, wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms)), deadlineMs = 60_000) {
  let response = await send(method, params, requestId, mutation);
  for (let waited = 0; ['pending', 'unknown'].includes(response.status) && waited < deadlineMs; waited += 250) {
    await wait(250);
    const next = await send('request.status', { requestId }, randomUUID(), false);
    // A failed lookup says nothing about the request itself.
    if (next.status !== 'rejected') response = next;
  }
  return response;
}

export async function runCommand(command, send, wait) {
  const [verb, name, json, ...rest] = command;
  if (verb === 'list' && command.length === 1) return { code: 0, output: OPERATOR_OPERATIONS };
  if (verb === 'state' && command.length === 2 && OPERATOR_SECTIONS.includes(name)) {
    return finish(await settle(send, 'operator.get_state', { section: name }, randomUUID(), false, wait));
  }
  if (verb === 'status' && command.length === 2) return finish(await send('request.status', { requestId: name }, randomUUID(), false));
  if (verb !== 'run' || rest.length || !Object.hasOwn(OPERATOR_OPERATIONS, name ?? '')) return { code: 2, output: USAGE };
  let args;
  try { args = JSON.parse(json ?? '{}'); } catch { return { code: 2, output: 'The arguments are not valid JSON.' }; }
  if (args === null || typeof args !== 'object' || Array.isArray(args)) return { code: 2, output: 'The arguments must be a JSON object.' };
  const params = { operation: name, args };
  if (operationNeedsProject(name)) {
    // Bind the edit to the show loaded right now; a swap in between is refused.
    const state = await settle(send, 'operator.get_state', { section: 'lighting' }, randomUUID(), false, wait);
    if (state.status !== 'completed' || state.result?.ok !== true) return finish(state);
    params.expectedProject = state.result.project;
  }
  return finish(await settle(send, 'operator.execute', params, randomUUID(), true, wait));
}

const finish = (response) => ({
  code: response.status === 'completed' ? (response.result?.ok === true ? 0 : 1) : response.status === 'rejected' ? 1 : 3,
  output: response,
});

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const { options, command } = splitArguments(process.argv.slice(2));
  let send = null;
  try {
    const parsed = parseOptions(options);
    if (parsed.httpPort === undefined) send = (method, params, requestId, mutation) => nativeRequest(parsed, method, params, requestId, mutation);
  } catch { /* `list` works without a connection. */ }
  const { code, output } = !send && command[0] !== 'list' ? { code: 2, output: USAGE } : await runCommand(command, send);
  (code === 2 ? process.stderr : process.stdout).write(typeof output === 'string' ? `${output}\n` : `${JSON.stringify(output, null, 2)}\n`);
  process.exitCode = code;
}
