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
await call('Emulation.setDeviceMetricsOverride', { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await call('Runtime.evaluate', { expression: "(async () => { await S.nav('assistant'); return 'ok'; })()", awaitPromise: true, returnByValue: true });
await sleep(1200);
const result = await call('Runtime.evaluate', {
  expression: `(() => { const select = document.querySelector('#chat-mode'); return JSON.stringify({ exists: !!select, options: select ? [...select.options].map((o) => o.value) : [] }); })()`,
  returnByValue: true,
});
const value = JSON.parse(result.result?.result?.value || '{}');
const expected = ['auto', 'direct', 'web', 'research', 'documents', 'analysis', 'agent', 'mission'];
if (!value.exists || expected.some((mode) => !value.options.includes(mode))) {
  throw new Error('chat modes missing: ' + JSON.stringify(value));
}
console.log('CDP_CHAT_MODES_OK');
socket.close();
