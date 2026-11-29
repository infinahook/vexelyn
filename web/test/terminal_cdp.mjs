// CDP terminal regression: real PTY, xterm buffer, Unicode, ANSI, resize,
// detach/reattach replay, session close, process cleanup and the agent dock.
import fs from 'node:fs';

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
  if (message.id && pending.has(message.id)) {
    pending.get(message.id)(message);
    pending.delete(message.id);
  }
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
const active = `state.term.sessions.find((session) => session.id === state.term.activeId)`;
async function buffer() {
  return evaluate(`(() => { const t = ${active}?.term; if (!t) return ''; const b = t.buffer.active; const lines = []; for (let i = 0; i < b.length; i++) { const line = b.getLine(i); if (line) lines.push(line.translateToString(true)); } return lines.join('\\n').trimEnd(); })()`);
}
async function waitForText(text, timeout = 6000) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    const value = await buffer();
    if (value.includes(text)) return value;
    await sleep(120);
  }
  throw new Error(`timeout waiting for ${JSON.stringify(text)}; buffer=${(await buffer()).slice(-1200)}`);
}
async function send(data) {
  await evaluate(`termSendInput(${active}, ${JSON.stringify(data)})`);
}

await call('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await evaluate("(async () => { await S.nav('terminal'); return 'ok'; })()", true);
await sleep(2200);

const ready = await evaluate(`(() => {
  const pane = document.querySelector('.term-pane:not(.hidden)');
  const host = pane?.querySelector('[data-role="host"]');
  const term = ${active}?.term;
  const hostRect = host?.getBoundingClientRect();
  const screenRect = pane?.querySelector('.xterm-screen')?.getBoundingClientRect();
  return {
    term: Boolean(term), host: Boolean(host), status: document.querySelector('#term-status')?.textContent || '',
    cols: term?.cols || 0, rows: term?.rows || 0,
    dims: pane?.querySelector('[data-role="dims"]')?.textContent || '',
    hostW: Math.round(hostRect?.width || 0), hostH: Math.round(hostRect?.height || 0),
    screenW: Math.round(screenRect?.width || 0), screenH: Math.round(screenRect?.height || 0),
    workspaceBottom: Math.round(document.querySelector('#term-workspace')?.getBoundingClientRect().bottom || 0),
    viewport: window.innerHeight,
  };
})()`);
if (!ready.term || !ready.host) throw new Error('xterm did not initialize: ' + JSON.stringify(ready));
if (ready.cols < 20 || ready.rows < 5) throw new Error('terminal dimensions not fitted: ' + JSON.stringify(ready));
if (!ready.dims.includes('×')) throw new Error('dimensions are not reported: ' + JSON.stringify(ready));
if (ready.screenW > ready.hostW + 2) throw new Error('screen wider than its host: ' + JSON.stringify(ready));
if (ready.screenH > ready.hostH + 2) throw new Error('screen taller than its host: ' + JSON.stringify(ready));
if (ready.workspaceBottom > ready.viewport + 2) throw new Error('terminal overflows the viewport: ' + JSON.stringify(ready));
await waitForText('$');

await send("echo VEXELYN_TERMINAL_OK\n");
await waitForText('VEXELYN_TERMINAL_OK');

await send("echo 'UNICODE_✓_Ü'\n");
await waitForText('UNICODE_✓_Ü');

await send("printf '\\033[31mANSI_RED\\033[0m\\n'\n");
await waitForText('ANSI_RED');

await send("printf 'LINE_1\\nLINE_2\\n'\n");
await waitForText('LINE_2');

// The PTY must agree with the xterm grid (no stale dimensions).
const reported = await evaluate(`(() => { const t = ${active}?.term; return { cols: t.cols, rows: t.rows }; })()`);
await send('tput cols; tput lines\n');
await waitForText(String(reported.cols));
await waitForText(String(reported.rows));

await send('sleep 20\n');
await sleep(250);
await send('\x03');
await waitForText('$');

const beforeResize = await evaluate(`(() => { const t = ${active}?.term; return { cols: t.cols, rows: t.rows }; })()`);
await call('Emulation.setDeviceMetricsOverride', { width: 980, height: 740, deviceScaleFactor: 1, mobile: false });
await sleep(1200);
const afterResize = await evaluate(`(() => { const t = ${active}?.term; return { cols: t.cols, rows: t.rows }; })()`);
if (afterResize.cols === beforeResize.cols && afterResize.rows === beforeResize.rows) {
  throw new Error('terminal did not resize: ' + JSON.stringify({ beforeResize, afterResize }));
}
await send("echo RESIZE_OK\n");
await waitForText('RESIZE_OK');

// Detach and reattach: the server-side PTY and its ring buffer survive.
await evaluate('S.termReconnect()');
await sleep(900);
await waitForText('RESIZE_OK');
await send("echo RECONNECT_OK\n");
await waitForText('RECONNECT_OK');

// Leave the page and come back: the session is still alive with its buffer.
await evaluate("(async () => { await S.nav('dashboard'); return 'ok'; })()", true);
await sleep(600);
await evaluate("(async () => { await S.nav('terminal'); return 'ok'; })()", true);
await sleep(2600);
await waitForText('RECONNECT_OK');

await evaluate(`S.termClose(${active}.id)`);
await sleep(400);
const remaining = await evaluate('state.term.sessions.length');
if (remaining < 1) throw new Error('no session left after close');
await evaluate('S.termNew()');
await sleep(900);
await waitForText('$');
await send("echo NEW_SESSION_OK\n");
await waitForText('NEW_SESSION_OK');

await send("sleep 60 & echo CHILD_PID:$!\n");
let match = null;
for (let i = 0; i < 50 && !match; i++) {
  await sleep(120);
  match = [...(await buffer()).matchAll(/CHILD_PID:(\d+)/g)].pop() || null;
}
if (!match) throw new Error('background child pid not found: ' + (await buffer()).slice(-800));
const childPid = Number(match[1]);
await evaluate(`S.termClose(${active}.id)`);
await sleep(1500);
if (fs.existsSync(`/proc/${childPid}`)) throw new Error(`orphan terminal child ${childPid} still alive`);
await evaluate('S.termNew()');
await sleep(900);
await waitForText('$');
await send("echo CLEANUP_OK\n");
await waitForText('CLEANUP_OK');

const live = await evaluate(`(() => { const s = ${active}; return { connected: s?.status, sessions: state.term.sessions.length }; })()`);
if (live.connected !== 'connected') throw new Error('terminal not connected at end: ' + JSON.stringify(live));

// Agent dock: explicit empty state, no fabricated activity.
await evaluate("S.termSetDock('agents')");
await sleep(500);
const dock = await evaluate(`(() => ({ visible: !document.querySelector('#term-dock')?.classList.contains('collapsed'), text: document.querySelector('#term-dock-body')?.innerText || '', mission: document.querySelector('#term-dock-body')?.innerHTML.includes('Mission') }))()`);
if (!dock.visible) throw new Error('agent dock did not open');
if (!dock.mission) throw new Error('mission follow section missing: ' + dock.text.slice(0, 300));
if (!dock.text.includes('Aucun agent en cours') && !dock.text.includes('Exécutions persistées')) {
  throw new Error('agent dock empty state missing: ' + dock.text.slice(0, 400));
}

console.log('CDP_TERMINAL_OK');
socket.close();
