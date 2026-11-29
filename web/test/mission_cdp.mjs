const port = process.argv[2];
const url = process.argv[3];
const missionId = process.argv[4];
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
await call('Runtime.evaluate', { expression: "(async () => { await S.nav('missions'); return 'ok'; })()", awaitPromise: true, returnByValue: true });
await sleep(1000);
await call('Runtime.evaluate', { expression: `(async () => { await S.openMission(${JSON.stringify(missionId)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
await sleep(1000);
const result = await call('Runtime.evaluate', { expression: "document.body.innerText", returnByValue: true });
const text = result.result?.result?.value || '';
if (!text.includes('Gather evidence') || !text.includes('Synthesize') || !text.includes('dépendances')) {
  throw new Error('mission graph missing: ' + text.slice(0, 1000));
}
const reviewButton = await call('Runtime.evaluate', { expression: "JSON.stringify([...document.querySelectorAll('#modal-overlay button')].map((node) => node.textContent.trim()))", returnByValue: true });
const buttons = JSON.parse(reviewButton.result?.result?.value || '[]');
if (!buttons.includes('Intelligence')) throw new Error('intelligence button missing in the mission view: ' + JSON.stringify(buttons));
await call('Runtime.evaluate', { expression: `(async () => { await S.openMissionIntelligence(${JSON.stringify(missionId)}); return 'ok'; })()`, awaitPromise: true, returnByValue: true });
await sleep(1500);
const intelResult = await call('Runtime.evaluate', { expression: "JSON.stringify({ fn: typeof S.openMissionIntelligence, sections: [...document.querySelectorAll('#modal-overlay .section-title')].map((node) => node.textContent), content: (document.getElementById('modal-overlay')?.textContent || '').slice(0, 4000) })", returnByValue: true });
const intel = JSON.parse(intelResult.result?.result?.value || '{}');
if (intel.fn !== 'function') throw new Error('S.openMissionIntelligence is not exposed');
const sectionTitles = intel.sections || [];
for (const needle of ['Spécification de l’objectif', 'Versions de plan', 'Vérifications et preuves', 'Timeline']) {
  if (!sectionTitles.some((title) => String(title).includes(needle))) {
    throw new Error('intelligence panel missing section ' + needle + ': ' + JSON.stringify(sectionTitles));
  }
}
const content = String(intel.content || '');
if (!content.includes('Capacités requises')) throw new Error('specification content missing: ' + content.slice(0, 500));
if (!content.includes('autonomie')) throw new Error('specification autonomy missing: ' + content.slice(0, 500));
const hasPlan = content.includes('Sélection d’agents');
const hasEmptyPlan = content.includes('Aucune version de plan persistée');
if (!hasPlan && !hasEmptyPlan) throw new Error('plan section rendered neither selection nor explicit empty state: ' + content.slice(0, 800));
if (content.includes('Vérifications et preuves') === false) throw new Error('verification section missing');
console.log('CDP_MISSION_OK');
socket.close();
