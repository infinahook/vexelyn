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
  if (message.method === 'Page.javascriptDialogOpening') {
    socket.send(JSON.stringify({ id: ++nextId, method: 'Page.handleJavaScriptDialog', params: { accept: true } }));
  }
  if (message.id && pending.has(message.id)) { pending.get(message.id)(message); pending.delete(message.id); }
};
await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
function call(method, params = {}) {
  const id = ++nextId;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve) => pending.set(id, resolve));
}
await call('Page.enable');
await call('Emulation.setDeviceMetricsOverride', { width: 1400, height: 900, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await call('Runtime.evaluate', { expression: "(async () => { await S.nav('approvals'); return 'ok'; })()", awaitPromise: true, returnByValue: true });
await sleep(1000);
const clicked = await call('Runtime.evaluate', {
  expression: `(() => { const b = [...document.querySelectorAll('button')].find((x) => x.textContent.includes('Approuver')); if (!b) return 'missing'; b.click(); return 'clicked'; })()`,
  returnByValue: true,
});
if (clicked.result?.result?.value !== 'clicked') throw new Error('approve button missing');
await sleep(1800);
const text = await call('Runtime.evaluate', { expression: 'document.body.innerText', returnByValue: true });
if (!String(text.result?.result?.value || '').includes('approuv')) throw new Error('approval result missing');
console.log('CDP_APPROVAL_OK');
socket.close();
