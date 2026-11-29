// CDP smoke test for the Studio "Écosystème" page: real data, real actions.
const port = process.argv[2];
const url = process.argv[3];
const appId = process.argv[4];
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
const fail = (error) => {
  console.error(error);
  try { socket.close(); } catch {}
  process.exit(1);
};
process.on('uncaughtException', fail);
process.on('unhandledRejection', fail);
function call(method, params = {}) {
  const id = ++nextId;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => {
    pending.set(id, resolve);
    setTimeout(() => {
      if (pending.delete(id)) reject(new Error(`CDP timeout: ${method}`));
    }, 12000);
  });
}
await call('Emulation.setDeviceMetricsOverride', { width: 1400, height: 1000, deviceScaleFactor: 1, mobile: false });
await call('Page.navigate', { url });
await sleep(2500);
await call('Runtime.evaluate', { expression: "(async () => { await S.nav('ecosystem'); return 'ok'; })()", awaitPromise: true, returnByValue: true });
await sleep(1800);
const layout = await call('Runtime.evaluate', { expression: `(() => {
  const tabs = document.querySelector('.tabs')?.getBoundingClientRect();
  const stats = document.querySelector('.grid.stats')?.getBoundingClientRect();
  const builder = document.querySelector('#builder-docs')?.getBoundingClientRect();
  const card = document.querySelector('.card.pad');
  const cardPadding = card ? getComputedStyle(card).paddingLeft : null;
  const unpadded = [...document.querySelectorAll('#page-content .card:not(.stat)')]
    .filter((node) => getComputedStyle(node).paddingLeft === '0px')
    .map((node) => node.querySelector('h3')?.textContent?.trim() || node.className);
  return JSON.stringify({ tabsTop: tabs?.top, statsTop: stats?.top, builderWidth: builder?.width, cardPadding, unpadded });
})()`, returnByValue: true });
const box = JSON.parse(layout.result?.result?.value || '{}');
if (!(box.tabsTop < box.statsTop)) throw new Error('tabs must be above the statistics: ' + JSON.stringify(box));
if (box.cardPadding !== '18px') throw new Error('cards must have inner padding: ' + JSON.stringify(box));
if (box.unpadded && box.unpadded.length) throw new Error('cards missing inner padding: ' + JSON.stringify(box.unpadded));
if (box.builderWidth !== undefined && !(box.builderWidth > 260)) {
  throw new Error('builder textarea too narrow: ' + JSON.stringify(box));
}
const textResult = await call('Runtime.evaluate', { expression: "document.body.innerText", returnByValue: true });
const text = textResult.result?.result?.value || '';
for (const needle of ['Écosystème', 'Applications enregistrées', 'Diagnostics de l’écosystème', 'Découvrir', 'App Builder (IA)', 'CDP app']) {
  if (!text.includes(needle)) throw new Error(`ecosystem page missing « ${needle} »: ${text.slice(0, 1200)}`);
}
if (text.includes('undefined') || text.includes('NaN')) throw new Error('ecosystem page shows undefined/NaN');

await call('Runtime.evaluate', { expression: `(async () => { await S.testApp(${JSON.stringify(appId)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
await sleep(1500);
let state = await call('Runtime.evaluate', { expression: "document.body.innerText", returnByValue: true });
if (!state.result?.result?.value.includes('connected')) throw new Error('connection test did not update the page');

await call('Runtime.evaluate', { expression: `(async () => { await S.verifyApp(${JSON.stringify(appId)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
await sleep(1500);
state = await call('Runtime.evaluate', { expression: "document.body.innerText", returnByValue: true });
if (!state.result?.result?.value.includes('integration_tested')) throw new Error('verification level not shown after verify');

for (const [tab, heading] of [['accounts', 'Comptes'], ['websocket', 'WebSocket'], ['ssh', 'SSH'], ['security', 'Security Center'], ['runtime', 'Runtime Monitor'], ['certification', 'Certification']]) {
  console.log('tab', tab);
  await call('Runtime.evaluate', { expression: `(async () => { await S.switchEcosystemTab(${JSON.stringify(tab)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
  await sleep(900);
  const tabText = await call('Runtime.evaluate', { expression: "document.getElementById('ecosystem-tab')?.innerText || ''", returnByValue: true });
  const rendered = tabText.result?.result?.value || '';
  if (!rendered.includes(heading)) {
    const diag = await call('Runtime.evaluate', { expression: "JSON.stringify({fn: typeof S.switchEcosystemTab, exists: !!document.getElementById('ecosystem-tab'), body: document.body.innerText.slice(0, 500)})", returnByValue: true });
    throw new Error(`tab ${tab} missing heading ${heading}: rendered=${JSON.stringify(rendered.slice(0, 200))} diag=${diag.result?.result?.value}`);
  }
  if (rendered.includes('undefined') || rendered.includes('NaN')) throw new Error(`tab ${tab} shows undefined/NaN`);
}

for (const route of ['marketplace', 'connectors', 'plugins', 'mcp', 'assistant']) {
  console.log('route', route);
  await call('Runtime.evaluate', { expression: `(async () => { await S.nav(${JSON.stringify(route)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
  await sleep(1000);
  const page = await call('Runtime.evaluate', { expression: "document.getElementById('page-content')?.innerText || document.body.innerText", returnByValue: true });
  const text = page.result?.result?.value || '';
  if (text.includes('Impossible de charger la page')) throw new Error(`route ${route} failed: ${text.slice(0, 300)}`);
  if (text.trim().length < 20) throw new Error(`route ${route} rendered empty`);
  if (route === 'assistant') {
    const metrics = await call('Runtime.evaluate', { expression: "JSON.stringify({ pageScroll: document.scrollingElement.scrollHeight, viewport: window.innerHeight, logOverflow: getComputedStyle(document.querySelector('.chat-log') || document.body).overflowY, shell: !!document.querySelector('.assistant-shell') })", returnByValue: true });
    const m = JSON.parse(metrics.result?.result?.value || '{}');
    if (!m.shell) throw new Error('assistant shell missing: ' + JSON.stringify(m));
    if (!(m.pageScroll <= m.viewport + 2)) throw new Error('assistant page must not scroll: ' + JSON.stringify(m));
    if (m.logOverflow !== 'auto') throw new Error('chat log must be the scrolling area: ' + JSON.stringify(m));
    const follow = await call('Runtime.evaluate', { expression: `(() => {
      const log = document.querySelector('#chat-log');
      log.innerHTML = Array.from({ length: 80 }, (_, i) => '<div style="height:40px">ligne ' + i + '</div>').join('');
      return new Promise((resolve) => setTimeout(() => resolve(JSON.stringify({
        observer: !!window.__vexChatObserver,
        bottom: log.scrollHeight - log.scrollTop - log.clientHeight < 6,
        follow: window.state?.chat?.follow !== false,
      })), 400));
    })()`, awaitPromise: true, returnByValue: true });
    const f = JSON.parse(follow.result?.result?.value || '{}');
    if (!f.observer) throw new Error('chat follow observer missing: ' + JSON.stringify(f));
    if (!f.bottom) throw new Error('chat does not follow new content: ' + JSON.stringify(f));
  }
}

const caps = await call('Runtime.evaluate', { expression: `(async () => (await api('/ecosystem/apps/${appId}/capabilities')))()`, awaitPromise: true, returnByValue: true });
const payload = caps.result?.result?.value;
if (!payload || !payload.connected) throw new Error('capabilities endpoint not connected from Studio context');
console.log('ECOSYSTEM_CDP_OK');
socket.close();
await sleep(200);
process.exit(0);
