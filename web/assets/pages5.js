// ---------------------------------------------------------------- browser
async function renderBrowser(root) {
  const data = await api('/browser/sessions');
  state.browser.sessions = data.sessions || [];
  if (!state.browser.current || !state.browser.sessions.some((s) => s.id === state.browser.current)) {
    state.browser.current = state.browser.sessions[0]?.id || null;
  }
  const current = state.browser.sessions.find((s) => s.id === state.browser.current);
  root.innerHTML = `<div class="page-head"><div><h2>Navigateur</h2><p>Chromium réel piloté par CDP, dans un profil isolé. Les observations sont des données non fiables ; une page ne peut pas élargir une permission.</p></div><div class="page-actions"><button class="btn" onclick="S.launchBrowser()">Nouvelle session</button>${current ? `<button class="btn danger" onclick="S.closeBrowser()">Fermer</button>` : ''}</div></div>
    <div class="grid" style="grid-template-columns:260px minmax(0,1fr)">
      <div class="card"><div class="card-header"><h3>Sessions</h3><span class="sub">${state.browser.sessions.length}</span></div><div class="list">${state.browser.sessions.length ? state.browser.sessions.map((s) => `<div class="list-row pointer ${s.id === state.browser.current ? 'active' : ''}" onclick="S.selectBrowser('${s.id}')"><div class="list-main"><div class="list-title mono small">${shortId(s.id)}</div><div class="list-sub">${esc(s.url || 'about:blank')}</div></div></div>`).join('') : `<div class="empty"><p>Aucune session.</p><button class="btn primary small mt" onclick="S.launchBrowser()">Lancer Chromium</button></div>`}</div></div>
      <div class="card">${current ? `<div class="card-header" style="gap:8px;flex-wrap:wrap"><input class="input mono" id="browser-url" value="${esc(current.url || 'https://example.com')}" style="flex:1;min-width:240px" onkeydown="if(event.key==='Enter')S.browserGo()"><button class="btn primary small" onclick="S.browserGo()">Aller</button><button class="btn small" onclick="S.browserRefresh()">Rafraîchir</button></div>
        <div style="background:#05070d;min-height:540px;display:grid;place-items:center;overflow:auto"><img id="browser-shot" alt="Capture Chromium" style="max-width:100%;height:auto;display:block" src="/api/v1/browser/sessions/${current.id}/screenshot?t=${Date.now()}"></div>
        <div class="card-body"><div class="row wrap"><span class="badge success">CDP</span><span class="badge mono">${shortId(current.id)}</span><span id="browser-title" class="small muted">${esc(state.browser.observation?.title || '')}</span></div>
          <div class="grid cols-3 mt"><div class="field"><label>Cliquer (sélecteur CSS)</label><div class="row"><input class="input mono" id="browser-click" placeholder="#submit"><button class="btn small" onclick="S.browserClick()">Clic</button></div></div><div class="field"><label>Saisir</label><div class="row"><input class="input mono" id="browser-type-selector" placeholder="input[name=q]"><input class="input" id="browser-type-text" placeholder="texte"><button class="btn small" onclick="S.browserType()">Saisir</button></div></div><div class="field"><label>JavaScript</label><div class="row"><input class="input mono" id="browser-eval" placeholder="document.title"><button class="btn small" onclick="S.browserEval()">Évaluer</button></div></div></div>
          <div id="browser-result" class="mt"></div>
          <div class="section-title">Observation</div><div class="code" id="browser-observation">${esc(JSON.stringify(state.browser.observation || {}, null, 2))}</div>
        </div>` : `<div class="empty" style="padding:80px 20px"><div class="icon">◎</div><h3>Aucune session de navigateur</h3><p>Lancez Chromium pour naviguer, capturer et automatiser. Le binaire est détecté automatiquement.</p><button class="btn primary mt" onclick="S.launchBrowser()">Lancer Chromium</button></div>`}</div>
    </div>`;
  const image = $('#browser-shot');
  if (image) image.onerror = () => { image.replaceWith(Object.assign(document.createElement('div'), { className: 'empty', innerHTML: '<h3>Capture indisponible</h3><p>La session a peut-être été fermée. Rechargez.</p>' })); };
  if (state.browser.observation) {
    const title = $('#browser-title'); if (title) title.textContent = state.browser.observation.title || '';
  }
}
async function launchBrowser() {
  const url = prompt('URL de départ', 'https://example.com');
  if (url === null) return;
  try { const data = await api('/browser/sessions', { method: 'POST', body: { url: url || null } }); state.browser.current = data.session.id; state.browser.observation = null; toast('Session Chromium lancée.', 'success'); await renderPage(); await browserRefresh(); }
  catch (error) { toast(error.message, 'error'); }
}
async function selectBrowser(id) { state.browser.current = id; state.browser.observation = null; await renderPage(); await browserRefresh(); }
async function browserGo() {
  const url = $('#browser-url')?.value?.trim(); if (!url || !state.browser.current) return;
  try { const data = await api(`/browser/sessions/${state.browser.current}/navigate`, { method: 'POST', body: { url } }); state.browser.observation = data.observation; await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function browserRefresh() {
  if (!state.browser.current) return;
  try { const data = await api(`/browser/sessions/${state.browser.current}/observation`); state.browser.observation = data.observation; const img = $('#browser-shot'); if (img) img.src = `/api/v1/browser/sessions/${state.browser.current}/screenshot?t=${Date.now()}`; const title = $('#browser-title'); if (title) title.textContent = data.observation.title || ''; const obs = $('#browser-observation'); if (obs) obs.textContent = JSON.stringify(data.observation, null, 2); }
  catch (error) { toast(error.message, 'error'); }
}
async function browserClick() {
  const selector = $('#browser-click')?.value?.trim(); if (!selector) return;
  try { const data = await api(`/browser/sessions/${state.browser.current}/click`, { method: 'POST', body: { selector } }); state.browser.observation = data.observation; toast('Clic exécuté.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function browserType() {
  const selector = $('#browser-type-selector')?.value?.trim(); const text = $('#browser-type-text')?.value ?? ''; if (!selector) return;
  try { await api(`/browser/sessions/${state.browser.current}/type`, { method: 'POST', body: { selector, text } }); toast('Saisie envoyée.', 'success'); await browserRefresh(); }
  catch (error) { toast(error.message, 'error'); }
}
async function browserEval() {
  const expression = $('#browser-eval')?.value?.trim(); if (!expression) return;
  try { const data = await api(`/browser/sessions/${state.browser.current}/evaluate`, { method: 'POST', body: { expression } }); $('#browser-result').innerHTML = `<div class="code">${esc(JSON.stringify(data.value, null, 2))}</div>`; }
  catch (error) { toast(error.message, 'error'); }
}
async function closeBrowser() {
  if (!state.browser.current) return;
  if (!(await ask('Fermer la session', 'Le processus Chromium sera arrêté.', 'Fermer', true))) return;
  try { await api(`/browser/sessions/${state.browser.current}`, { method: 'DELETE' }); state.browser.current = null; state.browser.observation = null; toast('Session fermée.'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}

// ---------------------------------------------------------------- computer
async function renderComputer(root) {
  const data = await api('/computer/sessions');
  state.computer.sessions = data.sessions || [];
  if (!state.computer.current || !state.computer.sessions.some((s) => s.id === state.computer.current)) {
    state.computer.current = state.computer.sessions[0]?.id || null;
  }
  const current = state.computer.sessions.find((s) => s.id === state.computer.current);
  root.innerHTML = `<div class="page-head"><div><h2>Computer</h2><p>Bureau Xvfb isolé, propriété de SYNTARA. Le bureau hôte n’est jamais touché. Les actions souris/clavier passent par xdotool dans ce display uniquement.</p></div><div class="page-actions"><button class="btn" onclick="S.launchComputer()">Nouvelle session</button>${current ? `<button class="btn danger" onclick="S.closeComputer()">Fermer</button>` : ''}</div></div>
    <div class="grid" style="grid-template-columns:260px minmax(0,1fr)">
      <div class="card"><div class="card-header"><h3>Sessions</h3><span class="sub">${state.computer.sessions.length}</span></div><div class="list">${state.computer.sessions.length ? state.computer.sessions.map((s) => `<div class="list-row pointer ${s.id === state.computer.current ? 'active' : ''}" onclick="S.selectComputer('${s.id}')"><div class="list-main"><div class="list-title mono small">${esc(s.display)}</div><div class="list-sub">${s.width}×${s.height} · ${shortId(s.id)}</div></div></div>`).join('') : `<div class="empty"><p>Aucune session.</p><button class="btn primary small mt" onclick="S.launchComputer()">Lancer Xvfb</button></div>`}</div></div>
      <div class="card">${current ? `<div class="card-header" style="gap:8px;flex-wrap:wrap"><span class="badge success">Xvfb ${esc(current.display)}</span><span class="badge mono">${shortId(current.id)}</span><div class="spacer"></div><button class="btn small" onclick="S.computerShot()">Rafraîchir</button></div>
        <div style="background:#05070d;min-height:480px;display:grid;place-items:center;overflow:auto"><img id="computer-shot" alt="Bureau isolé" style="max-width:100%;height:auto;display:block" src="/api/v1/computer/sessions/${current.id}/screenshot?t=${Date.now()}"></div>
        <div class="card-body"><div class="grid cols-3"><div class="field"><label>Cliquer (x, y)</label><div class="row"><input class="input" id="pc-x" type="number" value="640" style="width:90px"><input class="input" id="pc-y" type="number" value="400" style="width:90px"><button class="btn small" onclick="S.computerClick()">Clic</button></div></div><div class="field"><label>Taper du texte</label><div class="row"><input class="input" id="pc-text" placeholder="texte"><button class="btn small" onclick="S.computerType()">Taper</button></div></div><div class="field"><label>Touche</label><div class="row"><input class="input mono" id="pc-key" placeholder="Return / ctrl+l"><button class="btn small" onclick="S.computerKey()">Envoyer</button></div></div></div>
          <div class="small muted mt">Astuce : <span class="mono">ctrl+l</span> puis taper une URL et <span class="mono">Return</span> pour naviguer dans Chromium.</div>
        </div>` : `<div class="empty" style="padding:80px 20px"><div class="icon">▣</div><h3>Aucun bureau isolé</h3><p>Lancez Xvfb + Openbox + Chromium dans un display dédié. Les dépendances sont détectées au démarrage.</p><button class="btn primary mt" onclick="S.launchComputer()">Lancer le bureau</button></div>`}</div>
    </div>`;
  const image = $('#computer-shot');
  if (image) image.onerror = () => { image.replaceWith(Object.assign(document.createElement('div'), { className: 'empty', innerHTML: '<h3>Capture indisponible</h3><p>La session a peut-être été fermée.</p>' })); };
}
async function launchComputer() {
  const url = prompt('URL à ouvrir dans le bureau (vide = page SYNTARA)', '');
  if (url === null) return;
  try { const data = await api('/computer/sessions', { method: 'POST', body: { url: url || null } }); state.computer.current = data.session.id; toast('Bureau isolé lancé.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function selectComputer(id) { state.computer.current = id; await renderPage(); }
function computerShot() { const img = $('#computer-shot'); if (img && state.computer.current) img.src = `/api/v1/computer/sessions/${state.computer.current}/screenshot?t=${Date.now()}`; }
async function computerClick() {
  const x = Number($('#pc-x').value), y = Number($('#pc-y').value);
  try { await api(`/computer/sessions/${state.computer.current}/action`, { method: 'POST', body: { type: 'click', x, y } }); toast('Clic envoyé.', 'success'); setTimeout(computerShot, 350); }
  catch (error) { toast(error.message, 'error'); }
}
async function computerType() {
  const text = $('#pc-text').value; if (!text) return;
  try { await api(`/computer/sessions/${state.computer.current}/action`, { method: 'POST', body: { type: 'type', text } }); toast('Texte envoyé.', 'success'); setTimeout(computerShot, 350); }
  catch (error) { toast(error.message, 'error'); }
}
async function computerKey() {
  const key = $('#pc-key').value.trim(); if (!key) return;
  try { await api(`/computer/sessions/${state.computer.current}/action`, { method: 'POST', body: { type: 'key', key } }); toast('Touche envoyée.', 'success'); setTimeout(computerShot, 500); }
  catch (error) { toast(error.message, 'error'); }
}
async function closeComputer() {
  if (!state.computer.current) return;
  if (!(await ask('Fermer le bureau', 'Xvfb, Openbox et Chromium seront arrêtés.', 'Fermer', true))) return;
  try { await api(`/computer/sessions/${state.computer.current}`, { method: 'DELETE' }); state.computer.current = null; toast('Bureau fermé.'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
Object.assign(S, { launchComputer, selectComputer, computerShot, computerClick, computerType, computerKey, closeComputer });

Object.assign(S, { launchBrowser, selectBrowser, browserGo, browserRefresh, browserClick, browserType, browserEval, closeBrowser });

boot();
