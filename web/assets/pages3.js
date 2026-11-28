// ---------------------------------------------------------------- workflows
async function loadWorkflows() { state.workflows = (await api('/workflows')).workflows || []; }
async function loadWorkflowCatalog() { if (!state.workflowCatalog) state.workflowCatalog = (await api('/workflows/catalog')).nodes || []; }
async function renderWorkflows(root) {
  await Promise.all([loadWorkflows(), loadAgents()]);
  root.innerHTML = `<div class="page-head"><div><h2>Workflows</h2><p>Moteur DAG persistant, indépendant de l’interface. Un workflow généré reste en brouillon jusqu’à validation humaine.</p></div><div class="page-actions"><button class="btn" onclick="S.openGenerateWorkflow()">Générer par IA</button><button class="btn primary" onclick="S.createBlankWorkflow()">Nouveau workflow</button></div></div>
    <div class="grid cols-2">${state.workflows.length ? state.workflows.map((w) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(w.name)}</div><div class="spacer"></div>${badge(w.status)}</div><p class="small muted" style="min-height:34px">${esc(w.description || 'Aucune description.')}</p><div class="row wrap"><span class="badge">${w.nodes.length} nœuds</span><span class="badge">${w.edges.length} liens</span><span class="badge mono">v${w.version}</span></div><div class="row mt"><button class="btn small primary" onclick="S.openWorkflowStudio('${w.id}')">Ouvrir le studio</button><div class="spacer"></div><button class="btn danger small" onclick="S.deleteWorkflow('${w.id}')">Suppr.</button></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">⌘</div><h3>Aucun workflow</h3><p>Décrivez une automatisation en français et laissez VEXELYN proposer un graphe.</p><button class="btn primary mt" onclick="S.openGenerateWorkflow()">Générer un workflow</button></div></div>`}</div>`;
}
async function createBlankWorkflow() {
  try {
    const result = await api('/workflows', { method: 'POST', body: { name: 'Nouveau workflow', description: '', nodes: [{ id: 'trigger', kind: 'manual_trigger', name: 'Déclenchement manuel', config: {}, position: { x: 80, y: 120 }, disabled: false, retries: 0, timeout_seconds: 60 }], edges: [], variables: {}, permissions: [], activate: false } });
    toast('Workflow créé.', 'success');
    await loadWorkflows();
    await renderPage();
    await openWorkflowStudio(result.id);
  } catch (error) { toast(error.message, 'error'); }
}
async function openGenerateWorkflow() {
  openModal({ title: 'Générer un workflow', body: `<p class="small muted">Décrivez l’automatisation. Le modèle reçoit le catalogue réel des nœuds ; le résultat est validé puis enregistré en brouillon.</p><div class="field"><label>Objectif</label><textarea class="textarea" id="wf-prompt" style="min-height:130px" placeholder="Crée un workflow qui surveille un webhook, classe les demandes, demande une approbation puis écrit un fichier JSON."></textarea></div><div id="wf-gen-status"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.generateWorkflow()">Générer</button>` });
}
async function generateWorkflow() {
  const prompt = $('#wf-prompt').value.trim();
  if (prompt.length < 10) return toast('Décrivez le workflow plus précisément.', 'error');
  $('#wf-gen-status').innerHTML = '<div class="muted small">Le modèle construit le graphe…</div>';
  try {
    const result = await api('/workflows/generate', { method: 'POST', body: { prompt } });
    closeModal(); toast('Workflow généré en brouillon.', 'success'); await loadWorkflows(); await renderPage(); await openWorkflowStudio(result.workflow.id);
  } catch (error) { $('#wf-gen-status').innerHTML = `<div class="badge danger">${esc(error.message)}</div>`; }
}
async function deleteWorkflow(id) { if (!(await ask('Supprimer le workflow', 'Les exécutions historiques seront également supprimées.', 'Supprimer', true))) return; await api(`/workflows/${id}`, { method: 'DELETE' }); toast('Workflow supprimé.'); await renderPage(); }

async function openWorkflowStudio(id) {
  await loadWorkflowCatalog();
  const data = await api(`/workflows/${id}`);
  state.currentWorkflow = data.workflow;
  state.currentWorkflowRuns = data.runs || [];
  if (state.currentWorkflow.nodes.every((node) => !node.position?.x && !node.position?.y)) {
    state.currentWorkflow.nodes.forEach((node, index) => { node.position = { x: 80 + index * 230, y: 110 }; });
  }
  openModal({
    title: `Studio — ${state.currentWorkflow.name}`, wide: true,
    body: `<div style="display:grid;grid-template-columns:minmax(0,1fr) 300px;height:72vh;border:1px solid var(--line);border-radius:12px;overflow:hidden">
      <div style="display:flex;flex-direction:column;min-width:0">
        <div class="row" style="padding:10px;border-bottom:1px solid var(--line)"><span class="badge">${esc(state.currentWorkflow.status)}</span><span class="badge mono">v${state.currentWorkflow.version}</span><div class="spacer"></div><button class="btn small" onclick="S.addWorkflowNode()">+ Nœud</button><button class="btn small" onclick="S.addWorkflowEdge()">+ Lien</button><button class="btn primary small" onclick="S.runWorkflow()">Exécuter</button></div>
        <div class="canvas-wrap" id="wf-wrap"><div class="canvas" id="wf-canvas"></div></div>
      </div>
      <div style="border-left:1px solid var(--line);padding:14px;overflow-y:auto" id="wf-panel"></div>
    </div>`,
    footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn" onclick="S.toggleWorkflowActive()">${state.currentWorkflow.status === 'active' ? 'Désactiver' : 'Activer'}</button><button class="btn primary" onclick="S.saveWorkflow()">Enregistrer</button>`,
  });
  drawWorkflowCanvas();
  renderWorkflowPanel();
}
function drawWorkflowCanvas() {
  const wf = state.currentWorkflow;
  const canvas = $('#wf-canvas');
  if (!canvas) return;
  const maxX = Math.max(1000, ...wf.nodes.map((n) => (n.position?.x || 0) + 300));
  const maxY = Math.max(600, ...wf.nodes.map((n) => (n.position?.y || 0) + 200));
  canvas.style.width = `${maxX}px`; canvas.style.height = `${maxY}px`;
  const centers = new Map(wf.nodes.map((node) => [node.id, { x: (node.position?.x || 0) + 95, y: (node.position?.y || 0) + 32 }]));
  canvas.innerHTML = `<svg class="wf-edge" width="${maxX}" height="${maxY}">${wf.edges.map((edge) => {
    const a = centers.get(edge.source), b = centers.get(edge.target);
    if (!a || !b) return '';
    const mx = (a.x + b.x) / 2;
    return `<path d="M ${a.x} ${a.y} C ${mx} ${a.y}, ${mx} ${b.y}, ${b.x} ${b.y}" fill="none" stroke="rgba(53,224,194,.45)" stroke-width="1.5" marker-end="url(#arrow)"/>`;
  }).join('')}<defs><marker id="arrow" markerWidth="7" markerHeight="7" refX="6" refY="3.5" orient="auto"><path d="M0,0 L7,3.5 L0,7 z" fill="rgba(53,224,194,.6)"/></marker></defs></svg>` +
    wf.nodes.map((node) => `<div class="wf-node ${state.selectedNode === node.id ? 'selected' : ''}" data-node="${esc(node.id)}" style="left:${node.position?.x || 0}px;top:${node.position?.y || 0}px"><div class="kind">${esc(node.kind)}</div><div class="name">${esc(node.name)}</div><div class="port"></div></div>`).join('');
  $$('.wf-node').forEach((el) => {
    el.addEventListener('click', (event) => { event.stopPropagation(); state.selectedNode = el.dataset.node; drawWorkflowCanvas(); renderWorkflowPanel(); });
    el.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      const node = wf.nodes.find((n) => n.id === el.dataset.node);
      const startX = event.clientX, startY = event.clientY, ox = node.position?.x || 0, oy = node.position?.y || 0;
      el.setPointerCapture(event.pointerId);
      const move = (ev) => { node.position = { x: Math.max(0, ox + ev.clientX - startX), y: Math.max(0, oy + ev.clientY - startY) }; el.style.left = `${node.position.x}px`; el.style.top = `${node.position.y}px`; drawEdgesOnly(); };
      const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); saveWorkflow(true); };
      el.addEventListener('pointermove', move); el.addEventListener('pointerup', up);
    });
  });
}
function drawEdgesOnly() {
  const wf = state.currentWorkflow;
  const canvas = $('#wf-canvas'); if (!canvas) return;
  const svg = canvas.querySelector('svg'); if (!svg) return;
  const centers = new Map(wf.nodes.map((node) => [node.id, { x: (node.position?.x || 0) + 95, y: (node.position?.y || 0) + 32 }]));
  svg.innerHTML = wf.edges.map((edge) => { const a = centers.get(edge.source), b = centers.get(edge.target); if (!a || !b) return ''; const mx = (a.x + b.x) / 2; return `<path d="M ${a.x} ${a.y} C ${mx} ${a.y}, ${mx} ${b.y}, ${b.x} ${b.y}" fill="none" stroke="rgba(53,224,194,.45)" stroke-width="1.5" marker-end="url(#arrow)"/>`; }).join('') + '<defs><marker id="arrow" markerWidth="7" markerHeight="7" refX="6" refY="3.5" orient="auto"><path d="M0,0 L7,3.5 L0,7 z" fill="rgba(53,224,194,.6)"/></marker></defs>';
}
function renderWorkflowPanel() {
  const panel = $('#wf-panel'); if (!panel) return;
  const wf = state.currentWorkflow;
  const node = wf.nodes.find((n) => n.id === state.selectedNode);
  panel.innerHTML = node ? `<div class="small muted">Nœud sélectionné</div><div style="font-weight:600;margin:4px 0 12px">${esc(node.name)}</div><div class="field"><label>Nom</label><input class="input" id="wf-node-name" value="${esc(node.name)}"></div><div class="field"><label>Kind</label><input class="input mono" value="${esc(node.kind)}" disabled></div><div class="field"><label>Config JSON</label><textarea class="textarea mono" id="wf-node-config" style="min-height:140px">${esc(JSON.stringify(node.config || {}, null, 2))}</textarea></div><div class="field"><label>Timeout (s)</label><input class="input" id="wf-node-timeout" type="number" value="${node.timeout_seconds || 300}"></div><button class="btn primary small" onclick="S.applyNode()">Appliquer au nœud</button> <button class="btn danger small" onclick="S.removeNode()">Supprimer</button><div class="divider"></div><div class="small muted">Les liens se créent avec « + Lien ». Les positions sont sauvegardées automatiquement.</div>`
    : `<div class="section-title" style="margin-top:0">Workflow</div><div class="field"><label>Nom</label><input class="input" id="wf-name" value="${esc(wf.name)}"></div><div class="field"><label>Description</label><textarea class="textarea" id="wf-description">${esc(wf.description || '')}</textarea></div><div class="field"><label>Variables JSON</label><textarea class="textarea mono" id="wf-variables" style="min-height:90px">${esc(JSON.stringify(wf.variables || {}, null, 2))}</textarea></div><button class="btn primary small" onclick="S.applyWorkflowMeta()">Appliquer</button><div class="divider"></div><div class="section-title" style="margin-top:0">Exécutions</div><div class="list">${(state.currentWorkflowRuns || []).length ? state.currentWorkflowRuns.slice(0, 8).map((run) => `<div class="list-row pointer" onclick="S.openWorkflowRun('${run.id}')" style="padding:8px 0"><div class="list-main"><div class="list-title small">${badge(run.status)}</div><div class="list-sub">${relTime(run.started_at)}</div></div></div>`).join('') : '<div class="small muted">Aucune exécution.</div>'}</div>`;
}
function applyNode() {
  const node = state.currentWorkflow.nodes.find((n) => n.id === state.selectedNode);
  if (!node) return;
  try { node.name = $('#wf-node-name').value.trim() || node.name; node.config = JSON.parse($('#wf-node-config').value || '{}'); node.timeout_seconds = Number($('#wf-node-timeout').value || 300); drawWorkflowCanvas(); renderWorkflowPanel(); saveWorkflow(true); toast('Nœud mis à jour.', 'success'); }
  catch (error) { toast(`JSON invalide : ${error.message}`, 'error'); }
}
function applyWorkflowMeta() {
  try { state.currentWorkflow.name = $('#wf-name').value.trim(); state.currentWorkflow.description = $('#wf-description').value; state.currentWorkflow.variables = JSON.parse($('#wf-variables').value || '{}'); saveWorkflow(true); toast('Workflow mis à jour.', 'success'); }
  catch (error) { toast(`JSON invalide : ${error.message}`, 'error'); }
}
async function addWorkflowNode() {
  await loadWorkflowCatalog();
  openModal({ title: 'Ajouter un nœud', body: `<div class="field"><label>Type</label><select class="select" id="new-node-kind">${state.workflowCatalog.map((n) => `<option value="${esc(n.kind)}">${esc(n.name)} (${esc(n.kind)})</option>`).join('')}</select></div><div class="field"><label>Nom</label><input class="input" id="new-node-name" placeholder="Mon nœud"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.commitWorkflowNode()">Ajouter</button>` });
}
function commitWorkflowNode() {
  const kind = $('#new-node-kind').value;
  const name = $('#new-node-name').value.trim() || state.workflowCatalog.find((n) => n.kind === kind)?.name || kind;
  state.currentWorkflow.nodes.push({ id: `node-${Math.random().toString(36).slice(2, 8)}`, kind, name, config: {}, position: { x: 100, y: 100 + state.currentWorkflow.nodes.length * 20 }, disabled: false, retries: 1, timeout_seconds: 300 });
  closeModal(); drawWorkflowCanvas(); saveWorkflow(true); toast('Nœud ajouté.', 'success');
}
function removeNode() {
  state.currentWorkflow.nodes = state.currentWorkflow.nodes.filter((n) => n.id !== state.selectedNode);
  state.currentWorkflow.edges = state.currentWorkflow.edges.filter((e) => e.source !== state.selectedNode && e.target !== state.selectedNode);
  state.selectedNode = null; drawWorkflowCanvas(); renderWorkflowPanel(); saveWorkflow(true); toast('Nœud supprimé.');
}
function addWorkflowEdge() {
  const options = state.currentWorkflow.nodes.map((n) => `<option value="${esc(n.id)}">${esc(n.name)} (${esc(n.id)})</option>`).join('');
  openModal({ title: 'Créer un lien', body: `<div class="field"><label>Source</label><select class="select" id="edge-source">${options}</select></div><div class="field"><label>Port source</label><select class="select" id="edge-source-port"><option value="main">main</option><option value="true">true</option><option value="false">false</option></select></div><div class="field"><label>Cible</label><select class="select" id="edge-target">${options}</select></div><div class="field"><label>Port cible</label><input class="input" id="edge-target-port" value="main"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.commitWorkflowEdge()">Créer</button>` });
}
function commitWorkflowEdge() {
  const source = $('#edge-source').value, target = $('#edge-target').value;
  if (source === target) return toast('Un lien ne peut pas boucler sur le même nœud.', 'error');
  state.currentWorkflow.edges.push({ id: `edge-${Math.random().toString(36).slice(2, 8)}`, source, source_port: $('#edge-source-port').value, target, target_port: $('#edge-target-port').value || 'main' });
  closeModal(); drawWorkflowCanvas(); saveWorkflow(true); toast('Lien créé.', 'success');
}
async function saveWorkflow(silent = false) {
  const wf = state.currentWorkflow;
  if (!wf) return;
  try {
    const result = await api(`/workflows/${wf.id}`, { method: 'PUT', body: { name: wf.name, description: wf.description, nodes: wf.nodes, edges: wf.edges, variables: wf.variables || {}, permissions: wf.permissions || [], activate: wf.status === 'active' } });
    state.currentWorkflow = result;
    if (!silent) toast('Workflow enregistré.', 'success');
  } catch (error) { if (!silent) toast(error.message, 'error'); }
}
async function toggleWorkflowActive() {
  const wf = state.currentWorkflow;
  try { const result = await api(`/workflows/${wf.id}`, { method: 'PUT', body: { name: wf.name, description: wf.description, nodes: wf.nodes, edges: wf.edges, variables: wf.variables || {}, permissions: wf.permissions || [], activate: wf.status !== 'active' } }); state.currentWorkflow = result; toast(result.status === 'active' ? 'Workflow activé.' : 'Workflow désactivé.', 'success'); closeModal(); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function runWorkflow() {
  await saveWorkflow(true);
  const wf = state.currentWorkflow;
  try { const result = await api(`/workflows/${wf.id}/run`, { method: 'POST', body: { input: {} } }); openModal({ title: 'Résultat du workflow', body: `<div class="row">${badge(result.status)}<span class="badge mono">${shortId(result.run?.id)}</span></div><div class="code mt">${esc(JSON.stringify(result.output ?? result.error ?? result.approval ?? result, null, 2))}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn" onclick="S.openWorkflowStudio('${wf.id}')">Retour au studio</button>` }); }
  catch (error) { toast(error.message, 'error'); }
}
async function openWorkflowRun(runId) {
  try { const data = await api(`/workflows/runs/${runId}`); openModal({ title: 'Exécution', wide: true, body: `<div class="row">${badge(data.run.status)}<span class="mono small">${esc(data.run.id)}</span></div><div class="section-title">Étapes</div><div class="list card">${data.steps.map((step) => `<div class="list-row"><div class="list-main"><div class="list-title">${esc(step.node_name)}</div><div class="list-sub">${esc(step.node_id)} · ${step.duration_ms} ms</div><div class="row wrap mt">${badge(step.status)}</div></div><div class="list-actions"><button class="btn ghost small" onclick="S.inspectStep('${step.id}')">Détails</button></div></div>`).join('') || '<div class="empty"><p>Aucune étape.</p></div>'}</div><div class="section-title">Sortie</div><div class="code">${esc(JSON.stringify(data.run.output ?? data.run.error ?? {}, null, 2))}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>` }); }
  catch (error) { toast(error.message, 'error'); }
}
function inspectStep(id) {
  // Step detail is available in the run modal; show the raw step from the last loaded run.
  toast('Les entrées/sorties détaillées sont visibles dans le run et l’audit.');
}

// ---------------------------------------------------------------- scheduler
async function loadSchedules() { state.schedules = (await api('/schedules')).schedules || []; }
async function renderScheduler(root) {
  await Promise.all([loadSchedules(), loadWorkflows(), loadMissions()]);
  root.innerHTML = `<div class="page-head"><div><h2>Planification</h2><p>Tâches persistantes cron, one-shot, intervalle ou événement. Les schedules survivent aux redémarrages.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openScheduleModal()">Nouveau schedule</button></div></div>
    <div class="card"><table class="table"><thead><tr><th>Nom</th><th>Type</th><th>Expression</th><th>Prochaine</th><th>Statut</th><th class="right"></th></tr></thead><tbody>${state.schedules.length ? state.schedules.map((s) => `<tr><td>${esc(s.name)}<div class="small muted">${esc(s.target_kind)} · ${shortId(s.target_id)}</div></td><td><span class="badge">${esc(s.kind)}</span></td><td class="mono small">${esc(s.expression)}<div class="muted">${esc(s.timezone)}</div></td><td class="small">${s.next_run_at ? fmtDate(s.next_run_at) : '—'}</td><td>${badge(s.enabled ? 'active' : 'paused')}${s.last_status ? `<div class="small muted">${esc(s.last_status.slice(0, 40))}</div>` : ''}</td><td class="right"><button class="btn small" onclick="S.scheduleAction('${s.id}','${s.enabled ? 'pause' : 'resume'}')">${s.enabled ? 'Pause' : 'Reprendre'}</button> <button class="btn small" onclick="S.scheduleAction('${s.id}','run')">Run</button> <button class="btn danger small" onclick="S.deleteSchedule('${s.id}')">Suppr.</button></td></tr>`).join('') : `<tr><td colspan="6">${emptyRow('Aucun schedule', 'Planifiez un workflow ou une mission récurrente.')}</td></tr>`}</tbody></table></div>`;
}
async function openScheduleModal() {
  await Promise.all([loadWorkflows(), loadMissions()]);
  const targets = [...state.workflows.map((w) => ({ id: w.id, label: `Workflow — ${w.name}`, kind: 'workflow' })), ...state.missions.map((m) => ({ id: m.id, label: `Mission — ${m.title}`, kind: 'mission' }))];
  openModal({ title: 'Nouveau schedule', body: `<div class="field"><label>Nom</label><input class="input" id="sched-name" placeholder="Rapport du matin"></div><div class="field"><label>Cible</label><select class="select" id="sched-target">${targets.map((t) => `<option value="${esc(t.kind)}:${esc(t.id)}">${esc(t.label)}</option>`).join('')}</select></div><div class="form-grid"><div class="field"><label>Type</label><select class="select" id="sched-kind"><option value="cron">Cron</option><option value="once">Date unique</option><option value="interval">Intervalle</option></select></div><div class="field"><label>Expression</label><input class="input mono" id="sched-expression" value="0 8 * * *" placeholder="0 8 * * * / ISO 8601 / secondes"></div><div class="field"><label>Timezone</label><input class="input" id="sched-timezone" value="Europe/Zurich"></div><div class="field"><label>Payload JSON</label><input class="input mono" id="sched-payload" value="{}"></div></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createSchedule()">Créer</button>` });
}
async function createSchedule() {
  const [target_kind, target_id] = ($('#sched-target').value || ':').split(':');
  let payload = {}; try { payload = JSON.parse($('#sched-payload').value || '{}'); } catch { return toast('Payload JSON invalide.', 'error'); }
  const body = { name: $('#sched-name').value.trim(), kind: $('#sched-kind').value, expression: $('#sched-expression').value.trim(), timezone: $('#sched-timezone').value.trim(), target_kind, target_id, payload, enabled: true };
  if (!body.name) return toast('Nom requis.', 'error');
  try { await api('/schedules', { method: 'POST', body }); closeModal(); toast('Schedule créé.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); }
}
async function scheduleAction(id, action) { try { await api(`/schedules/${id}/${action}`, { method: 'POST', body: {} }); toast('Schedule mis à jour.', 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function deleteSchedule(id) { if (!(await ask('Supprimer le schedule', 'Les exécutions futures seront annulées.', 'Supprimer', true))) return; await api(`/schedules/${id}`, { method: 'DELETE' }); toast('Schedule supprimé.'); await renderPage(); }
