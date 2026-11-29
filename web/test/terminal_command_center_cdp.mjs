// CDP command center: tabs, split panes, palette, system monitor, history and
// the terminal assistant. Everything asserted here comes from real endpoints.
const port = process.argv[2];
const url = process.argv[3];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page = targets.find((target) => target.type === 'page');
if (!page) throw new Error('no Chromium page target');
const socket = new WebSocket(page.webSocketDebuggerUrl);
let nextId = 0;
const pending = new Map();
socket.onmessage = (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) { pending.get(message.id)(message); pending.delete(message.id); }
};
await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
function call(method, params = {}) {
  const id = ++nextId;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve) => pending.set(id, resolve));
}
async function evaluate(expression, awaitPromise = false) {
  const result = await call('Runtime.evaluate', { expression, awaitPromise, returnByValue: true });
  if (result.result?.exceptionDetails) throw new Error(JSON.stringify(result.result.exceptionDetails));
  return result.result?.result?.value;
}
async function key(key, code, windowsVirtualKeyCode, modifiers) {
  await call('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code, windowsVirtualKeyCode, modifiers });
  await call('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode, modifiers });
}
async function activeBuffer() {
  return evaluate(`(() => { const t = state.term.sessions.find((s) => s.id === state.term.activeId)?.term; if (!t) return ''; const b = t.buffer.active; const out = []; for (let i = 0; i < b.length; i++) { const line = b.getLine(i); if (line) out.push(line.translateToString(true)); } return out.join('\\n'); })()`);
}
async function typeInActive(text) {
  const session = `state.term.sessions.find((s) => s.id === state.term.activeId)`;
  await evaluate(`${session}?.term?.focus()`);
  await evaluate(`termSendInput(${session}, ${JSON.stringify(text)})`);
}
async function waitFor(text, timeout = 6000) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if ((await activeBuffer()).includes(text)) return;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${JSON.stringify(text)}`);
}

await call('Emulation.setDeviceMetricsOverride', { width: 1500, height: 950, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2600);
await evaluate("(async () => { await S.nav('terminal'); return 'ok'; })()", true);
await sleep(2400);

// --- multi-session tabs
let counts = await evaluate("({ sessions: state.term.sessions.length, tabs: document.querySelectorAll('.term-tab').length })");
if (counts.sessions < 1 || counts.tabs < 1) throw new Error('no terminal session: ' + JSON.stringify(counts));
await evaluate('S.termNew()');
await sleep(1600);
counts = await evaluate("({ sessions: state.term.sessions.length, tabs: document.querySelectorAll('.term-tab').length, panes: document.querySelectorAll('.term-pane').length })");
if (counts.sessions < 2 || counts.tabs < 2) throw new Error('new tab did not create a session: ' + JSON.stringify(counts));
await typeInActive('echo TAB_TWO_OK\n');
await waitFor('TAB_TWO_OK');

// --- split panes
await evaluate("S.termToggleSplit('row')");
await sleep(1800);
const split = await evaluate(`(() => {
  const panes = [...document.querySelectorAll('.term-pane:not(.hidden)')].map((pane) => {
    const session = state.term.sessions.find((item) => item.id === pane.dataset.session);
    return { session: pane.dataset.session, hostW: Math.round(pane.querySelector('[data-role="host"]').getBoundingClientRect().width), cols: session?.term?.cols || 0, rows: session?.term?.rows || 0, status: session?.status };
  });
  return { panes, splitId: state.term.splitId, handle: Boolean(document.querySelector('.term-split-handle')) };
})()`);
if (split.panes.length !== 2) throw new Error('split did not show two panes: ' + JSON.stringify(split));
if (!split.handle) throw new Error('split handle missing');
for (const pane of split.panes) {
  if (pane.cols < 20 || pane.rows < 5) throw new Error('split pane not fitted: ' + JSON.stringify(pane));
  if (pane.status !== 'connected') throw new Error('split pane not attached: ' + JSON.stringify(pane));
}
await typeInActive('echo SPLIT_OK\n');
await waitFor('SPLIT_OK');

// --- command palette (Ctrl+Shift+K works inside xterm)
await evaluate(`state.term.sessions.find((s) => s.id === state.term.activeId)?.term?.focus()`);
await key('K', 'KeyK', 75, 10);
await sleep(500);
const palette = await evaluate("({ open: Boolean(document.getElementById('term-palette')), rows: document.querySelectorAll('.term-palette-row').length })");
if (!palette.open || palette.rows < 10) throw new Error('palette did not open: ' + JSON.stringify(palette));
await key('Escape', 'Escape', 27, 0);
await sleep(300);
if (await evaluate("Boolean(document.getElementById('term-palette'))")) throw new Error('palette did not close');

// --- system monitor with real data
await evaluate("S.termSetDock('system')");
await sleep(2200);
const system = await evaluate(`(() => ({
  error: document.querySelector('#term-dock-body .term-error')?.textContent || '',
  cpu: document.querySelector('#term-dock-body')?.innerText || '',
  blocks: document.querySelectorAll('#term-dock-body .term-sys-block').length,
}))()`);
if (system.error) throw new Error('system monitor failed: ' + system.error);
if (system.blocks < 5) throw new Error('system monitor incomplete: ' + JSON.stringify(system));
if (!/\d+[\.,]\d+\s*%/.test(system.cpu)) throw new Error('no real CPU percentage: ' + system.cpu.slice(0, 300));
if (!system.cpu.includes('charge')) throw new Error('no real load average: ' + system.cpu.slice(0, 300));

// --- history + persisted commands
await evaluate("S.termSetDock('history')");
await sleep(1800);
await typeInActive('echo HISTORY_MARKER_77\n');
await waitFor('HISTORY_MARKER_77');
await evaluate('S.termHistoryRefresh()');
await sleep(1500);
await evaluate("document.querySelector('#term-history-search').value = 'HISTORY_MARKER'; document.querySelector('#term-history-search').dispatchEvent(new Event('input'))");
await sleep(1200);
const history = await evaluate(`(() => ({
  sessions: document.querySelectorAll('#term-history-list .term-history-row').length,
  commands: document.querySelector('#term-history-commands')?.innerText || '',
}))()`);
if (history.sessions < 1) throw new Error('history sessions missing');
if (!history.commands.includes('HISTORY_MARKER_77')) throw new Error('typed command not persisted: ' + history.commands.slice(0, 300));

// --- assistant: deterministic risk analysis through the real endpoint
await evaluate("S.termSetDock('assistant')");
await sleep(700);
await evaluate(`S.termAssistantMode('explain')`);
await sleep(300);
await evaluate(`S.termAssistantField('command', 'rm -rf /'); S.termAssistantClearContext(); S.termAssistantField('command', 'rm -rf /')`);
await sleep(200);
await evaluate('S.termAssistantAnalyze()');
await sleep(1800);
const risk = await evaluate("document.querySelector('#term-dock-body .term-risk')?.innerText || ''");
if (!risk.toLowerCase().includes('critical')) throw new Error('risk analysis missing critical level: ' + risk.slice(0, 300));

// --- mission launcher: wired to the real planner, explicit failure without a provider
await evaluate("S.termSetDock('agents')");
await sleep(600);
await evaluate(`(() => { const objective = document.querySelector('#term-mission-objective'); if (objective) objective.value = 'Inspecte le projet de démonstration'; S.termMissionLaunch(); })()`);
await sleep(1500);
const launch = await evaluate(`(() => {
  const result = document.querySelector('#term-mission-launch-result')?.innerText || '';
  const toast = document.querySelector('#toasts')?.innerText || '';
  return { result, toast };
})()`);
if (!launch.result && !launch.toast) throw new Error('mission launcher produced no feedback: ' + JSON.stringify(launch));
if (!/agent|provider|erreur|error|planifiée|planifi/i.test(launch.result + launch.toast)) {
  throw new Error('mission launcher feedback is not explicit: ' + JSON.stringify(launch));
}

// --- mission follow renders a real mission created through the API
const missionId = await evaluate(`(async () => {
  const created = await fetch('/api/v1/missions', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'CDP mission suivi', objective: 'vérifier le rendu du suivi de mission', mode: 'balanced', agent_ids: [], plan: false }) }).then((response) => response.json());
  return created?.mission?.id || '';
})()`, true);
if (!missionId) throw new Error('could not create a draft mission for the follow view');
await evaluate(`(async () => { state.term.missionId = '${missionId}'; await S.termMissionRefresh(); return 'ok'; })()`, true);
await sleep(600);
const follow = await evaluate("document.querySelector('#term-mission')?.innerText || ''");
if (!follow.includes('CDP mission suivi')) throw new Error('mission follow did not render the real mission: ' + follow.slice(0, 300));
if (!follow.includes('Aucune tâche planifiée')) throw new Error('mission follow empty tasks state missing: ' + follow.slice(0, 300));

// --- artifacts panel: explicit empty state, no invented entries
await evaluate("S.termSetDock('artifacts')");
await sleep(1200);
const artifacts = await evaluate("document.querySelector('#term-dock-body')?.innerText || ''");
if (!artifacts.includes('Aucun artefact')) throw new Error('artifacts empty state missing: ' + artifacts.slice(0, 300));

// --- workflow created from the typed commands of the active session
await evaluate("S.termSetDock('dev')");
await sleep(500);
await evaluate(`(() => { const input = document.querySelector('#term-workflow-name'); if (input) input.value = 'CDP workflow'; S.termCreateWorkflowFromShell(); })()`);
await sleep(2000);
const workflow = await evaluate(`(async () => {
  const result = document.querySelector('#term-workflow-result')?.innerText || '';
  const data = await fetch('/api/v1/workflows').then((response) => response.json());
  const created = (data.workflows || []).find((item) => item.name === 'CDP workflow');
  return { result, found: Boolean(created), nodes: created?.nodes?.map((node) => node.kind) || [] };
})()`, true);
if (!workflow.found) throw new Error('workflow was not persisted: ' + JSON.stringify(workflow));
if (!workflow.nodes.includes('shell_command')) throw new Error('workflow has no shell_command node: ' + JSON.stringify(workflow));

console.log('CDP_COMMAND_CENTER_OK');
socket.close();
