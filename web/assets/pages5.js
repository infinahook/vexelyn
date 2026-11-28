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
  state.computer.modes = data.modes || {};
  if (!state.computer.current || !state.computer.sessions.some((s) => s.id === state.computer.current)) {
    state.computer.current = state.computer.sessions[0]?.id || null;
  }
  const current = state.computer.sessions.find((s) => s.id === state.computer.current);
  root.innerHTML = `<div class="page-head"><div><h2>Computer</h2><p>Bureau Xvfb isolé, propriété de SYNTARA. Le bureau hôte n’est jamais touché. Chromium peut être lancé sous bubblewrap (container) ; les actions passent par xdotool dans ce display uniquement.</p></div><div class="page-actions"><button class="btn" onclick="S.openComputerLaunch()">Nouvelle session</button>${current ? `<button class="btn danger" onclick="S.closeComputer()">Fermer</button>` : ''}</div></div>
    <div class="grid" style="grid-template-columns:260px minmax(0,1fr)">
      <div class="card"><div class="card-header"><h3>Sessions</h3><span class="sub">${state.computer.sessions.length}</span></div><div class="list">${state.computer.sessions.length ? state.computer.sessions.map((s) => `<div class="list-row pointer ${s.id === state.computer.current ? 'active' : ''}" onclick="S.selectComputer('${s.id}')"><div class="list-main"><div class="list-title mono small">${esc(s.display)}</div><div class="list-sub">${s.width}×${s.height} · ${shortId(s.id)}</div></div></div>`).join('') : `<div class="empty"><p>Aucune session.</p><button class="btn primary small mt" onclick="S.openComputerLaunch()">Lancer Xvfb</button></div>`}</div></div>
      <div class="card">${current ? `<div class="card-header" style="gap:8px;flex-wrap:wrap"><span class="badge success">Xvfb ${esc(current.display)}</span><span class="badge mono">${shortId(current.id)}</span><div class="spacer"></div><button class="btn small" onclick="S.computerShot()">Rafraîchir</button></div>
        <div style="background:#05070d;min-height:480px;display:grid;place-items:center;overflow:auto"><img id="computer-shot" alt="Bureau isolé" style="max-width:100%;height:auto;display:block" src="/api/v1/computer/sessions/${current.id}/screenshot?t=${Date.now()}"></div>
        <div class="card-body"><div class="grid cols-3"><div class="field"><label>Cliquer (x, y)</label><div class="row"><input class="input" id="pc-x" type="number" value="640" style="width:90px"><input class="input" id="pc-y" type="number" value="400" style="width:90px"><button class="btn small" onclick="S.computerClick()">Clic</button></div></div><div class="field"><label>Taper du texte</label><div class="row"><input class="input" id="pc-text" placeholder="texte"><button class="btn small" onclick="S.computerType()">Taper</button></div></div><div class="field"><label>Touche</label><div class="row"><input class="input mono" id="pc-key" placeholder="Return / ctrl+l"><button class="btn small" onclick="S.computerKey()">Envoyer</button></div></div></div>
          <div class="small muted mt">Astuce : <span class="mono">ctrl+l</span> puis taper une URL et <span class="mono">Return</span> pour naviguer dans Chromium.</div>
        </div>` : `<div class="empty" style="padding:80px 20px"><div class="icon">▣</div><h3>Aucun bureau isolé</h3><p>Lancez Xvfb + Openbox + Chromium dans un display dédié. Les dépendances sont détectées au démarrage.</p><button class="btn primary mt" onclick="S.openComputerLaunch()">Lancer le bureau</button></div>`}</div>
    </div>`;
  const image = $('#computer-shot');
  if (image) image.onerror = () => { image.replaceWith(Object.assign(document.createElement('div'), { className: 'empty', innerHTML: '<h3>Capture indisponible</h3><p>La session a peut-être été fermée.</p>' })); };
}
function openComputerLaunch() {
  const host = state.computer.modes?.host;
  const remote = state.computer.modes?.remote;
  openModal({ title: 'Nouvelle session Computer', body: `<div class="field"><label>URL (vide = page SYNTARA)</label><input class="input mono" id="computer-url" placeholder="https://example.com"></div><div class="field"><label>Mode</label><select class="select" id="computer-mode"><option value="local">Local Xvfb</option><option value="container">Container bubblewrap</option>${host ? '<option value="host">Host — DISPLAY actuel</option>' : ''}${remote ? '<option value="remote">Remote SSH</option>' : ''}</select></div><div class="small muted">Host contrôle le bureau réel si activé ; Remote exige computer.remote_host/remote_user et une clé SSH sans mot de passe.</div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.launchComputer()">Lancer</button>` });
}
async function launchComputer() {
  const url = $('#computer-url').value.trim();
  const mode = $('#computer-mode').value;
  try { const data = await api('/computer/sessions', { method: 'POST', body: { url: url || null, mode } }); state.computer.current = data.session.id; closeModal(); toast('Bureau lancé.', 'success'); await renderPage(); }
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


// ---------------------------------------------------------------- MCP
async function renderMcp(root) {
  const data = await api('/mcp/servers');
  state.mcp.servers = data.servers || [];
  root.innerHTML = `<div class="page-head"><div><h2>MCP</h2><p>Serveurs MCP locaux ou HTTP. Chaque outil découvert est une capacité externe non fiable ; les appels d’agents passent par le PolicyEngine.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openMcpModal()">Ajouter un serveur</button></div></div>
    <div class="grid cols-2">${state.mcp.servers.length ? state.mcp.servers.map((s) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(s.name)}</div><div class="spacer"></div>${badge(s.status === 'connected' ? 'active' : s.status === 'error' ? 'failed' : 'paused', s.status === 'connected' ? 'success' : s.status === 'error' ? 'danger' : 'warning')}</div><div class="small muted mono mt">${esc(s.transport)} · ${esc(s.command || s.endpoint || '')}</div>${s.last_error ? `<div class="small" style="color:var(--danger);margin-top:6px">${esc(s.last_error)}</div>` : ''}<div class="row wrap mt">${s.tools.length ? s.tools.map((t) => `<span class="badge violet mono">${esc(t.name)}</span>`).join('') : '<span class="small muted">Aucun outil découvert.</span>'}</div><div class="row mt">${s.status === 'connected' ? `<button class="btn small" onclick="S.disconnectMcp('${s.id}')">Déconnecter</button>` : `<button class="btn primary small" onclick="S.connectMcp('${s.id}')">Connecter</button>`}<button class="btn small" onclick="S.openMcpCall('${s.id}')" ${s.status === 'connected' ? '' : 'disabled'}>Appeler un outil</button><div class="spacer"></div><button class="btn danger small" onclick="S.deleteMcp('${s.id}')">Suppr.</button></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">⌘</div><h3>Aucun serveur MCP</h3><p>Déclarez un serveur stdio ou HTTP, puis connectez-le explicitement. Aucun serveur n’est lancé automatiquement.</p></div></div>`}</div>
    <div class="card mt"><div class="card-header"><h3>Outils agents</h3></div><div class="card-body"><div class="row wrap"><span class="badge mono">mcp.list</span><span class="badge mono">mcp.call</span><span class="small muted">Risque lecture / communication externe. Approbation en mode balanced.</span></div></div></div>`;
}
function openMcpModal() {
  openModal({ title: 'Ajouter un serveur MCP', body: `<div class="field"><label>Nom</label><input class="input" id="mcp-name" placeholder="Mon serveur"></div><div class="form-grid"><div class="field"><label>Transport</label><select class="select" id="mcp-transport"><option value="stdio">stdio</option><option value="http">http</option></select></div><div class="field"><label>Command (stdio)</label><input class="input mono" id="mcp-command" placeholder="python3"></div><div class="field"><label>Args (JSON array)</label><input class="input mono" id="mcp-args" value="[]" placeholder="[&quot;server.py&quot;]"></div><div class="field"><label>Endpoint (http)</label><input class="input mono" id="mcp-endpoint" placeholder="https://…/mcp"></div></div><div class="field"><label>Env (KEY=vault://id, une par ligne)</label><textarea class="textarea mono" id="mcp-env" placeholder="API_KEY=vault://..."></textarea></div><div class="small muted">Aucun serveur n’est lancé avant l’action « Connecter ». Les valeurs d’environnement ne sont jamais renvoyées par l’API.</div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createMcp()">Ajouter</button>` });
}
async function createMcp() {
  let args = []; let env = {};
  try { args = JSON.parse($('#mcp-args').value || '[]'); } catch { return toast('Args JSON invalide.', 'error'); }
  for (const line of ($('#mcp-env').value || '').split('\n')) {
    const idx = line.indexOf('='); if (idx > 0) env[line.slice(0, idx).trim()] = line.slice(idx + 1).trim();
  }
  const body = { name: $('#mcp-name').value.trim(), transport: $('#mcp-transport').value, command: $('#mcp-command').value.trim() || null, args, endpoint: $('#mcp-endpoint').value.trim() || null, env, enabled: true };
  if (!body.name) return toast('Nom requis.', 'error');
  try { await api('/mcp/servers', { method: 'POST', body }); closeModal(); toast('Serveur MCP ajouté.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function connectMcp(id) { try { await api(`/mcp/servers/${id}/connect`, { method: 'POST', body: {} }); toast('Serveur connecté.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); await renderPage(); } }
async function disconnectMcp(id) { try { await api(`/mcp/servers/${id}/disconnect`, { method: 'POST', body: {} }); toast('Serveur déconnecté.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function deleteMcp(id) { if (!(await ask('Supprimer le serveur MCP', 'Le processus sera arrêté et la configuration supprimée.', 'Supprimer', true))) return; await api(`/mcp/servers/${id}`, { method: 'DELETE' }); toast('Serveur supprimé.'); await renderPage(); }
async function openMcpCall(id) {
  const server = state.mcp.servers.find((s) => s.id === id);
  openModal({ title: `Appeler ${server?.name || 'MCP'}`, body: `<div class="field"><label>Outil</label><select class="select" id="mcp-tool">${(server?.tools || []).map((t) => `<option value="${esc(t.name)}">${esc(t.name)} — ${esc(t.description)}</option>`).join('')}</select></div><div class="field"><label>Arguments JSON</label><textarea class="textarea mono" id="mcp-args-call" style="min-height:140px">{}</textarea></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.callMcp('${id}')">Appeler</button>` });
}
async function callMcp(id) {
  let args = {}; try { args = JSON.parse($('#mcp-args-call').value || '{}'); } catch { return toast('Arguments JSON invalides.', 'error'); }
  try { const result = await api(`/mcp/servers/${id}/call`, { method: 'POST', body: { tool: $('#mcp-tool').value, arguments: args } }); openModal({ title: 'Résultat MCP', body: `<div class="small muted">Données externes non fiables.</div><div class="code mt">${esc(JSON.stringify(result.result, null, 2))}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>` }); }
  catch (error) { toast(error.message, 'error'); }
}
Object.assign(S, { openComputerLaunch, launchComputer, openMcpModal, createMcp, connectMcp, disconnectMcp, deleteMcp, openMcpCall, callMcp });


// ---------------------------------------------------------------- connectors
async function renderConnectors(root) {
  const data = await api('/connectors');
  state.connectors.items = data.connectors || [];
  root.innerHTML = `<div class="page-head"><div><h2>Connecteurs</h2><p>Connecteurs HTTP explicites. Les credentials sont des références Vault ; les réponses sont des données externes non fiables. Les flux OAuth interactifs ne sont pas encore livrés.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openConnectorModal()">Ajouter un connecteur</button></div></div>
    <div class="grid cols-2">${state.connectors.items.length ? state.connectors.items.map((c) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(c.name)}</div><div class="spacer"></div>${badge(c.status === 'ready' ? 'active' : c.status === 'error' ? 'failed' : 'paused', c.status === 'ready' ? 'success' : c.status === 'error' ? 'danger' : 'warning')}</div><div class="small muted mono mt">${esc(c.kind)} · ${esc(c.base_url)}</div>${c.last_error ? `<div class="small" style="color:var(--danger);margin-top:6px">${esc(c.last_error)}</div>` : ''}<div class="row wrap mt"><span class="badge ${c.auth_configured ? 'success' : ''}">${c.oauth_connected ? 'OAuth connecté' : c.auth_configured ? 'auth Vault' : 'sans auth'}</span>${c.oauth_configured ? `<span class="badge violet">OAuth PKCE</span>` : ''}${c.header_keys.map((k) => `<span class="badge mono">${esc(k)}</span>`).join('')}</div><div class="row mt"><button class="btn small" onclick="S.connectorTest('${c.id}')">Tester</button><button class="btn primary small" onclick="S.openConnectorRequest('${c.id}')">Requête</button>${c.oauth_configured && !c.oauth_connected ? `<button class="btn violet small" onclick="S.startConnectorOAuth('${c.id}')">Connecter OAuth</button>` : ''}<div class="spacer"></div><button class="btn danger small" onclick="S.deleteConnector('${c.id}')">Suppr.</button></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">⌁</div><h3>Aucun connecteur</h3><p>Configurez une API HTTP, GitHub, GitLab, Slack ou Notion avec une référence Vault.</p></div></div>`}</div>`;
}
function openConnectorModal() {
  openModal({ title: 'Ajouter un connecteur', body: `<div class="form-grid"><div class="field"><label>Nom</label><input class="input" id="conn-name" placeholder="GitHub personnel"></div><div class="field"><label>Type</label><select class="select" id="conn-kind"><option value="generic_http">HTTP générique</option><option value="github">GitHub</option><option value="gitlab">GitLab</option><option value="slack">Slack</option><option value="notion">Notion</option><option value="gmail">Gmail</option><option value="calendar">Calendar</option><option value="webhook">Webhook</option></select></div><div class="field full"><label>Base URL</label><input class="input mono" id="conn-url" placeholder="https://api.github.com"></div><div class="field"><label>Auth (vault://id)</label><input class="input mono" id="conn-auth" placeholder="vault://..."></div><div class="field"><label>Headers (KEY=value, une par ligne)</label><textarea class="textarea mono" id="conn-headers" placeholder="X-Custom=value"></textarea></div><div class="field full"><label>OAuth — Authorization URL</label><input class="input mono" id="conn-oauth-auth" placeholder="https://github.com/login/oauth/authorize"></div><div class="field"><label>OAuth — Token URL</label><input class="input mono" id="conn-oauth-token" placeholder="https://github.com/login/oauth/access_token"></div><div class="field"><label>OAuth — Client ID</label><input class="input mono" id="conn-oauth-client"></div><div class="field"><label>OAuth — Client secret (vault://id)</label><input class="input mono" id="conn-oauth-secret"></div><div class="field"><label>OAuth — Scopes</label><input class="input" id="conn-oauth-scopes" placeholder="repo read:user"></div><div class="field full"><label>OAuth — Redirect URI</label><input class="input mono" id="conn-oauth-redirect" value="http://127.0.0.1:8787/api/v1/oauth/callback"></div></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createConnector()">Ajouter</button>` });
}
async function createConnector() {
  const headers = {};
  for (const line of ($('#conn-headers').value || '').split('\n')) { const i = line.indexOf('='); if (i > 0) headers[line.slice(0, i).trim()] = line.slice(i + 1).trim(); }
  const body = { name: $('#conn-name').value.trim(), kind: $('#conn-kind').value, base_url: $('#conn-url').value.trim(), auth_ref: $('#conn-auth').value.trim() || null, headers, enabled: true };
  const oauthAuth = $('#conn-oauth-auth')?.value?.trim();
  const oauthToken = $('#conn-oauth-token')?.value?.trim();
  const oauthClient = $('#conn-oauth-client')?.value?.trim();
  if (oauthAuth || oauthToken || oauthClient) {
    body.oauth = { authorization_url: oauthAuth, token_url: oauthToken, client_id: oauthClient, client_secret_ref: $('#conn-oauth-secret').value.trim() || null, scopes: $('#conn-oauth-scopes').value.split(/\s+/).filter(Boolean), redirect_uri: $('#conn-oauth-redirect').value.trim() };
  }
  if (!body.name) return toast('Nom requis.', 'error');
  try { await api('/connectors', { method: 'POST', body }); closeModal(); toast('Connecteur ajouté.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function connectorTest(id) { try { const data = await api(`/connectors/${id}/test`, { method: 'POST', body: {} }); toast(`Connecteur OK — HTTP ${data.response.status}`, 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); await renderPage(); } }
async function startConnectorOAuth(id) {
  try {
    const data = await api(`/connectors/${id}/oauth/start`, { method: 'POST', body: {} });
    const url = data.oauth.authorization_url;
    state.connectorOAuthUrl = url;
    openModal({ title: 'Autorisation OAuth', body: `<p class="small muted">Ouvrez cette URL dans votre navigateur, autorisez l’application, puis revenez au Studio.</p><div class="code">${esc(url)}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn primary" onclick="S.openOAuthUrl()">Ouvrir</button>` });
  } catch (error) { toast(error.message, 'error'); }
}
function openOAuthUrl() { if (state.connectorOAuthUrl) window.open(state.connectorOAuthUrl, '_blank'); }
async function deleteConnector(id) { if (!(await ask('Supprimer le connecteur', 'La configuration sera supprimée ; le secret Vault reste intact.', 'Supprimer', true))) return; await api(`/connectors/${id}`, { method: 'DELETE' }); toast('Connecteur supprimé.'); await renderPage(); }
async function openConnectorRequest(id) {
  openModal({ title: 'Requête connecteur', wide: true, body: `<div class="form-grid"><div class="field"><label>Méthode</label><select class="select" id="conn-method"><option>GET</option><option>POST</option><option>PUT</option><option>PATCH</option><option>DELETE</option></select></div><div class="field"><label>Chemin relatif</label><input class="input mono" id="conn-path" placeholder="/repos/owner/repo"></div><div class="field full"><label>Body</label><textarea class="textarea mono" id="conn-body" placeholder="{...}"></textarea></div></div><div id="conn-result"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn primary" onclick="S.callConnector('${id}')">Envoyer</button>` });
}
async function callConnector(id) {
  const body = $('#conn-body').value.trim() || null;
  try { const data = await api(`/connectors/${id}/request`, { method: 'POST', body: { method: $('#conn-method').value, path: $('#conn-path').value.trim(), body } }); const r = data.response; $('#conn-result').innerHTML = `<div class="divider"></div><div class="row"><span class="badge ${r.status < 400 ? 'success' : 'danger'}">HTTP ${r.status}</span>${r.truncated ? '<span class="badge warning">tronqué</span>' : ''}</div><div class="code mt">${esc(r.body)}</div>`; }
  catch (error) { toast(error.message, 'error'); }
}
Object.assign(S, { openConnectorModal, createConnector, connectorTest, deleteConnector, openConnectorRequest, callConnector, startConnectorOAuth, openOAuthUrl });


// ---------------------------------------------------------------- plugins
async function renderPlugins(root) {
  const data = await api('/plugins');
  const keys = await api('/plugins/trusted-keys');
  const revoked = await api('/plugins/revoked-keys');
  const revokedChecksums = await api('/plugins/revoked-checksums');
  state.plugins.items = data.plugins || [];
  state.plugins.keys = keys.keys || [];
  state.plugins.revoked = revoked.keys || [];
  state.plugins.revokedChecksums = revokedChecksums.checksums || [];
  root.innerHTML = `<div class="page-head"><div><h2>Plugins</h2><p>Plugins locaux exécutés sous bubblewrap via MCP stdio. Installation explicite, checksum, signatures Ed25519 optionnelles, permissions déclarées ; aucun démarrage automatique.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openPluginInstall()">Installer un plugin</button></div></div>
    <div class="grid cols-2">${state.plugins.items.length ? state.plugins.items.map((p) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(p.name)} <span class="badge mono">v${esc(p.version)}</span></div><div class="spacer"></div>${badge(p.status === 'running' ? 'active' : p.status === 'error' ? 'failed' : p.enabled ? 'ready' : 'paused', p.status === 'running' ? 'success' : p.status === 'error' ? 'danger' : 'warning')}</div><p class="small muted">${esc(p.description || '')}</p><div class="row wrap">${p.permissions.length ? p.permissions.map((perm) => `<span class="badge warning mono">${esc(perm)}</span>`).join('') : '<span class="badge">aucune permission déclarée</span>'}<span class="badge mono">${esc(p.checksum.slice(0, 12))}…</span><span class="badge ${p.sandbox === 'bubblewrap' ? 'success' : 'warning'} mono">${esc(p.sandbox)}</span><span class="badge ${p.signed ? 'success' : 'warning'}">${p.signed ? 'signé' : 'non signé'}</span>${p.revoked ? '<span class="badge danger">révoqué</span>' : ''}</div><div class="row wrap mt">${p.tools.map((t) => `<span class="badge violet mono">${esc(t.name)}</span>`).join('')}</div>${p.last_error ? `<div class="small" style="color:var(--danger);margin-top:6px">${esc(p.last_error)}</div>` : ''}<div class="row mt">${p.enabled ? `<button class="btn small" onclick="S.disablePlugin('${p.id}')">Désactiver</button>` : `<button class="btn small" onclick="S.enablePlugin('${p.id}')">Activer</button>`}${p.status === 'running' ? `<button class="btn small" onclick="S.stopPlugin('${p.id}')">Arrêter</button>` : `<button class="btn primary small" onclick="S.startPlugin('${p.id}')" ${p.enabled ? '' : 'disabled'}>Démarrer</button>`}<button class="btn small" onclick="S.openPluginCall('${p.id}')" ${p.status === 'running' ? '' : 'disabled'}>Appeler</button>${p.revoked ? '' : `<button class="btn danger small" onclick="S.revokePluginChecksum('${p.checksum}')">Révoquer l’artefact</button>`}<div class="spacer"></div><button class="btn danger small" onclick="S.deletePlugin('${p.id}')">Désinstaller</button></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">◇</div><h3>Aucun plugin installé</h3><p>Installez un répertoire contenant <code>plugin.json</code> et un serveur MCP stdio.</p><button class="btn primary mt" onclick="S.openPluginInstall()">Installer</button></div></div>`}</div>
    <div class="card mt"><div class="card-header"><h3>Clés de confiance</h3><div class="spacer"></div><button class="btn small" onclick="S.openTrustKey()">Ajouter</button></div><div class="card-body">${state.plugins.keys.length ? state.plugins.keys.map((k) => `<div class="row"><span class="mono small">${esc(k)}</span><div class="spacer"></div><button class="btn small" onclick="S.revokePluginKey('${esc(k)}')">Révoquer</button><button class="btn danger small" onclick="S.untrustPluginKey('${esc(k)}')">Retirer</button></div>`).join('') : `<p class="small muted">Aucune clé approuvée. Un plugin signé est refusé tant qu’aucune clé éditeur n’est approuvée.</p>`}${state.plugins.revoked.length ? `<div class="divider"></div><div class="small muted">Clés révoquées</div>${state.plugins.revoked.map((k) => `<div class="row"><span class="mono small">${esc(k)}</span><div class="spacer"></div><button class="btn small" onclick="S.unrevokePluginKey('${esc(k)}')">Réactiver</button></div>`).join('')}` : ''}${state.plugins.revokedChecksums.length ? `<div class="divider"></div><div class="small muted">Artefacts révoqués</div>${state.plugins.revokedChecksums.map((k) => `<div class="row"><span class="mono small">${esc(k)}</span><div class="spacer"></div><button class="btn small" onclick="S.unrevokePluginChecksum('${esc(k)}')">Réactiver</button></div>`).join('')}` : ''}</div></div>`;
}
function openPluginInstall() {
  openModal({ title: 'Installer un plugin local', body: `<p class="small muted">Le dossier doit contenir <code>plugin.json</code> et son entrypoint. Les liens symboliques sont refusés. Les fichiers sont copiés dans le répertoire de données SYNTARA, avec checksum.</p><div class="field"><label>Chemin du dossier</label><input class="input mono" id="plugin-path" placeholder="/chemin/vers/plugin"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.installPlugin()">Installer</button>` });
}
function openTrustKey() {
  openModal({ title: 'Ajouter une clé éditeur', body: `<p class="small muted">Clé publique Ed25519, 64 caractères hexadécimaux.</p><div class="field"><label>Clé publique</label><input class="input mono" id="plugin-key" placeholder="64 hex"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.trustPluginKey()">Ajouter</button>` });
}
async function trustPluginKey() {
  try { await api('/plugins/trusted-keys', { method: 'POST', body: { public_key: $('#plugin-key').value.trim() } }); closeModal(); toast('Clé approuvée.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function revokePluginKey(key) { if (!(await ask('Révoquer la clé', 'Les plugins signés par cette clé ne pourront plus démarrer.', 'Révoquer', true))) return; try { await api('/plugins/revoked-keys', { method: 'POST', body: { public_key: key } }); toast('Clé révoquée.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function revokePluginChecksum(checksum) { if (!(await ask('Révoquer l’artefact', 'Ce plugin ne pourra plus démarrer et ne pourra plus être installé.', 'Révoquer', true))) return; try { await api('/plugins/revoked-checksums', { method: 'POST', body: { checksum } }); toast('Artefact révoqué.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function unrevokePluginChecksum(checksum) { try { await api(`/plugins/revoked-checksums/${checksum}`, { method: 'DELETE' }); toast('Artefact réactivé.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function unrevokePluginKey(key) { try { await api(`/plugins/revoked-keys/${key}`, { method: 'DELETE' }); toast('Clé réactivée.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function untrustPluginKey(key) { if (!(await ask('Retirer la clé', 'Les plugins signés par cette clé ne pourront plus être installés.', 'Retirer', true))) return; try { await api(`/plugins/trusted-keys/${key}`, { method: 'DELETE' }); toast('Clé retirée.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function installPlugin() {
  const path = $('#plugin-path').value.trim(); if (!path) return;
  try { await api('/plugins', { method: 'POST', body: { path } }); closeModal(); toast('Plugin installé.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function enablePlugin(id) { try { await api(`/plugins/${id}/enable`, { method: 'POST', body: {} }); toast('Plugin activé.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function disablePlugin(id) { try { await api(`/plugins/${id}/disable`, { method: 'POST', body: {} }); toast('Plugin désactivé.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function startPlugin(id) { try { await api(`/plugins/${id}/start`, { method: 'POST', body: {} }); toast('Plugin démarré.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); await renderPage(); } }
async function stopPlugin(id) { try { await api(`/plugins/${id}/stop`, { method: 'POST', body: {} }); toast('Plugin arrêté.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function deletePlugin(id) { if (!(await ask('Désinstaller le plugin', 'Le processus sera arrêté et les fichiers copiés supprimés.', 'Désinstaller', true))) return; try { await api(`/plugins/${id}`, { method: 'DELETE' }); toast('Plugin désinstallé.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function openPluginCall(id) {
  const plugin = state.plugins.items.find((p) => p.id === id);
  openModal({ title: `Plugin ${plugin?.name || ''}`, body: `<div class="field"><label>Outil</label><select class="select" id="plugin-tool">${(plugin?.tools || []).map((t) => `<option value="${esc(t.name)}">${esc(t.name)} — ${esc(t.description)}</option>`).join('')}</select></div><div class="field"><label>Arguments JSON</label><textarea class="textarea mono" id="plugin-args" style="min-height:130px">{}</textarea></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.callPlugin('${id}')">Appeler</button>` });
}
async function callPlugin(id) {
  let args = {}; try { args = JSON.parse($('#plugin-args').value || '{}'); } catch { return toast('Arguments JSON invalides.', 'error'); }
  try { const data = await api(`/plugins/${id}/call`, { method: 'POST', body: { tool: $('#plugin-tool').value, arguments: args } }); openModal({ title: 'Résultat plugin', body: `<div class="small muted">Données externes non fiables.</div><div class="code mt">${esc(JSON.stringify(data.result, null, 2))}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>` }); } catch (error) { toast(error.message, 'error'); }
}
Object.assign(S, { openPluginInstall, installPlugin, enablePlugin, disablePlugin, startPlugin, stopPlugin, deletePlugin, openPluginCall, callPlugin, openTrustKey, trustPluginKey, untrustPluginKey, revokePluginKey, unrevokePluginKey, revokePluginChecksum, unrevokePluginChecksum });


// ---------------------------------------------------------------- notifications
async function renderNotifications(root) {
  const [channels, local, deliveries] = await Promise.all([api('/notification-channels'), api('/notifications'), api('/notification-deliveries')]);
  state.notifications.channels = channels.channels || [];
  state.notifications.items = local.notifications || [];
  state.notifications.deliveries = deliveries.deliveries || [];
  root.innerHTML = `<div class="page-head"><div><h2>Notifications</h2><p>Centre local et canaux externes webhook/Telegram. Les événements sont envoyés de façon asynchrone ; un échec de canal ne bloque pas le runtime.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openChannelModal()">Ajouter un canal</button></div></div>
    <div class="grid cols-2">${state.notifications.channels.length ? state.notifications.channels.map((c) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(c.name)}</div><div class="spacer"></div>${badge(c.enabled ? 'actif' : 'désactivé', c.enabled ? 'success' : 'warning')}</div><div class="small muted mono mt">${esc(c.kind)} · ${esc(c.kind === 'email' ? ((c.mail_from || '') + ' → ' + (c.mail_to || '') + ' via ' + (c.smtp_host || '')) : c.url || ('chat ' + (c.chat_id || '')))}</div><div class="row wrap mt">${c.events.map((e) => `<span class="badge mono">${esc(e)}</span>`).join('')}<span class="badge ${c.auth_configured ? 'success' : ''}">${c.auth_configured ? 'auth Vault' : 'sans auth'}</span><span class="badge mono">retry ${c.retry_max_attempts || 5}×${c.retry_base_seconds ?? 30}s</span></div><div class="row mt"><button class="btn small" onclick="S.testChannel('${c.id}')">Tester</button><div class="spacer"></div><button class="btn danger small" onclick="S.deleteChannel('${c.id}')">Suppr.</button></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">◉</div><h3>Aucun canal externe</h3><p>Ajoutez un webhook ou un bot Telegram. Les secrets restent dans le Vault.</p></div></div>`}</div>
    <div class="card mt"><div class="card-header"><h3>File de livraison</h3><span class="sub">${state.notifications.deliveries.length}</span><div class="spacer"></div><button class="btn small" onclick="S.retryFailedDeliveries()">Relancer les échecs</button><button class="btn small" onclick="S.archiveFailedDeliveries()">Archiver les échecs</button></div><div class="card-body">${state.notifications.deliveries.length ? state.notifications.deliveries.map((d) => `<div class="row" style="padding:8px 0;border-bottom:1px solid var(--border)"><div><div class="mono small">${esc(d.event?.kind || 'event')} · ${esc(d.channel_id)}</div><div class="small muted">${esc(d.status)} · tentative ${d.attempts}/5${d.last_error ? ' · ' + esc(d.last_error) : ''}</div></div><div class="spacer"></div>${d.status === 'pending' ? `<button class="btn small" onclick="S.retryDelivery('${d.id}')">Relancer</button>` : d.status === 'failed' ? `<button class="btn small" onclick="S.archiveDelivery('${d.id}')">Archiver</button>` : badge(d.status, d.status === 'sent' ? 'success' : 'warning')}</div>`).join('') : '<p class="small muted">Aucune livraison enregistrée.</p>'}</div></div>
    <div class="card mt"><div class="card-header"><h3>Centre local</h3></div><div class="card-body">${state.notifications.items.length ? state.notifications.items.map((n) => `<div class="row" style="padding:8px 0;border-bottom:1px solid var(--border)"><div><div style="font-weight:600">${esc(n.title)}</div><div class="small muted">${esc(n.body)}</div></div><div class="spacer"></div><span class="badge">${esc(n.category)}</span></div>`).join('') : '<p class="small muted">Aucune notification locale.</p>'}</div></div>`;
}
function openChannelModal() {
  openModal({ title: 'Ajouter un canal', body: `<div class="form-grid"><div class="field"><label>Nom</label><input class="input" id="ch-name"></div><div class="field"><label>Type</label><select class="select" id="ch-kind"><option value="webhook">Webhook</option><option value="telegram">Telegram</option><option value="email">Email SMTP</option></select></div><div class="field full"><label>URL webhook</label><input class="input mono" id="ch-url" placeholder="https://…"></div><div class="field"><label>Token (vault://id)</label><input class="input mono" id="ch-token"></div><div class="field"><label>Chat ID (Telegram)</label><input class="input mono" id="ch-chat"></div><div class="field"><label>SMTP host</label><input class="input mono" id="ch-smtp-host"></div><div class="field"><label>SMTP port</label><input class="input mono" id="ch-smtp-port" type="number" value="587"></div><div class="field"><label>SMTP user</label><input class="input mono" id="ch-smtp-user"></div><div class="field"><label>SMTP password (vault://id)</label><input class="input mono" id="ch-smtp-pass"></div><div class="field"><label>From</label><input class="input mono" id="ch-from"></div><div class="field"><label>To</label><input class="input mono" id="ch-to"></div><div class="field"><label>STARTTLS</label><label class="row"><input type="checkbox" id="ch-starttls" checked> activer</label></div><div class="field"><label>Retry max</label><input class="input mono" id="ch-retry-max" type="number" value="5" min="1" max="20"></div><div class="field"><label>Retry base (s)</label><input class="input mono" id="ch-retry-base" type="number" value="30" min="0"></div><div class="field full"><label>Événements (séparés par virgule)</label><input class="input mono" id="ch-events" value="mission.completed,mission.failed,approval.requested,workflow.completed"></div></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createChannel()">Ajouter</button>` });
}
async function createChannel() {
  const body = { name: $('#ch-name').value.trim(), kind: $('#ch-kind').value, url: $('#ch-url').value.trim(), token_ref: $('#ch-token').value.trim() || null, chat_id: $('#ch-chat').value.trim() || null, smtp_host: $('#ch-smtp-host').value.trim() || null, smtp_port: Number($('#ch-smtp-port').value) || null, smtp_username: $('#ch-smtp-user').value.trim() || null, smtp_password_ref: $('#ch-smtp-pass').value.trim() || null, mail_from: $('#ch-from').value.trim() || null, mail_to: $('#ch-to').value.trim() || null, starttls: $('#ch-starttls').checked, retry_max_attempts: Number($('#ch-retry-max').value) || null, retry_base_seconds: Number($('#ch-retry-base').value) || null, events: $('#ch-events').value.split(',').map((v) => v.trim()).filter(Boolean), enabled: true };
  if (!body.name) return toast('Nom requis.', 'error');
  try { await api('/notification-channels', { method: 'POST', body }); closeModal(); toast('Canal ajouté.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function testChannel(id) { try { const data = await api(`/notification-channels/${id}/test`, { method: 'POST', body: {} }); toast(`Canal OK — HTTP ${data.status}`, 'success'); } catch (error) { toast(error.message, 'error'); } }
async function archiveFailedDeliveries() { try { const data = await api('/notification-deliveries/archive-failed', { method: 'POST', body: {} }); toast(`${data.archived} livraison(s) archivée(s).`, 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function archiveDelivery(id) { try { await api(`/notification-deliveries/${id}/archive`, { method: 'POST', body: {} }); toast('Livraison archivée.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function retryFailedDeliveries() { try { const data = await api('/notification-deliveries/retry-failed', { method: 'POST', body: {} }); toast(`${data.retried} livraison(s) relancée(s).`, 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function retryDelivery(id) { try { await api(`/notification-deliveries/${id}/retry`, { method: 'POST', body: {} }); toast('Livraison replacée en file.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function deleteChannel(id) { if (!(await ask('Supprimer le canal', 'Le canal ne recevra plus d’événements.', 'Supprimer', true))) return; await api(`/notification-channels/${id}`, { method: 'DELETE' }); toast('Canal supprimé.'); await renderPage(); }
Object.assign(S, { openChannelModal, createChannel, testChannel, deleteChannel, retryDelivery, retryFailedDeliveries, archiveDelivery, archiveFailedDeliveries });


// ---------------------------------------------------------------- marketplace
async function renderMarketplace(root) {
  const data = await api('/marketplace');
  state.marketplace.entries = data.entries || [];
  state.marketplace.root = data.root || '';
  root.innerHTML = `<div class="page-head"><div><h2>Marketplace</h2><p>Catalogue local ou distant signé. Seuls les plugins avec une signature Ed25519 et une clé éditeur approuvée sont installables.</p></div><div class="page-actions"><button class="btn" onclick="S.openCatalogModal()">Charger un catalogue</button></div></div>
    <div class="card"><div class="card-header"><h3>Dépôt local</h3><div class="spacer"></div><span class="badge mono">${esc(state.marketplace.root)}</span></div><div class="card-body"><p class="small muted">Déposez un dossier signé dans ce répertoire : <code>plugin.json</code>, entrypoint et <code>plugin.sig</code>. Il apparaîtra ici après rafraîchissement.</p></div></div>
    <div class="grid cols-2 mt">${state.marketplace.entries.length ? state.marketplace.entries.map((e) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(e.name)} <span class="badge mono">v${esc(e.version)}</span></div><div class="spacer"></div>${badge(e.installed ? 'installé' : e.remote ? 'distant' : e.signed ? 'signé' : 'non signé', e.installed ? 'success' : e.remote ? 'violet' : e.signed ? 'success' : 'warning')}</div><p class="small muted">${esc(e.description)}</p><div class="row mt"><button class="btn primary small" onclick="S.installMarketplaceEntry('${esc(e.id)}')" ${e.installed ? 'disabled' : ''}>${e.installed ? 'Déjà installé' : 'Installer'}</button><div class="spacer"></div><span class="small muted mono">${esc(e.id)}</span></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">▤</div><h3>Catalogue vide</h3><p>Ajoutez un dossier signé dans le dépôt local. Aucun téléchargement distant n’est effectué.</p></div></div>`}</div>`;
}
function openCatalogModal() {
  openModal({ title: 'Charger un catalogue distant', body: `<p class="small muted">URL JSON d’un catalogue signé. Les archives doivent être signées et leurs clés approuvées. Aucun code n’est exécuté avant installation.</p><div class="field"><label>URL du catalogue</label><input class="input mono" id="catalog-url" placeholder="https://…/catalog.json"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.refreshMarketplace()">Charger</button>` });
}
async function refreshMarketplace() {
  try { const data = await api('/marketplace/catalog', { method: 'POST', body: { url: $('#catalog-url').value.trim() } }); closeModal(); toast(`${data.count} entrée(s) distante(s) chargée(s).`, 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function installMarketplaceEntry(id) {
  try { await api(`/marketplace/${id}/install`, { method: 'POST', body: {} }); toast('Plugin signé installé.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
Object.assign(S, { installMarketplaceEntry, openCatalogModal, refreshMarketplace });

boot();
