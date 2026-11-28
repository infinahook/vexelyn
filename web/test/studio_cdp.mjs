// Minimal CDP smoke test: no external dependencies, Node >= 22 WebSocket.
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
await new Promise((resolve, reject) => {
  socket.onopen = resolve;
  socket.onerror = reject;
});
function call(method, params = {}) {
  const id = ++nextId;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve) => pending.set(id, resolve));
}
await call('Page.navigate', { url });
await sleep(3000);
let result = await call('Runtime.evaluate', { expression: 'document.body.innerText', returnByValue: true });
let text = result.result?.result?.value || '';
if (!text.includes('VEXELYN')) throw new Error(`Studio shell missing: ${text}`);
await call('Runtime.evaluate', { expression: "(async () => { await S.nav('capabilities'); return 'done'; })()", awaitPromise: true, returnByValue: true });
await sleep(1000);
result = await call('Runtime.evaluate', { expression: 'document.body.innerText', returnByValue: true });
text = result.result?.result?.value || '';
if (!text.includes('Capacités')) throw new Error(`Capabilities page missing: ${text}`);
if (!text.includes('Vérifier')) throw new Error(`verify button missing: ${text}`);
const clicked = await call('Runtime.evaluate', {
  expression: `(() => { const b = [...document.querySelectorAll('button')].find((x) => x.textContent.includes('Vérifier')); if (!b) return 'missing'; b.click(); return 'clicked'; })()`,
  returnByValue: true,
});
if (clicked.result?.result?.value !== 'clicked') throw new Error('verify click failed');
await sleep(2000);
result = await call('Runtime.evaluate', { expression: 'document.body.innerText', returnByValue: true });
text = result.result?.result?.value || '';
if (!text.includes('vérifiée')) throw new Error(`verification result missing: ${text}`);
if (!text.includes('Historique')) throw new Error('history button missing');
const history = await call('Runtime.evaluate', {
  expression: `(() => { const b = [...document.querySelectorAll('button')].find((x) => x.textContent.includes('Historique')); if (!b) return 'missing'; b.click(); return 'clicked'; })()`,
  returnByValue: true,
});
if (history.result?.result?.value !== 'clicked') throw new Error('history click failed');
await sleep(1200);
const modal = await call('Runtime.evaluate', { expression: "!!document.querySelector('#modal-overlay')", returnByValue: true });
if (modal.result?.result?.value !== true) throw new Error('history modal did not open');
console.log('CDP_STUDIO_OK');
socket.close();
