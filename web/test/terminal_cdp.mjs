// CDP terminal regression: clear-screen and alternate-screen escape handling.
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
await call('Emulation.setDeviceMetricsOverride', { width: 1200, height: 900, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await call('Runtime.evaluate', { expression: "(async () => { await S.nav('terminal'); return 'ok'; })()", awaitPromise: true, returnByValue: true });
await sleep(1500);
const evalSend = (data) => call('Runtime.evaluate', { expression: `termSend(${JSON.stringify(data)})`, returnByValue: true });
await evalSend("printf 'AAA\\nBBB\\n'\n");
await sleep(500);
await evalSend("printf '\\033[2J'\n");
await sleep(500);
await evalSend("echo CLEARED\n");
await sleep(1000);
const state = await call('Runtime.evaluate', {
  expression: `JSON.stringify({ lines: state.term.lines, current: state.term.current })`,
  returnByValue: true,
});
const value = state.result?.result?.value || '';
if (value.includes('AAA') || value.includes('BBB')) throw new Error('clear-screen did not reset buffer: ' + value);
if (!value.includes('$ ')) throw new Error('shell prompt missing after clear: ' + value);
console.log('CDP_TERMINAL_OK');
socket.close();
