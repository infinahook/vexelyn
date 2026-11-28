// CDP agent activity console: persisted execution + separation from user PTY.
const port = process.argv[2];
const url = process.argv[3];
const shellAgentId = process.argv[4];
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
  return result.result?.result?.value;
}
await call('Emulation.setDeviceMetricsOverride', { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await evaluate("(async () => { await S.nav('terminal'); return 'ok'; })()", true);
await sleep(1600);
await evaluate("S.termTab('activity')");
await sleep(800);
const value = await evaluate(`(() => {
  const list = document.querySelector('#terminal-executions')?.innerText || '';
  const detail = document.querySelector('#terminal-execution-detail')?.innerText || '';
  const t = state.term.term;
  const b = t?.buffer.active;
  let terminal = '';
  if (b) { const lines = []; for (let i = 0; i < b.length; i++) { const line = b.getLine(i); if (line) lines.push(line.translateToString(true)); } terminal = lines.join('\\n'); }
  return { list, detail, terminal, connected: state.term.connected };
})()`);
if (!value.list.includes('time')) throw new Error('execution not listed: ' + JSON.stringify(value));
if (!value.detail.includes('time.now') || !value.detail.includes('completed') || !value.detail.includes('utc')) {
  throw new Error('execution detail missing real tool output: ' + JSON.stringify(value));
}
if (value.terminal.includes('time.now') || value.terminal.includes('time please')) {
  throw new Error('agent command leaked into user PTY: ' + JSON.stringify(value.terminal));
}
if (!shellAgentId) throw new Error('shell agent id missing');
const run = await evaluate(`fetch('/api/v1/agents/${shellAgentId}/run', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ prompt: 'live shell check' }) }).then((r) => r.json())`, true);
if (run.status !== 'waiting_approval') throw new Error('shell run did not wait for approval: ' + JSON.stringify(run));
await sleep(700);
const live = await evaluate("document.querySelector('#terminal-live')?.innerText || ''");
if (!live.includes('shell.exec')) throw new Error('live tool event missing from activity console: ' + live);
if (!live.includes('Activity agent') && !live.includes('Shell agent')) throw new Error('live agent label missing: ' + live);
console.log('CDP_TERMINAL_ACTIVITY_OK');
socket.close();
