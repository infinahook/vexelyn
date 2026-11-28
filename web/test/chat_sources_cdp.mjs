const port = process.argv[2];
const url = process.argv[3];
const conversationId = process.argv[4];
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
await call('Runtime.evaluate', { expression: `(async () => { await S.openConversation(${JSON.stringify(conversationId)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
await sleep(1500);
const collapsed = await call('Runtime.evaluate', {
  expression: `(() => { const details = document.querySelector('#chat-log .msg-sources'); return JSON.stringify({ present: !!details, open: details?.open === true }); })()`,
  returnByValue: true,
});
const before = JSON.parse(collapsed.result?.result?.value || '{}');
if (!before.present || before.open) throw new Error('sources are not collapsed by default: ' + JSON.stringify(before));
await call('Runtime.evaluate', { expression: `document.querySelector('#chat-log .msg-sources summary').click()`, returnByValue: true });
await sleep(250);
const result = await call('Runtime.evaluate', {
  expression: `(() => { const log = document.querySelector('#chat-log'); const link = log?.querySelector('a[href="https://example.com/source"]'); return JSON.stringify({ text: log?.innerText || '', link: !!link }); })()`,
  returnByValue: true,
});
const value = JSON.parse(result.result?.result?.value || '{}');
if (!value.text.includes('Source title') || !value.link) {
  throw new Error('source rendering missing after expansion: ' + JSON.stringify(value));
}
console.log('CDP_SOURCES_OK');
socket.close();
