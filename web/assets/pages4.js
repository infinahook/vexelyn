// ---------------------------------------------------------------- executions
async function renderExecutions(root) {
  await loadWorkflows();
  const runs = [];
  for (const workflow of state.workflows) {
    try { const data = await api(`/workflows/${workflow.id}/runs`); for (const run of data.runs || []) runs.push({ ...run, workflowName: workflow.name }); } catch {}
  }
  runs.sort((a, b) => new Date(b.started_at) - new Date(a.started_at));
  root.innerHTML = `<div class="page-head"><div><h2>Exécutions</h2><p>Chaque run persiste son état, ses étapes, ses entrées/sorties et ses erreurs. Les secrets sont masqués.</p></div><div class="page-actions"><button class="btn" onclick="S.renderPage()">Rafraîchir</button></div></div>
    <div class="card"><table class="table"><thead><tr><th>Workflow</th><th>Run</th><th>Statut</th><th>Démarré</th><th>Terminé</th><th class="right"></th></tr></thead><tbody>${runs.length ? runs.slice(0, 100).map((run) => `<tr><td>${esc(run.workflowName)}</td><td class="mono small">${shortId(run.id)}</td><td>${badge(run.status)}</td><td class="small muted">${fmtDate(run.started_at)}</td><td class="small muted">${run.finished_at ? fmtDate(run.finished_at) : '—'}</td><td class="right"><button class="btn small" onclick="S.openWorkflowRun('${run.id}')">Inspecter</button></td></tr>`).join('') : `<tr><td colspan="6">${emptyRow('Aucune exécution', 'Lancez un workflow pour voir ses étapes.')}</td></tr>`}</tbody></table></div>`;
}

// ---------------------------------------------------------------- memory
async function loadMemory() { state.memories = (await api('/memory')).memories || []; }
async function renderMemory(root) {
  await loadMemory();
  root.innerHTML = `<div class="page-head"><div><h2>Mémoire</h2><p>Chaque souvenir a une provenance, un niveau de confiance et une portée. Le contenu externe ne peut jamais devenir une instruction.</p></div><div class="page-actions"><input class="input" id="memory-search" placeholder="Rechercher…" style="width:220px" onkeydown="if(event.key==='Enter')S.searchMemory()"><button class="btn" onclick="S.searchMemory()">Chercher</button><button class="btn primary" onclick="S.openMemoryModal()">Ajouter</button></div></div>
    <div id="memory-results"><div class="card"><table class="table"><thead><tr><th>Contenu</th><th>Type</th><th>Confiance</th><th>Source</th><th class="right"></th></tr></thead><tbody>${state.memories.length ? state.memories.map((m) => `<tr><td style="max-width:520px"><div style="white-space:pre-wrap">${esc(m.content.slice(0, 320))}</div><div class="small muted">${esc(m.summary)}</div></td><td><span class="badge">${esc(m.kind)}</span></td><td><span class="badge ${m.trust === 'user_declared' || m.trust === 'confirmed_preference' ? 'success' : 'violet'}">${esc(m.trust)}</span></td><td class="small muted">${esc(m.provenance?.source_type || '—')}</td><td class="right"><button class="btn danger small" onclick="S.deleteMemory('${m.id}')">Suppr.</button></td></tr>`).join('') : `<tr><td colspan="5">${emptyRow('Aucun souvenir', 'Ajoutez un fait, une préférence ou une procédure validée.')}</td></tr>`}</tbody></table></div></div>`;
}
async function searchMemory() {
  const q = $('#memory-search')?.value?.trim();
  if (!q) { await renderPage(); return; }
  try { const data = await api(`/memory/search?q=${encodeURIComponent(q)}`); $('#memory-results').innerHTML = `<div class="card"><div class="card-header"><h3>Résultats</h3><span class="sub">${data.hits.length} souvenirs</span></div><div class="list">${data.hits.map((hit) => `<div class="list-row"><div class="list-main"><div class="list-title">${esc(hit.title || hit.id)}</div><div class="list-sub">${esc(hit.snippet)}</div></div><span class="badge">${esc(hit.trust)}</span></div>`).join('') || '<div class="empty"><p>Aucun résultat.</p></div>'}</div></div>`; } catch (error) { toast(error.message, 'error'); }
}
function openMemoryModal() {
  openModal({ title: 'Ajouter un souvenir', body: `<div class="field"><label>Contenu</label><textarea class="textarea" id="memory-content" placeholder="Fait, préférence ou procédure…"></textarea></div><div class="form-grid"><div class="field"><label>Type</label><select class="select" id="memory-kind"><option value="semantic">Sémantique</option><option value="episodic">Épisodique</option><option value="procedural">Procédure</option><option value="project">Projet</option><option value="user">Utilisateur</option></select></div><div class="field"><label>Tags</label><input class="input" id="memory-tags" placeholder="client, facture"></div></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.saveMemory()">Enregistrer</button>` });
}
async function saveMemory() {
  const content = $('#memory-content').value.trim();
  if (!content) return toast('Contenu requis.', 'error');
  try { await api('/memory', { method: 'POST', body: { content, kind: $('#memory-kind').value, tags: $('#memory-tags').value.split(',').map((v) => v.trim()).filter(Boolean) } }); closeModal(); toast('Souvenir enregistré.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function deleteMemory(id) { if (!(await ask('Supprimer le souvenir', 'La suppression est définitive.', 'Supprimer', true))) return; await api(`/memory/${id}`, { method: 'DELETE' }); toast('Souvenir supprimé.'); await renderPage(); }

// ---------------------------------------------------------------- knowledge
async function loadDocs() { state.docs = (await api('/knowledge/documents')).documents || []; }
async function renderKnowledge(root) {
  await loadDocs();
  root.innerHTML = `<div class="page-head"><div><h2>Connaissances</h2><p>Ingestion locale, découpage, index FTS5 et citations. PDF/DOCX seront ajoutés avec extraction dédiée.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openIngestModal()">Importer un document</button></div></div>
    <div class="grid cols-2"><div class="card"><div class="card-header"><h3>Documents</h3><span class="sub">${state.docs.length}</span></div><div class="list">${state.docs.length ? state.docs.map((d) => `<div class="list-row"><div class="list-main"><div class="list-title">${esc(d.title)}</div><div class="list-sub">${esc(d.mime)} · ${(d.size_bytes / 1024).toFixed(1)} KiB</div></div><button class="btn danger small" onclick="S.deleteDocument('${d.id}')">Suppr.</button></div>`).join('') : `<div class="empty"><p>Aucun document.</p></div>`}</div></div>
    <div class="card"><div class="card-header"><h3>Recherche</h3></div><div class="card-body"><div class="row"><input class="input" id="knowledge-search" placeholder="Rechercher dans les documents…"><button class="btn" onclick="S.searchKnowledge()">Chercher</button></div><div id="knowledge-results" class="mt"></div></div></div></div>`;
}
function openIngestModal() {
  openModal({ title: 'Importer un document', body: `<div class="field"><label>Titre</label><input class="input" id="doc-title"></div><div class="form-grid"><div class="field"><label>Type MIME</label><input class="input" id="doc-mime" value="text/markdown"></div><div class="field"><label>Source</label><input class="input" id="doc-source" value="manuel"></div></div><div class="field"><label>Contenu texte</label><textarea class="textarea mono" id="doc-content" style="min-height:220px"></textarea></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.ingestDocument()">Indexer</button>` });
}
async function ingestDocument() {
  const body = { title: $('#doc-title').value.trim(), mime: $('#doc-mime').value.trim() || 'text/markdown', source: $('#doc-source').value.trim(), content: $('#doc-content').value };
  if (!body.title || !body.content) return toast('Titre et contenu requis.', 'error');
  try { const result = await api('/knowledge/documents', { method: 'POST', body }); closeModal(); toast(`Document indexé (${result.chunks} chunks).`, 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function deleteDocument(id) { if (!(await ask('Supprimer le document', 'Ses chunks et son index seront supprimés.', 'Supprimer', true))) return; await api(`/knowledge/documents/${id}`, { method: 'DELETE' }); toast('Document supprimé.'); await renderPage(); }
async function searchKnowledge() {
  const q = $('#knowledge-search').value.trim(); if (!q) return;
  try { const data = await api(`/knowledge/search?q=${encodeURIComponent(q)}`); $('#knowledge-results').innerHTML = data.hits.length ? data.hits.map((hit) => `<div class="card pad mb"><div class="row"><span class="badge">${esc(hit.title)}</span><span class="spacer"></span><span class="small muted">${hit.score.toFixed(3)}</span></div><div class="small mt">${esc(hit.snippet)}</div></div>`).join('') : '<div class="muted small">Aucun résultat.</div>'; } catch (error) { toast(error.message, 'error'); }
}

// ---------------------------------------------------------------- usage
async function renderUsage(root) {
  const data = await api('/usage');
  const u = data.usage;
  const maxCost = Math.max(0.0001, ...(u.by_model || []).map((m) => m.cost_usd));
  root.innerHTML = `<div class="page-head"><div><h2>Consommation</h2><p>Tokens et coûts estimés, enregistrés par exécution. Aucun chiffre n’est inventé : les coûts inconnus restent à zéro.</p></div></div>
    <div class="grid cols-4"><div class="card stat"><div class="label">Tokens entrée</div><div class="value" style="font-size:24px">${u.input_tokens.toLocaleString('fr-FR')}</div></div><div class="card stat"><div class="label">Tokens sortie</div><div class="value" style="font-size:24px">${u.output_tokens.toLocaleString('fr-FR')}</div></div><div class="card stat accent"><div class="label">Coût estimé</div><div class="value" style="font-size:24px">$${u.cost_usd.toFixed(4)}</div></div><div class="card stat"><div class="label">Requêtes</div><div class="value" style="font-size:24px">${u.requests}</div></div></div>
    <div class="card mt"><div class="card-header"><h3>Par modèle</h3></div><div class="card-body">${(u.by_model || []).length ? u.by_model.map((m) => `<div class="mb"><div class="row small"><span class="mono">${esc(m.provider)} / ${esc(m.model)}</span><span class="spacer"></span><span>$${m.cost_usd.toFixed(4)}</span></div><div class="progress mt"><span style="width:${Math.max(2, (m.cost_usd / maxCost) * 100)}%"></span></div><div class="small muted">${m.input_tokens + m.output_tokens} tokens · ${m.requests} requêtes</div></div>`).join('') : '<div class="empty"><p>Aucune consommation enregistrée. Lancez un agent avec un provider configuré.</p></div>'}</div></div>`;
}

// ---------------------------------------------------------------- audit
async function renderAudit(root) {
  const data = await api('/audit?limit=200');
  const events = data.events || [];
  root.innerHTML = `<div class="page-head"><div><h2>Audit</h2><p>Chaîne d’empreintes SHA-256. Toute altération d’un événement invalide la vérification.</p></div><div class="page-actions"><button class="btn primary" onclick="S.verifyAudit()">Vérifier la chaîne</button></div></div><div id="audit-verification"></div>
    <div class="card"><table class="table"><thead><tr><th>#</th><th>Événement</th><th>Acteur</th><th>Action</th><th>Décision</th><th>Hash</th></tr></thead><tbody>${events.length ? events.map((e) => `<tr><td class="mono small">${e.sequence}</td><td class="small">${esc(e.event_type)}<div class="muted">${relTime(e.created_at)}</div></td><td class="small">${esc(e.actor)}</td><td class="small">${esc(e.action)}</td><td>${e.decision ? badge(e.decision === 'deny' || e.decision === 'rejected' ? 'rejected' : 'approved') : '—'}</td><td class="mono small">${esc(e.hash.slice(0, 16))}…</td></tr>`).join('') : `<tr><td colspan="6">${emptyRow('Aucun événement', 'Les actions et décisions apparaîtront ici.')}</td></tr>`}</tbody></table></div>`;
}
async function verifyAudit() {
  try { const data = await api('/audit/verify'); const v = data.verification; $('#audit-verification').innerHTML = `<div class="card pad mb" style="border-color:${v.valid ? 'rgba(74,222,128,.3)' : 'rgba(255,107,122,.35)'};background:${v.valid ? 'var(--success-soft)' : 'var(--danger-soft)'}"><div class="row"><span class="badge ${v.valid ? 'success' : 'danger'}">${v.valid ? 'Chaîne valide' : 'Chaîne invalide'}</span><span>${v.checked} événements vérifiés</span><span class="spacer"></span><span class="small">${esc(v.message)}</span></div></div>`; } catch (error) { toast(error.message, 'error'); }
}

// ---------------------------------------------------------------- policies
async function renderPolicies(root) {
  const data = await api('/policies');
  root.innerHTML = `<div class="page-head"><div><h2>Politiques</h2><p>Le PolicyEngine est déterministe et côté serveur. Un modèle ne peut pas modifier une politique.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openPolicyModal()">Créer une règle</button></div></div>
    <div class="card"><table class="table"><thead><tr><th>Règle</th><th>Effet</th><th>Risque ≥</th><th>Priorité</th><th>Portée</th><th class="right"></th></tr></thead><tbody>${data.policies.map((p) => `<tr><td>${esc(p.name)}<div class="small muted">${esc(p.description || '')}</div></td><td>${badge(p.effect === 'allow' ? 'active' : p.effect === 'deny' ? 'failed' : 'pending', p.effect === 'allow' ? 'success' : p.effect === 'deny' ? 'danger' : 'warning')}</td><td><span class="badge">${esc(p.risk_at_or_above)}</span></td><td class="mono small">${p.priority}</td><td class="small">${p.builtin ? 'builtin' : 'custom'}${p.tools?.length ? ` · ${p.tools.length} outils` : ''}</td><td class="right">${p.builtin ? '<span class="badge">protégée</span>' : `<button class="btn danger small" onclick="S.deletePolicy('${p.id}')">Suppr.</button>`}</td></tr>`).join('')}</tbody></table></div>`;
}
function openPolicyModal() {
  openModal({ title: 'Créer une politique', body: `<div class="field"><label>Nom</label><input class="input" id="policy-name"></div><div class="field"><label>Description</label><input class="input" id="policy-description"></div><div class="form-grid"><div class="field"><label>Effet</label><select class="select" id="policy-effect"><option value="require_approval">Exiger une approbation</option><option value="deny">Refuser</option><option value="allow">Autoriser</option></select></div><div class="field"><label>Risque minimum</label><select class="select" id="policy-risk"><option value="read">read</option><option value="write">write</option><option value="delete" selected>delete</option><option value="external_communication">external_communication</option><option value="financial">financial</option><option value="system_control">system_control</option></select></div><div class="field"><label>Priorité</label><input class="input" id="policy-priority" type="number" value="100"></div><div class="field"><label>Outils (séparés par virgules)</label><input class="input" id="policy-tools" placeholder="fs.write, http.request"></div></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.savePolicy()">Créer</button>` });
}
async function savePolicy() {
  const body = { name: $('#policy-name').value.trim(), description: $('#policy-description').value, effect: $('#policy-effect').value, risk_at_or_above: $('#policy-risk').value, priority: Number($('#policy-priority').value || 100), tools: $('#policy-tools').value.split(',').map((v) => v.trim()).filter(Boolean), enabled: true };
  if (!body.name) return toast('Nom requis.', 'error');
  try { await api('/policies', { method: 'POST', body }); closeModal(); toast('Politique créée.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function deletePolicy(id) { if (!(await ask('Supprimer la politique', 'Cette règle personnalisée sera supprimée.', 'Supprimer', true))) return; await api(`/policies/${id}`, { method: 'DELETE' }); toast('Politique supprimée.'); await renderPage(); }

// ---------------------------------------------------------------- settings
async function renderSettings(root) {
  const data = await api('/settings');
  const c = data.config;
  root.innerHTML = `<div class="page-head"><div><h2>Réglages</h2><p>Configuration locale, apparence et chemins. Les changements système sont appliqués au prochain redémarrage.</p></div><div class="page-actions"><button class="btn" onclick="S.saveSettings()">Enregistrer les préférences</button></div></div>
    <div class="grid cols-2"><div class="card"><div class="card-header"><h3>Apparence et langue</h3></div><div class="card-body"><div class="field"><label>Thème</label><select class="select" id="settings-theme"><option value="dark" ${state.theme === 'dark' ? 'selected' : ''}>Sombre</option><option value="light" ${state.theme === 'light' ? 'selected' : ''}>Clair</option></select></div><div class="field"><label>Langue de l’interface</label><select class="select" id="settings-lang"><option value="fr" ${state.lang === 'fr' ? 'selected' : ''}>Français</option><option value="en" ${state.lang === 'en' ? 'selected' : ''}>English</option></select></div><div class="small muted">L’interface est bilingue pour les libellés principaux ; les données restent dans leur langue d’origine.</div></div></div>
    <div class="card"><div class="card-header"><h3>Noyau</h3></div><div class="card-body"><div class="kv"><div class="k">Version</div><div>${esc(c.version || state.meta.version)}</div><div class="k">Bind</div><div class="mono">${esc(state.meta ? '' : '')}${esc(c.server?.host)}:${esc(c.server?.port)}</div><div class="k">Base</div><div class="mono small">${esc(c.storage?.database_path)}</div><div class="k">Mode approbation</div><div>${badge(state.meta.approval_mode, 'violet')}</div><div class="k">Host control</div><div>${state.meta.host_computer_enabled ? badge('active') : badge('disabled')}</div><div class="k">Auth locale</div><div>${c.security?.require_auth ? badge('active') : badge('disabled')}</div></div></div></div></div>
    <div class="card mt"><div class="card-header"><h3>Paramètres stockés</h3><span class="sub">redémarrage requis pour le noyau</span></div><div class="card-body"><div class="code">${esc(JSON.stringify(data.stored, null, 2))}</div></div></div>
    <div class="card mt"><div class="card-header"><h3>Diagnostic</h3></div><div class="card-body"><div class="row wrap"><button class="btn" onclick="S.runDoctor()">Tester les services</button><button class="btn" onclick="S.nav('audit')">Audit</button><button class="btn" onclick="S.nav('providers')">Providers</button></div><div id="doctor-result" class="mt"></div></div></div>`;
}
async function saveSettings() {
  state.theme = $('#settings-theme').value; state.lang = $('#settings-lang').value;
  localStorage.setItem('vexelyn.theme', state.theme); localStorage.setItem('vexelyn.lang', state.lang);
  applyTheme();
  try { await api('/settings', { method: 'PUT', body: { 'ui.theme': state.theme, 'ui.language': state.lang } }); toast('Préférences enregistrées.', 'success'); renderShell(); updateActiveNav(); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function runDoctor() {
  const el = $('#doctor-result'); el.innerHTML = '<span class="muted small">Vérification…</span>';
  try { const [meta, dash] = await Promise.all([api('/meta'), api('/dashboard')]); el.innerHTML = `<div class="row wrap"><span class="badge success">API OK</span><span class="badge">DB ${dash.counts ? 'OK' : '?'}</span><span class="badge">${meta.providers} modèle(s)</span><span class="badge ${meta.vault.state === 'unlocked' ? 'success' : 'warning'}">Vault ${meta.vault.state}</span></div>`; } catch (error) { el.innerHTML = `<span class="badge danger">${esc(error.message)}</span>`; }
}

// ---------------------------------------------------------------- unavailable
const UNAVAILABLE = {
  computer: ['Computer Use', 'Les sessions locales, conteneurs et terminaux ne sont pas encore exposés par cette build. Le noyau de politique et le terminal PTY sont planifiés dans la prochaine tranche.'],
  browser: ['Navigateur autonome', 'L’intégration Chromium/CDP n’est pas active dans cette build. Aucune simulation de navigation n’est proposée.'],
  terminal: ['Terminal', 'Le terminal PTY réel n’est pas encore raccordé à l’interface. Le contrat existe côté architecture, mais aucun faux terminal n’est affiché.'],
  files: ['Fichiers', 'L’explorateur de fichiers n’est pas encore exposé. Les outils fs.read/fs.write restent disponibles aux agents avec confinement des racines.'],
  connectors: ['Connecteurs', 'Les connecteurs OAuth (Gmail, Calendar, GitHub…) et le connecteur HTTP universel sont spécifiés mais ne sont pas livrés dans cette build.'],
  mcp: ['MCP', 'Le client/serveur MCP n’est pas encore actif. Les outils MCP seront traités comme des capacités externes non fiables.'],
  plugins: ['Plugins', 'Le système de plugins signés et isolés n’est pas encore livré. Aucun plugin ne peut être exécuté.'],
};
function renderUnavailable(root, route) {
  const [title, text] = UNAVAILABLE[route] || [route, 'Cette section n’est pas disponible dans cette build.'];
  const cap = state.meta?.capabilities?.[route];
  root.innerHTML = `<div class="page-head"><div><h2>${esc(title)}</h2><p>${esc(text)}</p></div><div class="page-actions"><button class="btn" onclick="S.nav('dashboard')">Retour au tableau de bord</button></div></div>
    <div class="card pad"><div class="row"><span class="badge ${cap ? 'success' : 'warning'}">${cap ? 'capacité active' : 'non disponible dans cette build'}</span><span class="badge mono">v${esc(state.meta?.version || '0.1.0')}</span></div><div class="divider"></div><div class="small muted">Cette page est volontairement informative : aucun bouton inactif, aucune intégration simulée. La matrice d’implémentation et la dette technique sont livrées avec le dépôt.</div></div>`;
}

// ---------------------------------------------------------------- bootstrap
function handleEvent(type, event) {
  state.lastEvents.unshift(event);
  if (state.lastEvents.length > 100) state.lastEvents.pop();
  if (type === 'stream.delta' && state.route === 'assistant' && state.chat.sending) {
    if (event.payload?.agent_id === state.chat.agentId || event.agent_id === state.chat.agentId) {
      state.chat.live += event.payload?.text || '';
      const bubble = $('#live-bubble .bubble');
      if (bubble) bubble.innerHTML = formatMessage(state.chat.live);
      else { const log = $('#chat-log'); if (log) { log.insertAdjacentHTML('beforeend', `<div class="msg" id="live-bubble"><div class="avatar">S</div><div><div class="bubble">${formatMessage(state.chat.live)}</div><div class="meta">en direct</div></div></div>`); scrollChat(); } }
    }
  }
  if (type === 'approval.requested') {
    toast('Nouvelle approbation requise.', 'error');
    refreshBadges();
  }
  if (type === 'agent.message') { toast(`Message pour ${event.payload?.to_agent_id ? shortId(event.payload.to_agent_id) : 'un agent'}`, 'info'); }
  if (type === 'notification.created') { toast(event.payload?.notification?.title || 'Notification', 'info'); refreshBadges(); }
  if (type === 'security.alert') { toast('Alerte de sécurité : ' + (event.payload?.reason || 'action refusée'), 'error'); }
  if (type === 'mission.completed' || type === 'mission.failed' || type === 'workflow.completed') {
    if (state.route === 'dashboard') { loadDashboard().then(() => { if (state.route === 'dashboard') renderDashboard($('#content')); }).catch(() => {}); }
    refreshBadges();
  }
}
async function refreshBadges() {
  try {
    const dashboard = await api('/dashboard');
    state.dashboard = dashboard;
    const pending = dashboard.counts?.approvals_pending || 0;
    const badgeEl = document.querySelector('.nav-item[data-route="approvals"] .nav-badge');
    if (badgeEl) badgeEl.textContent = pending;
    else if (pending) document.querySelector('.nav-item[data-route="approvals"]')?.insertAdjacentHTML('beforeend', `<span class="nav-badge">${pending}</span>`);
  } catch {}
}

function connectEvents() {
  const source = new EventSource('/api/v1/events/stream');
  ['stream.delta', 'approval.requested', 'notification.created', 'security.alert', 'mission.completed', 'mission.failed', 'workflow.completed', 'ping', 'stream.lagged'].forEach((type) => {
    source.addEventListener(type, (event) => {
      try { handleEvent(type, JSON.parse(event.data)); } catch {}
    });
  });
  source.addEventListener('open', () => { const dot = $('#server-dot'); if (dot) dot.className = 'dot'; });
  source.addEventListener('error', () => { const dot = $('#server-dot'); if (dot) dot.className = 'dot off'; });
}

async function boot() {
  try {
    state.meta = await api('/meta');
    state.dashboard = await api('/dashboard');
  } catch (error) {
    document.body.innerHTML = `<div class="empty" style="padding-top:18vh"><img src="/assets/logo.svg" width="54" alt=""><h2 style="color:var(--ink);margin:16px 0 6px">VEXELYN</h2><p>${esc(error.message)}</p><p>Ouvrez cette page depuis le serveur local <code>vexelyn start</code>.</p></div>`;
    return;
  }
  const initial = location.hash.replace(/^#\/?/, '');
  if (initial) state.route = initial;
  applyTheme();
  renderShell();
  updateActiveNav();
  await renderPage();
  connectEvents();
  setInterval(() => { if (state.route === 'dashboard' && !$('#modal-overlay')) { loadDashboard().then(() => renderDashboard($('#content'))).catch(() => {}); } }, 30000);
}

Object.assign(S, {
  openAgentModal, filterAgentModels, toggleAgentParam, agentOverrides, agentParameters, loadProfiles, renderProfiles, openProfileModal, saveProfile, duplicateProfile, deleteProfile, saveAgent, openAgentDetail, activateAgent, openAgentRun, runAgentTest,
  openMissionModal, createMission, openMission, openTaskOutput, planMission, startMission, resumeMission, cancelMission,
  openTeamModal, saveTeam, deleteTeam, openAgentMessage, sendAgentMessage,
  selectChatAgent, newChat, openConversation, openConversationFromList, deleteConversation, renameConversation, filterConversations, sendChat, changeChatModel, addChatFiles, removeChatAttachment, removeChatImage, dropChatFiles, copyMessage, editMessage, deleteMessage, regenerateMessage, stopChat, changeBranch, archiveBranch, restoreBranch, compareBranches, deleteBranch,
  openWorkflowStudio, createBlankWorkflow, openGenerateWorkflow, generateWorkflow, deleteWorkflow,
  addWorkflowNode, commitWorkflowNode, addWorkflowEdge, commitWorkflowEdge, removeNode, applyNode, applyWorkflowMeta, saveWorkflow, toggleWorkflowActive, runWorkflow, openWorkflowRun, inspectStep,
  decideApproval,
  openProviderModal, createProvider, testProvider, deleteProvider,
  openVaultUnlock, submitVault, openVaultItemModal, saveVaultItem, revealVaultItem, deleteVaultItem, lockVault,
  openScheduleModal, createSchedule, scheduleAction, deleteSchedule,
  searchMemory, openMemoryModal, saveMemory, deleteMemory,
  openIngestModal, ingestDocument, deleteDocument, searchKnowledge,
  verifyAudit, openPolicyModal, savePolicy, deletePolicy,
  saveSettings, runDoctor, refreshBadges,
});


// ---------------------------------------------------------------- files
async function renderFiles(root) {
  const roots = (await api('/files/roots')).roots || [];
  if (!state.filePath || !roots.some((r) => state.filePath.startsWith(r))) state.filePath = roots[0] || null;
  if (!state.filePath) { root.innerHTML = `<div class="empty"><h3>Aucune racine autorisée</h3><p>Configurez security.allowed_file_roots dans config.toml.</p></div>`; return; }
  const data = await api(`/files?path=${encodeURIComponent(state.filePath)}`);
  const parent = state.filePath.replace(/\/+$/, '').split('/').slice(0, -1).join('/') || '/';
  const canUp = roots.some((r) => parent.startsWith(r));
  root.innerHTML = `<div class="page-head"><div><h2>Fichiers</h2><p>Explorateur confiné aux racines autorisées. Les traversées, liens symboliques sortants et chemins sensibles sont refusés côté serveur.</p></div><div class="page-actions"><button class="btn" onclick="S.newFile()">Nouveau fichier</button><button class="btn" onclick="S.newFolder()">Nouveau dossier</button></div></div>
    <div class="card"><div class="card-header"><button class="btn ghost small" ${canUp ? '' : 'disabled'} onclick="S.filesGo('${esc(parent)}')">← Parent</button><div class="spacer"></div><span class="mono small">${esc(state.filePath)}</span><span class="spacer"></span><select class="select" style="width:260px" onchange="S.filesGo(this.value)">${roots.map((r) => `<option value="${esc(r)}" ${state.filePath.startsWith(r) ? 'selected' : ''}>${esc(r)}</option>`).join('')}</select></div>
      <table class="table"><thead><tr><th>Nom</th><th>Taille</th><th>Modifié</th><th class="right"></th></tr></thead><tbody>
      ${data.entries.length ? data.entries.map((entry) => `<tr><td><span class="pointer" onclick="S.${entry.is_dir ? `filesGo('${esc(entry.path)}')` : `openFile('${esc(entry.path)}')`}">${entry.is_dir ? '📁' : '📄'} ${esc(entry.name)}</span></td><td class="small muted">${entry.is_dir ? '—' : fmtBytes(entry.size)}</td><td class="small muted">${entry.modified ? relTime(entry.modified) : '—'}</td><td class="right"><button class="btn danger small" onclick="S.deleteFile('${esc(entry.path)}')">Suppr.</button></td></tr>`).join('') : `<tr><td colspan="4">${emptyRow('Dossier vide', 'Créez un fichier ou un dossier.')}</td></tr>`}
      </tbody></table></div>`;
}
function fmtBytes(value) { if (value < 1024) return `${value} B`; if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KiB`; return `${(value / (1024 * 1024)).toFixed(1)} MiB`; }
async function filesGo(path) { state.filePath = path; await renderPage(); }
async function openFile(path) {
  try { const data = await api(`/files/read?path=${encodeURIComponent(path)}`); openModal({ title: data.path.split('/').pop(), wide: true, body: `<div class="small muted mono mb">${esc(path)}</div><textarea class="textarea mono" id="file-content" style="min-height:50vh">${esc(data.content)}</textarea>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn primary" onclick="S.saveFile('${esc(path)}')">Enregistrer</button>` }); }
  catch (error) { toast(error.message, 'error'); }
}
async function saveFile(path) { try { await api('/files/write', { method: 'PUT', body: { path, content: $('#file-content').value } }); toast('Fichier enregistré.', 'success'); closeModal(); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function newFile() {
  openModal({ title: 'Nouveau fichier', body: `<div class="field"><label>Nom</label><input class="input" id="new-file-name" placeholder="notes.md"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.commitNewFile()">Créer</button>` });
}
async function commitNewFile() {
  const name = $('#new-file-name').value.trim(); if (!name) return;
  const path = `${state.filePath.replace(/\/$/, '')}/${name}`;
  try { await api('/files/write', { method: 'PUT', body: { path, content: '' } }); closeModal(); await renderPage(); await openFile(path); } catch (error) { toast(error.message, 'error'); }
}
async function newFolder() {
  openModal({ title: 'Nouveau dossier', body: `<div class="field"><label>Nom</label><input class="input" id="new-folder-name"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.commitNewFolder()">Créer</button>` });
}
async function commitNewFolder() {
  const name = $('#new-folder-name').value.trim(); if (!name) return;
  try { await api('/files/mkdir', { method: 'POST', body: { path: `${state.filePath.replace(/\/$/, '')}/${name}` } }); closeModal(); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function deleteFile(path) { if (!(await ask('Supprimer', 'Cette action est définitive.', 'Supprimer', true))) return; try { await api(`/files?path=${encodeURIComponent(path)}`, { method: 'DELETE' }); toast('Supprimé.'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }

Object.assign(S, { filesGo, openFile, saveFile, newFile, commitNewFile, newFolder, commitNewFolder, deleteFile });

// ---------------------------------------------------------------- terminal
async function renderTerminal(root) {
  if (state.term.ws) { try { state.term.ws.close(); } catch {} state.term.ws = null; state.term.lines = []; state.term.current = ''; }
  root.innerHTML = `<div class="page-head"><div><h2>Terminal</h2><p>PTY réel sur cette machine, sous votre compte. Les commandes ne sont ni simulées ni filtrées par un faux shell : le PolicyEngine couvre les outils d’agents, pas votre frappe humaine.</p></div><div class="page-actions"><span class="badge" id="term-status">connexion…</span><button class="btn" onclick="S.termReconnect()">Reconnecter</button><button class="btn danger" onclick="S.termClear()">Effacer</button></div></div>
    <div class="card" style="overflow:hidden;background:#05070d"><div id="terminal" tabindex="0" style="height:70vh;overflow:auto;padding:16px;font-family:var(--mono);font-size:12.5px;line-height:1.5;color:#c9f7ec;background:#05070d;outline:none;white-space:pre-wrap"><div class="muted">Connexion au PTY…</div></div></div>
    <div class="small muted mt">Cliquez dans le terminal puis tapez. Ctrl+C, flèches et collage sont transmis. Fermer l’onglet termine la session.</div>`;
  const term = $('#terminal');
  term.focus();
  connectTerminal();
  term.addEventListener('keydown', (event) => {
    if (event.metaKey || event.ctrlKey) {
      if (event.key.toLowerCase() === 'c') { event.preventDefault(); termSend('\x03'); return; }
      if (event.key.toLowerCase() === 'l') { event.preventDefault(); termSend('\x0c'); return; }
      if (event.key.toLowerCase() === 'd') { event.preventDefault(); termSend('\x04'); return; }
    }
    const map = { Enter: '\r', Backspace: '\x7f', Tab: '\t', ArrowUp: '\x1b[A', ArrowDown: '\x1b[B', ArrowRight: '\x1b[C', ArrowLeft: '\x1b[D', Home: '\x1b[H', End: '\x1b[F', Delete: '\x1b[3~', Escape: '\x1b' };
    if (map[event.key]) { event.preventDefault(); termSend(map[event.key]); return; }
    if (event.key.length === 1) { event.preventDefault(); termSend(event.key); }
  });
  term.addEventListener('paste', (event) => { event.preventDefault(); termSend(event.clipboardData.getData('text')); });
  term.addEventListener('click', () => term.focus());
}
function connectTerminal() {
  const protocol = location.protocol === 'https:' ? 'wss' : 'ws';
  const ws = new WebSocket(`${protocol}://${location.host}/api/v1/terminal/ws`);
  state.term.ws = ws;
  ws.onopen = () => { state.term.connected = true; updateTermStatus(); termResize(); };
  ws.onclose = () => { state.term.connected = false; updateTermStatus(); appendTerm('\r\n[connexion terminée]\r\n'); };
  ws.onerror = () => { state.term.connected = false; updateTermStatus(); };
  ws.onmessage = (event) => appendTerm(typeof event.data === 'string' ? event.data : '');
  window.addEventListener('resize', termResize);
}
function updateTermStatus() {
  const el = $('#term-status'); if (!el) return;
  el.className = `badge ${state.term.connected ? 'success' : 'danger'}`;
  el.textContent = state.term.connected ? 'PTY connecté' : 'déconnecté';
}
function termSend(data) { if (state.term.ws?.readyState === WebSocket.OPEN) state.term.ws.send(JSON.stringify({ type: 'input', data })); }
function termResize() {
  const term = $('#terminal'); if (!term || state.term.ws?.readyState !== WebSocket.OPEN) return;
  const cols = Math.max(20, Math.floor(term.clientWidth / 7.4)); const rows = Math.max(5, Math.floor(term.clientHeight / 19));
  state.term.ws.send(JSON.stringify({ type: 'resize', cols, rows }));
}
function appendTerm(text) {
  if (/\x1b\[(2|3)J/.test(text)) {
    state.term.lines = [];
    state.term.current = '';
  }
  if (/\x1b\[\?(1049|1047|47)h/.test(text)) {
    state.term.saved = { lines: state.term.lines, current: state.term.current };
    state.term.lines = [];
    state.term.current = '';
  }
  if (/\x1b\[\?(1049|1047|47)l/.test(text)) {
    state.term.lines = state.term.saved?.lines || [];
    state.term.current = state.term.saved?.current || '';
    state.term.saved = null;
  }
  const clean = text.replace(/\x1b\][^\x07]*\x07/g, '').replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, '').replace(/\x1b[()][A-Z0-9]/g, '');
  for (const char of clean) {
    if (char === '\r') { state.term.current = ''; }
    else if (char === '\n') { state.term.lines.push(state.term.current); state.term.current = ''; }
    else if (char === '\b') { state.term.current = state.term.current.slice(0, -1); }
    else if (char === '\x07') { /* bell */ }
    else { state.term.current += char; }
  }
  if (state.term.lines.length > 3000) state.term.lines = state.term.lines.slice(-2000);
  const term = $('#terminal'); if (!term) return;
  term.innerHTML = `${esc(state.term.lines.join('\n'))}\n${esc(state.term.current)}<span style="display:inline-block;width:7px;height:14px;background:var(--accent);vertical-align:-2px;animation:blink 1s steps(2) infinite"></span>`;
  term.scrollTop = term.scrollHeight;
}
function termClear() { state.term.lines = []; state.term.current = ''; appendTerm(''); }
function termReconnect() { if (state.term.ws) state.term.ws.close(); state.term.lines = []; state.term.current = ''; connectTerminal(); }
Object.assign(S, { termReconnect, termClear });

