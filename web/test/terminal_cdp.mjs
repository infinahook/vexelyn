// CDP terminal regression: real PTY, xterm buffer, Unicode, ANSI, resize, reconnect.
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
async function buffer() {
  return evaluate(`(() => { const t = state.term.term; if (!t) return ''; const b = t.buffer.active; const lines = []; for (let i = 0; i < b.length; i++) { const line = b.getLine(i); if (line) lines.push(line.translateToString(true)); } return lines.join('\\n').trimEnd(); })()`);
}
async function waitForText(text, timeout = 5000) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    const value = await buffer();
    if (value.includes(text)) return value;
    await sleep(120);
  }
  throw new Error(`timeout waiting for ${JSON.stringify(text)}; buffer=${(await buffer()).slice(-1200)}`);
}
async function send(data) {
  await evaluate(`termSend(${JSON.stringify(data)})`);
}
await call('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await evaluate("(async () => { await S.nav('terminal'); return 'ok'; })()", true);
await sleep(1800);
const ready = await evaluate(`(() => ({ term: !!state.term.term, host: !!document.querySelector('#terminal-host'), status: document.querySelector('#term-status')?.textContent || '', cols: state.term.term?.cols || 0, rows: state.term.term?.rows || 0 }))()`);
if (!ready.term || !ready.host) throw new Error('xterm did not initialize: ' + JSON.stringify(ready));
if (ready.cols < 20 || ready.rows < 5) throw new Error('terminal dimensions not fitted: ' + JSON.stringify(ready));
await waitForText('$');

await send("echo VEXELYN_TERMINAL_OK\n");
await waitForText('VEXELYN_TERMINAL_OK');

await send("echo 'UNICODE_✓_Ü'\n");
await waitForText('UNICODE_✓_Ü');

await send("printf '\\033[31mANSI_RED\\033[0m\\n'\n");
await waitForText('ANSI_RED');

await send("printf 'LINE_1\\nLINE_2\\n'\n");
await waitForText('LINE_2');

await send('sleep 20\n');
await sleep(250);
await send('\x03');
await waitForText('$');

const beforeResize = await evaluate('({ cols: state.term.term.cols, rows: state.term.term.rows })');
await call('Emulation.setDeviceMetricsOverride', { width: 980, height: 740, deviceScaleFactor: 1, mobile: false });
await sleep(900);
const afterResize = await evaluate('({ cols: state.term.term.cols, rows: state.term.term.rows })');
if (afterResize.cols === beforeResize.cols && afterResize.rows === beforeResize.rows) {
  throw new Error('terminal did not resize: ' + JSON.stringify({ beforeResize, afterResize }));
}
await send("echo RESIZE_OK\n");
await waitForText('RESIZE_OK');

await evaluate('S.termReconnect()');
await sleep(700);
await waitForText('$');
await send("echo RECONNECT_OK\n");
await waitForText('RECONNECT_OK');

await evaluate('S.termClose()');
await sleep(300);
const closed = await evaluate("document.querySelector('#term-status')?.textContent");
if (!String(closed).includes('terminée')) throw new Error('close status missing: ' + closed);
await evaluate('S.termNew()');
await sleep(700);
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
await evaluate('S.termClose()');
await sleep(1200);
if (fs.existsSync(`/proc/${childPid}`)) throw new Error(`orphan terminal child ${childPid} still alive`);
await evaluate('S.termNew()');
await sleep(700);
await waitForText('$');
await send("echo CLEANUP_OK\n");
await waitForText('CLEANUP_OK');

const live = await evaluate('({ connected: state.term.connected, status: state.term.status, tools: state.term.executions.length })');
if (!live.connected) throw new Error('terminal not connected at end: ' + JSON.stringify(live));
await evaluate("S.termTab('activity')");
await sleep(500);
const activity = await evaluate(`(() => ({ visible: !document.querySelector('#terminal-activity-panel')?.hidden, list: document.querySelector('#terminal-executions')?.innerText || '', empty: document.querySelector('#terminal-live')?.innerText || '' }))()`);
if (!activity.visible) throw new Error('activity panel did not open');
if (!activity.empty.includes('Aucun agent en cours') && !activity.empty.includes('Aucun événement')) throw new Error('activity empty state missing: ' + activity.empty);
if (!activity.list.includes('En attente') && !activity.list.includes('Sans prompt')) throw new Error('execution list did not render: ' + activity.list);
console.log('CDP_TERMINAL_OK');
socket.close();
