// ---------------------------------------------------------------- agents (forms)
function agentParameterField(name, label, step, min, max, agent) {
  const profile = (state.profiles || []).find((p) => p.id === agent?.model_profile_id);
  const inherited = profile?.parameters?.[name];
  const legacyExplicit = agent?.parameters_explicit && !(agent?.parameter_overrides || []).length;
  const explicit = legacyExplicit || (agent?.parameter_overrides || []).includes(name);
  const value = explicit ? (agent?.parameters?.[name] ?? '') : '';
  return `<div class="field"><label>${label}</label><label class="check small"><input type="checkbox" class="agent-param-override" data-param="${name}" ${explicit ? 'checked' : ''} onchange="S.toggleAgentParam(this)"> Personnaliser</label><input class="input agent-param" data-param="${name}" type="number" step="${step}" min="${min}" max="${max}" value="${esc(value)}" placeholder="${inherited !== undefined && inherited !== null ? `hérité: ${esc(String(inherited))}` : 'hérité du profil'}"></div>`;
}

async function openAgentModal(id = null) {
  await Promise.all([loadProviders(), loadTools(), loadProfiles()]);
  const agent = id ? state.agents.find((a) => a.id === id) : null;
  const selectedTools = new Set(agent?.tools || ['fs.list', 'fs.read', 'http.fetch', 'memory.search', 'memory.store', 'time.now']);
  const body = `<div class="form-grid">
    <div class="field"><label>Nom</label><input class="input" id="agent-name" value="${esc(agent?.name || '')}" placeholder="Chercheur"></div>
    <div class="field"><label>Rôle</label><input class="input" id="agent-role" value="${esc(agent?.role || 'assistant')}" placeholder="assistant"></div>
    <div class="field full"><label>Description</label><input class="input" id="agent-description" value="${esc(agent?.description || '')}" placeholder="Ce que cet agent sait faire"></div>
    <div class="field full"><label>Instructions</label><textarea class="textarea" id="agent-instructions" placeholder="Instructions persistantes, ton, contraintes…">${esc(agent?.instructions || '')}</textarea></div>
    <div class="field"><label>Profil de modèle</label><select class="select" id="agent-profile"><option value="">Aucun profil</option>${(state.profiles || []).map((p) => `<option value="${esc(p.id)}" ${agent?.model_profile_id === p.id ? 'selected' : ''}>${esc(p.display_name || p.name)} (${esc(p.mode)})</option>`).join('')}</select></div>
    <div class="field"><label>Mode de sélection</label><select class="select" id="agent-mode">${[['inherit','Hériter / routeur'],['fixed','Modèle fixe'],['automatic','Automatique'],['quality','Qualité'],['speed','Vitesse'],['economy','Économie']].map(([value,label]) => `<option value="${value}" ${(agent?.model_mode || 'inherit') === value ? 'selected' : ''}>${label}</option>`).join('')}</select></div>
    <div class="field"><label>Provider</label><select class="select" id="agent-provider" onchange="S.filterAgentModels()"><option value="">Routage automatique</option>${state.providers.map((p) => `<option value="${esc(p.id)}" ${agent?.provider_id === p.id ? 'selected' : ''}>${esc(p.name)} (${esc(p.kind)})</option>`).join('')}</select></div>
    <div class="field"><label>Modèle</label><select class="select" id="agent-model"><option value="">Routeur / défaut</option>${(state.providers || []).flatMap((p) => (p.models?.length ? p.models : (p.default_model ? [{ id: p.default_model, name: p.default_model }] : [])).map((m) => `<option value="${esc(m.id)}" data-provider="${esc(p.id)}" ${agent?.model === m.id ? 'selected' : ''}>${esc(p.name)} · ${esc(m.name || m.id)}</option>`)).join('')}</select></div>
    ${agentParameterField('temperature', 'Température', '0.05', '0', '2', agent)}
    ${agentParameterField('top_p', 'Top P', '0.05', '0', '1', agent)}
    ${agentParameterField('max_tokens', 'Max tokens', '1', '1', '200000', agent)}
    ${agentParameterField('frequency_penalty', 'Fréquence', '0.05', '-2', '2', agent)}
    ${agentParameterField('presence_penalty', 'Présence', '0.05', '-2', '2', agent)}
    <div class="field"><label>Reasoning effort</label><label class="check small"><input type="checkbox" class="agent-param-override" data-param="reasoning_effort" ${(agent?.parameter_overrides || []).includes('reasoning_effort') ? 'checked' : ''} onchange="S.toggleAgentParam(this)"> Personnaliser</label><select class="select agent-param" data-param="reasoning_effort"><option value="">hérité</option><option value="low" ${agent?.parameters?.reasoning_effort === 'low' ? 'selected' : ''}>low</option><option value="medium" ${agent?.parameters?.reasoning_effort === 'medium' ? 'selected' : ''}>medium</option><option value="high" ${agent?.parameters?.reasoning_effort === 'high' ? 'selected' : ''}>high</option></select></div>
    <div class="field"><label>Étapes max.</label><input class="input" id="agent-steps" type="number" min="1" max="500" value="${agent?.limits?.max_steps ?? 24}"></div>
    <div class="field full"><label>Outils autorisés</label><div class="checks">${state.tools.map((tool) => `<label class="check"><input type="checkbox" class="agent-tool" value="${esc(tool.name)}" ${selectedTools.has(tool.name) ? 'checked' : ''}>${esc(tool.name)}</label>`).join('')}</div><div class="hint">Un agent ne peut utiliser que les outils cochés. Les risques restent évalués par le PolicyEngine.</div></div>
  </div>`;
  openModal({
    title: agent ? 'Modifier l’agent' : 'Créer un agent',
    body,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.saveAgent('${id || ''}')">${agent ? 'Enregistrer' : 'Créer'}</button>`,
  });
}

function toggleAgentParam(checkbox) {
  const input = document.querySelector(`.agent-param[data-param="${checkbox.dataset.param}"]`);
  if (input) input.disabled = !checkbox.checked;
}
function agentOverrides() {
  return $$('.agent-param-override:checked').map((node) => node.dataset.param);
}
function agentParameters() {
  const agent = state.agents.find((a) => a.id === ($('#agent-profile') ? window.__editingAgentId : null));
  const fallback = (state.profiles || []).find((p) => p.id === ($('#agent-profile')?.value || ''))?.parameters || {};
  const result = { temperature: Number(fallback.temperature ?? 0.3), top_p: Number(fallback.top_p ?? 1), max_tokens: Number(fallback.max_tokens ?? 4096), frequency_penalty: Number(fallback.frequency_penalty ?? 0), presence_penalty: Number(fallback.presence_penalty ?? 0), reasoning_effort: fallback.reasoning_effort ?? null };
  for (const input of $$('.agent-param')) {
    if (!input.disabled) {
      result[input.dataset.param] = input.dataset.param.endsWith('_tokens') || input.dataset.param.endsWith('_penalty') ? Number(input.value) : (input.dataset.param === 'reasoning_effort' ? (input.value || null) : Number(input.value));
    }
  }
  return result;
}
function filterAgentModels() {
  const provider = $('#agent-provider')?.value || '';
  const select = $('#agent-model'); if (!select) return;
  for (const option of select.options) {
    if (!option.value) continue;
    const visible = !provider || option.dataset.provider === provider;
    option.hidden = !visible;
    option.disabled = !visible;
  }
  if (select.selectedOptions[0]?.disabled) select.value = '';
}
async function saveAgent(id) {
  const tools = $$('.agent-tool:checked').map((node) => node.value);
  const currentAgent = id ? state.agents.find((a) => a.id === id) : null;
  const selectedProfile = (state.profiles || []).find((p) => p.id === ($('#agent-profile')?.value || ''));
  const parameterPayload = AgentModelForm.serialize(
    selectedProfile?.parameters,
    agentParameters(),
    agentOverrides(),
    currentAgent?.parameters_explicit && !(currentAgent?.parameter_overrides || []).length,
  );
  const payload = {
    name: $('#agent-name').value.trim(),
    role: $('#agent-role').value.trim() || 'assistant',
    description: $('#agent-description').value.trim(),
    instructions: $('#agent-instructions').value,
    provider_id: $('#agent-provider').value || null,
    model: $('#agent-model').value || null,
    model_mode: $('#agent-mode').value,
    model_profile_id: $('#agent-profile').value || null,
    fallback_models: [],
    required_capabilities: [],
    tools,
    parameter_overrides: parameterPayload.parameter_overrides,
    parameters_explicit: parameterPayload.parameters_explicit,
    limits: { max_steps: Number($('#agent-steps').value) || 24, max_tool_calls: 40, max_tokens: 200000, max_cost_usd: 2, timeout_seconds: 900, autonomy: 'balanced' },
  };
  if (parameterPayload.parameters) payload.parameters = parameterPayload.parameters;
  if (!payload.name) return toast('Le nom est requis.', 'error');
  try {
    if (id) await api(`/agents/${id}`, { method: 'PUT', body: payload });
    else await api('/agents', { method: 'POST', body: payload });
    closeModal();
    toast(id ? 'Agent mis à jour.' : 'Agent créé.', 'success');
    await loadAgents();
    await renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

async function openAgentDetail(id) {
  const agent = await api(`/agents/${id}`);
  const body = `<div class="row mb"><div style="width:48px;height:48px;border-radius:13px;background:var(--violet-soft);color:var(--violet);display:grid;place-items:center;font-size:20px;font-weight:700">${esc(agent.avatar || 'S')}</div><div><div style="font-size:16px;font-weight:600">${esc(agent.name)}</div><div class="small muted">${esc(agent.role)} · ${badge(agent.status)}</div></div></div>
    <div class="kv"><div class="k">ID</div><div class="mono">${esc(agent.id)}</div><div class="k">Provider</div><div>${esc(agent.provider_id || 'routage automatique')}</div><div class="k">Modèle</div><div>${esc(agent.model || 'auto')}</div><div class="k">Instructions</div><div style="white-space:pre-wrap">${esc(agent.instructions || '—')}</div><div class="k">Outils</div><div>${(agent.tools || []).map((tool) => `<span class="badge mono">${esc(tool)}</span>`).join(' ')}</div><div class="k">Limites</div><div>${esc(JSON.stringify(agent.limits))}</div><div class="k">Consommation</div><div>${agent.stats.tokens_input + agent.stats.tokens_output} tokens · $${(agent.stats.estimated_cost_usd || 0).toFixed(4)}</div></div>`;
  openModal({ title: 'Agent', body, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn" onclick="S.activateAgent('${id}')">Activer</button><button class="btn primary" onclick="S.openAgentRun('${id}')">Tester</button>` });
}

async function activateAgent(id) {
  try { await api(`/agents/${id}/activate`, { method: 'POST', body: {} }); toast('Agent activé.', 'success'); closeModal(); await loadAgents(); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}

async function openAgentRun(id) {
  const agent = state.agents.find((a) => a.id === id) || await api(`/agents/${id}`);
  openModal({ title: `Tester ${agent.name}`, body: `<div class="field"><label>Message</label><textarea class="textarea" id="test-prompt" placeholder="Donnez un objectif concret à l’agent…"></textarea></div><div id="test-result"></div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn primary" onclick="S.runAgentTest('${id}')">Exécuter</button>` });
}
async function runAgentTest(id) {
  const prompt = $('#test-prompt').value.trim();
  if (!prompt) return toast('Écrivez un message.', 'error');
  $('#test-result').innerHTML = '<div class="muted small mt">Exécution en cours…</div>';
  try {
    const result = await api(`/agents/${id}/run`, { method: 'POST', body: { prompt } });
    $('#test-result').innerHTML = `<div class="divider"></div><div class="row">${badge(result.status)}<span class="badge mono">${shortId(result.execution_id)}</span></div><div class="code mt">${esc(result.content || result.error || '')}</div>${result.approval ? `<div class="badge warning mt">Approbation requise : ${esc(result.approval.action)}</div>` : ''}`;
    await loadAgents();
  } catch (error) { $('#test-result').innerHTML = `<div class="badge danger mt">${esc(error.message)}</div>`; }
}

// ---------------------------------------------------------------- teams
async function loadTeams() { state.teams = (await api('/teams')).teams || []; }
async function renderTeams(root) {
  await Promise.all([loadTeams(), loadAgents()]);
  const agents = state.agents.filter((a) => a.status !== 'archived');
  root.innerHTML = `<div class="page-head"><div><h2>Équipes</h2><p>Une équipe regroupe un orchestrateur et des membres. Les droits restent individuels : un membre ne reçoit pas automatiquement les permissions de ses collègues.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openTeamModal()">Créer une équipe</button></div></div>
    <div class="grid cols-3">${state.teams.length ? state.teams.map((team) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(team.name)}</div><div class="spacer"></div><span class="badge">${team.member_ids.length} membres</span></div><p class="small muted">${esc(team.description || 'Aucune description.')}</p><div class="small">Orchestrateur : ${esc(agents.find((a) => a.id === team.orchestrator_id)?.name || shortId(team.orchestrator_id))}</div><div class="row wrap mt">${team.member_ids.map((id) => `<button class="badge mono pointer" onclick="S.openAgentMessage('${id}')">${esc(agents.find((a) => a.id === id)?.name || shortId(id))} ✉</button>`).join('')}</div><div class="row mt"><button class="btn small" onclick="S.openTeamModal('${team.id}')">Modifier</button><div class="spacer"></div><button class="btn danger small" onclick="S.deleteTeam('${team.id}')">Supprimer</button></div></div>`).join('') : `<div class="card"><div class="empty"><h3>Aucune équipe</h3><p>Composez une équipe de recherche, de développement ou d’analyse.</p></div></div>`}</div>`;
}
async function openAgentMessage(id) {
  const agent = state.agents.find((a) => a.id === id);
  const data = await api(`/agents/${id}/messages`);
  const messages = data.messages || [];
  openModal({ title: `Messages — ${agent?.name || shortId(id)}`, body: `<div class="small muted">Les messages non lus seront injectés dans le prochain prompt de l’agent.</div><div class="card mt" style="max-height:220px;overflow:auto">${messages.length ? messages.map((m) => `<div class="row" style="padding:6px 0;border-bottom:1px solid var(--border)"><div><div class="small mono">${esc(m.from_agent_id)} → ${esc(m.to_agent_id)}</div><div>${esc(m.body)}</div></div><div class="spacer"></div><span class="badge ${m.read ? '' : 'warning'}">${m.read ? 'lu' : 'non lu'}</span></div>`).join('') : '<p class="small muted">Aucun message.</p>'}</div><div class="field mt"><label>Nouveau message</label><textarea class="textarea" id="agent-message-body" placeholder="Message pour cet agent…"></textarea></div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button><button class="btn primary" onclick="S.sendAgentMessage('${id}')">Envoyer</button>` });
}
async function sendAgentMessage(id) {
  const body = $('#agent-message-body').value.trim();
  if (!body) return toast('Message vide.', 'error');
  try { await api(`/agents/${id}/messages`, { method: 'POST', body: { body } }); toast('Message envoyé.', 'success'); await openAgentMessage(id); }
  catch (error) { toast(error.message, 'error'); }
}
async function openTeamModal(id = null) {
  await loadAgents();
  const team = id ? state.teams.find((t) => t.id === id) : null;
  const agents = state.agents.filter((a) => a.status !== 'archived');
  openModal({
    title: team ? 'Modifier l’équipe' : 'Créer une équipe',
    body: `<div class="field"><label>Nom</label><input class="input" id="team-name" value="${esc(team?.name || '')}"></div><div class="field"><label>Description</label><textarea class="textarea" id="team-desc">${esc(team?.description || '')}</textarea></div><div class="field"><label>Orchestrateur</label><select class="select" id="team-orchestrator">${agents.map((a) => `<option value="${esc(a.id)}" ${team?.orchestrator_id === a.id ? 'selected' : ''}>${esc(a.name)}</option>`).join('')}</select></div><div class="field"><label>Membres</label><div class="checks">${agents.map((a) => `<label class="check"><input type="checkbox" class="team-member" value="${esc(a.id)}" ${team?.member_ids?.includes(a.id) ? 'checked' : ''}>${esc(a.name)}</label>`).join('')}</div></div><div class="field"><label>Règles de communication</label><textarea class="textarea" id="team-rules">${esc(team?.rules || '')}</textarea></div><label class="check"><input type="checkbox" id="team-shared" ${team?.shared_memory ? 'checked' : ''}> Mémoire partagée</label>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.saveTeam('${id || ''}')">Enregistrer</button>`,
  });
}
async function saveTeam(id) {
  const payload = { name: $('#team-name').value.trim(), description: $('#team-desc').value, orchestrator_id: $('#team-orchestrator').value, member_ids: $$('.team-member:checked').map((n) => n.value), rules: $('#team-rules').value, shared_memory: $('#team-shared').checked };
  if (!payload.name || !payload.orchestrator_id) return toast('Nom et orchestrateur requis.', 'error');
  try { await api(id ? `/teams/${id}` : '/teams', { method: id ? 'PUT' : 'POST', body: payload }); closeModal(); toast('Équipe enregistrée.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function deleteTeam(id) { if (!(await ask('Supprimer l’équipe', 'Cette action est définitive.', 'Supprimer', true))) return; await api(`/teams/${id}`, { method: 'DELETE' }); toast('Équipe supprimée.'); await renderPage(); }

// ---------------------------------------------------------------- missions
async function loadMissions() { state.missions = (await api('/missions?limit=200')).missions || []; }
async function renderMissions(root) {
  await Promise.all([loadMissions(), loadAgents()]);
  root.innerHTML = `<div class="page-head"><div><h2>Missions</h2><p>Un objectif devient un graphe de tâches persistant, exécuté par des agents. Les actions sensibles suspendent la mission jusqu’à approbation.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openMissionModal()">Nouvelle mission</button></div></div>
    <div class="card"><table class="table"><thead><tr><th>Mission</th><th>Mode</th><th>Statut</th><th>Créée</th><th class="right"></th></tr></thead><tbody>
    ${state.missions.length ? state.missions.map((m) => `<tr><td><div style="font-weight:500">${esc(m.title)}</div><div class="small muted">${esc((m.objective || '').slice(0, 90))}</div></td><td><span class="badge violet">${esc(m.mode)}</span></td><td>${badge(m.status)}</td><td class="muted small">${relTime(m.created_at)}</td><td class="right"><button class="btn small" onclick="S.openMission('${m.id}')">Inspecter</button></td></tr>`).join('') : `<tr><td colspan="5">${emptyRow('Aucune mission', 'Créez une mission et laissez l’orchestrateur construire le plan.')}</td></tr>`}
    </tbody></table></div>`;
}
async function openMissionModal() {
  await loadAgents();
  const agents = state.agents.filter((a) => a.status !== 'archived');
  openModal({
    title: 'Nouvelle mission',
    body: `<div class="field"><label>Titre</label><input class="input" id="mission-title" placeholder="Veille concurrentielle"></div><div class="field"><label>Objectif</label><textarea class="textarea" id="mission-objective" placeholder="Décrivez le résultat attendu, les sources et les contraintes."></textarea></div><div class="form-grid"><div class="field"><label>Mode</label><select class="select" id="mission-mode"><option value="balanced">Balanced</option><option value="fast">Fast</option><option value="deep">Deep</option><option value="research">Research</option><option value="precision">Precision</option><option value="economical">Economical</option></select></div><div class="field"><label>Budget (USD)</label><input class="input" id="mission-budget" type="number" min="0" step="0.5" value="5"></div></div><div class="field"><label>Agents</label><div class="checks">${agents.map((a) => `<label class="check"><input type="checkbox" class="mission-agent" value="${esc(a.id)}">${esc(a.name)}</label>`).join('')}</div><div class="hint">Laissez vide pour utiliser tous les agents ayant un modèle.</div></div><label class="check"><input type="checkbox" id="mission-plan" checked> Planifier immédiatement</label>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createMission()">Créer</button>`,
  });
}
async function createMission() {
  const payload = { title: $('#mission-title').value.trim(), objective: $('#mission-objective').value.trim(), mode: $('#mission-mode').value, budget_usd: Number($('#mission-budget').value || 5), agent_ids: $$('.mission-agent:checked').map((n) => n.value), plan: $('#mission-plan').checked };
  if (!payload.title || !payload.objective) return toast('Titre et objectif requis.', 'error');
  try { const result = await api('/missions', { method: 'POST', body: payload }); closeModal(); toast(result.planned ? 'Mission planifiée.' : 'Mission créée.', 'success'); await loadMissions(); await renderPage(); if (result.mission) await openMission(result.mission.id); }
  catch (error) { toast(error.message, 'error'); }
}
async function openMission(id) {
  const data = await api(`/missions/${id}`);
  const m = data.mission;
  const tasks = data.tasks || [];
  const canStart = ['planning', 'ready', 'paused'].includes(m.status);
  const waiting = tasks.find((t) => t.status === 'waiting_approval');
  const executionId = waiting?.output?.execution_id;
  openModal({
    title: m.title, wide: true,
    body: `<div class="row wrap">${badge(m.status)}<span class="badge violet">${esc(m.mode)}</span><span class="badge mono">${shortId(m.id)}</span><span class="spacer"></span><span class="muted small">${fmtDate(m.created_at)}</span></div>
      <p class="mt">${esc(m.objective)}</p>
      ${m.plan ? `<div class="card pad"><div class="small muted">Plan</div><p class="small">${esc(m.plan.rationale || '')}</p></div>` : ''}
      <div class="section-title">Tâches</div>
      <div class="list card">${tasks.length ? tasks.map((task) => `<div class="list-row"><div class="list-main"><div class="list-title">${esc(task.title)}</div><div class="list-sub">${esc(task.description || '')}</div><div class="row wrap mt">${badge(task.status)}${task.agent_id ? `<span class="badge mono">${shortId(task.agent_id)}</span>` : ''}${task.model ? `<span class="badge">${esc(task.model)}</span>` : ''}${task.required_capabilities?.length ? `<span class="badge">${esc(task.required_capabilities.join(', '))}</span>` : ''}${task.dependencies?.length ? `<span class="badge">${task.dependencies.length} dépendances</span>` : ''}</div></div><div class="list-actions"><button class="btn ghost small" onclick="S.openTaskOutput('${id}','${task.id}')">Sortie</button></div></div>`).join('') : emptyRow('Pas encore de plan', 'Planifiez la mission pour générer le graphe de tâches.')}</div>
      ${m.report ? `<div class="section-title">Rapport</div><div class="card pad"><div style="white-space:pre-wrap">${esc(m.report.summary)}</div>${m.report.verification?.length ? `<div class="row wrap mt">${m.report.verification.map((v) => `<span class="badge ${v.state === 'verified' ? 'success' : v.state === 'failed' ? 'danger' : 'warning'}">${esc(v.state)}</span>`).join('')}</div>` : ''}${m.report.warnings?.length ? `<div class="small muted mt">${m.report.warnings.map((w) => esc(w)).join('<br>')}</div>` : ''}</div>` : ''}`,
    footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>${m.status === 'planning' ? `<button class="btn violet" onclick="S.planMission('${id}')">Planifier</button>` : ''}${canStart ? `<button class="btn primary" onclick="S.startMission('${id}')">Démarrer</button>` : ''}${m.status === 'running' ? `<button class="btn" onclick="S.recoverMission('${id}')">Récupérer</button>` : ''}${executionId ? `<button class="btn primary" onclick="S.resumeMission('${id}','${executionId}')">Reprendre</button>` : ''}${['failed','paused'].includes(m.status) && m.plan ? `<button class="btn" onclick="S.replanMission('${id}')">Replanifier</button>` : ''}<button class="btn" onclick="S.openMissionIntelligence('${id}')">Intelligence</button>${m.plan && !tasks.some((task) => task.inputs?.reviewer) && ['planning','ready','paused'].includes(m.status) ? `<button class="btn" onclick="S.addMissionReview('${id}')">Revue</button>` : ''}<button class="btn danger" onclick="S.cancelMission('${id}')">Annuler</button>`,
  });
}
async function replanMission(id) {
  try {
    const result = await api(`/missions/${id}/replan`, { method: 'POST', body: {} });
    toast(`Mission replanifiée : ${result.tasks?.length || 0} tâche(s), tâches terminées conservées.`, 'success');
    closeModal();
    await renderPage();
    await openMission(id);
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function addMissionReview(id) {
  try {
    const result = await api(`/missions/${id}/review`, { method: 'POST', body: {} });
    toast(
      result.self_review
        ? 'Tâche de revue ajoutée — auto-revue : aucun autre agent disponible.'
        : 'Tâche de revue indépendante ajoutée.',
      'success',
    );
    closeModal();
    await renderPage();
    await openMission(id);
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function openMissionIntelligence(id) {
  let missionData;
  try {
    missionData = await api(`/missions/${id}`);
  } catch (error) {
    toast(error.message, 'error');
    return;
  }
  const m = missionData.mission || {};
  const safe = (promise) => promise.catch((error) => ({ error: error.message }));
  const [specData, plansData, verificationsData, timelineData] = await Promise.all([
    safe(api(`/missions/${id}/spec`)),
    safe(api(`/missions/${id}/plans`)),
    safe(api(`/missions/${id}/verifications`)),
    safe(api(`/missions/${id}/timeline?limit=200`)),
  ]);
  const spec = specData.spec || {};
  const lists = (value) => (Array.isArray(value) && value.length ? value.map((item) => `<span class="badge">${esc(String(item))}</span>`).join(' ') : '<span class="muted small">—</span>');
  const specSection = specData.error
    ? `<div class="small" style="color:var(--danger)">Spécification indisponible : ${esc(specData.error)}</div>`
    : `<div class="row wrap"><span class="badge violet">${esc(spec.intent || '?')}</span><span class="badge">${esc(spec.complexity || '?')}</span><span class="badge">${esc(String(spec.estimated_steps ?? '?'))} étapes</span><span class="badge">autonomie ${esc(spec.autonomy || '?')}</span></div>
      <div class="kv mt"><div class="k">Capacités requises</div><div>${lists(spec.required_capabilities)}</div>
      <div class="k">Critères de réussite</div><div class="small">${(spec.success_criteria || []).map((item) => esc(item)).join('<br>') || '—'}</div>
      <div class="k">Contraintes</div><div class="small">${(spec.constraints || []).map((item) => esc(item)).join('<br>') || '—'}</div>
      <div class="k">Risques</div><div class="small">${(spec.risks || []).map((item) => esc(item)).join('<br>') || '—'}</div>
      <div class="k">Informations manquantes</div><div class="small">${(spec.missing_information || []).map((item) => esc(item)).join('<br>') || '—'}</div>
      <div class="k">Hypothèses</div><div class="small">${(spec.assumptions || []).map((item) => esc(item)).join('<br>') || '—'}</div></div>`;
  const versions = plansData.versions || [];
  const plansSection = plansData.error
    ? `<div class="small" style="color:var(--danger)">Plans indisponibles : ${esc(plansData.error)}</div>`
    : versions.length
      ? versions.map((version) => {
        const selection = version.plan?.selection || {};
        const agents = selection.agents || [];
        const coverage = selection.coverage || [];
        return `<div class="card pad mt"><div class="row"><span class="badge success">v${esc(String(version.version))}</span><span class="mono small">${esc(version.source)}</span><span class="spacer"></span><span class="small muted">${esc(String(version.estimated_tokens))} tokens estimés</span></div>
          <div class="small muted mt">${esc(version.rationale || '')}</div>
          <div class="section-title">Sélection d’agents</div>
          ${agents.length ? agents.map((agent) => `<div class="row small"><span class="badge ${agent.score > 0 ? 'accent' : ''}">${esc(String(agent.score))}</span><span>${esc(agent.name)}</span><span class="muted">${esc(agent.role || '')}</span><span class="spacer"></span><span class="small muted">${esc((agent.reasons || []).join(' · ').slice(0, 160))}</span></div>`).join('') : '<div class="muted small">Aucune sélection enregistrée.</div>'}
          <div class="section-title">Couverture des capacités</div>
          <div class="row wrap">${coverage.map((item) => `<span class="badge ${item.covered ? 'success' : 'danger'}">${esc(item.capability)}${item.covered ? '' : ' (absente)'}</span>`).join(' ') || '<span class="muted small">—</span>'}</div>
          ${selection.route?.reason ? `<div class="small muted mt">Route : ${esc(selection.route.reason)}</div>` : ''}</div>`;
      }).join('')
      : '<div class="muted small">Aucune version de plan persistée (mission non planifiée).</div>';
  const verifications = verificationsData.verifications || [];
  const verificationsSection = verificationsData.error
    ? `<div class="small" style="color:var(--danger)">Vérifications indisponibles : ${esc(verificationsData.error)}</div>`
    : verifications.length
      ? verifications.map((row) => {
        const evidence = row.evidence?.evidence || [];
        return `<div class="card pad mt"><div class="row wrap"><span class="badge ${row.state === 'verified' ? 'success' : row.state === 'failed' ? 'danger' : 'warning'}">${esc(row.state)}</span><span class="small muted">${esc(row.task_id ? 'tâche ' + shortId(row.task_id) : 'mission')}</span><span class="spacer"></span><span class="small muted">${relTime(row.created_at)}</span></div>
          <div class="small mt">${esc(row.reason)}</div>
          ${evidence.map((item) => `<div class="small mono ${item.ok ? '' : 'muted'}" style="color:${item.ok ? 'inherit' : 'var(--danger)'}">${item.ok ? '✓' : '✗'} ${esc(item.kind)} — ${esc(item.detail)}</div>`).join('')}</div>`;
      }).join('')
      : '<div class="muted small">Aucune vérification persistée.</div>';
  const items = timelineData.items || [];
  const timelineSection = timelineData.error
    ? `<div class="small" style="color:var(--danger)">Timeline indisponible : ${esc(timelineData.error)}</div>`
    : items.length
      ? items.slice(-80).map((item) => {
        let detail = '';
        if (item.kind === 'plan.version') detail = `v${item.detail?.version} · ${item.detail?.source_label || ''}`;
        else if (item.kind === 'verification') detail = `${item.detail?.state} — ${item.detail?.reason || ''}`;
        else if (item.kind === 'repair') detail = `${item.detail?.strategy} · ${item.detail?.outcome || 'en cours'}`;
        else detail = item.detail?.status || item.detail?.summary || item.detail?.error || (typeof item.detail === 'object' ? JSON.stringify(item.detail).slice(0, 120) : String(item.detail || ''));
        return `<div class="row small" style="padding:3px 0;border-bottom:1px solid var(--line)"><span class="mono small muted" style="min-width:80px">${relTime(item.at)}</span><span class="badge">${esc(item.kind)}</span><span class="small">${esc(String(detail).slice(0, 200))}</span></div>`;
      }).join('')
      : '<div class="muted small">Aucun événement.</div>';
  openModal({
    title: `Intelligence — ${m.title || ''}`,
    wide: true,
    body: `<div class="section-title">Spécification de l’objectif</div><div class="card pad">${specSection}</div>
      <div class="section-title">Versions de plan</div>${plansSection}
      <div class="section-title">Vérifications et preuves</div>${verificationsSection}
      <div class="section-title">Timeline</div><div class="card pad">${timelineSection}</div>
      <p class="small muted mt">Toutes ces données proviennent des lignes persistées par le moteur réel ; aucune n’est calculée pour l’affichage.</p>`,
    footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>`,
  });
}

async function openTaskOutput(missionId, taskId) {
  const full = await api(`/missions/${missionId}`);
  const task = full.tasks.find((t) => t.id === taskId);
  openModal({ title: task?.title || 'Sortie', body: `<div class="code">${esc(JSON.stringify(task?.output ?? task?.error ?? {}, null, 2))}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>` });
}
async function planMission(id) {
  try { await api(`/missions/${id}/plan`, { method: 'POST', body: {} }); toast('Plan généré.', 'success'); closeModal(); await renderPage(); await openMission(id); }
  catch (error) { toast(error.message, 'error'); }
}
async function startMission(id) {
  try { const result = await api(`/missions/${id}/start`, { method: 'POST', body: {} }); toast(result.status === 'waiting_approval' ? 'Mission en attente d’approbation.' : 'Mission démarrée.', result.status === 'waiting_approval' ? 'error' : 'success'); closeModal(); await renderPage(); if (result.status !== 'failed') await openMission(id); }
  catch (error) { toast(error.message, 'error'); }
}
async function resumeMission(id, executionId) {
  try { const result = await api(`/missions/${id}/resume`, { method: 'POST', body: { execution_id: executionId } }); toast('Mission reprise.', 'success'); closeModal(); await renderPage(); await openMission(id); }
  catch (error) { toast(error.message, 'error'); }
}

async function recoverMission(id) {
  try { const result = await api(`/missions/${id}/recover`, { method: 'POST', body: {} }); toast(result.status === 'failed' ? 'Mission interrompue : revue manuelle requise.' : 'Mission récupérée.', result.status === 'failed' ? 'error' : 'success'); closeModal(); await renderPage(); await openMission(id); }
  catch (error) { toast(error.message, 'error'); }
}

async function cancelMission(id) {
  if (!(await ask('Annuler la mission', 'Les tâches en cours seront marquées annulées.', 'Annuler la mission', true))) return;
  try { await api(`/missions/${id}/cancel`, { method: 'POST', body: {} }); toast('Mission annulée.'); closeModal(); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}

// ---------------------------------------------------------------- approvals
async function renderApprovals(root) {
  const pending = (await api('/approvals?status=pending')).approvals || [];
  const history = (await api('/approvals?limit=50')).approvals || [];
  state.approvals = pending;
  root.innerHTML = `<div class="page-head"><div><h2>Approbations</h2><p>Chaque action est liée à une empreinte SHA-256 des paramètres exacts. Si un paramètre change, l’approbation devient invalide.</p></div><div class="page-actions"><button class="btn" onclick="S.renderPage()">Rafraîchir</button></div></div>
    <div class="grid cols-2">${pending.length ? pending.map((a) => `<div class="card pad"><div class="row"><div style="font-weight:600">${esc(a.action)}</div><div class="spacer"></div>${riskBadge(a.risk)}</div><div class="small muted mt">${esc(a.reason)}</div><div class="kv mt"><div class="k">Outil</div><div class="mono">${esc(a.tool)}</div><div class="k">Cible</div><div class="mono">${esc(a.target || '—')}</div><div class="k">Empreinte</div><div class="mono small">${esc(a.fingerprint)}</div><div class="k">Expire</div><div>${fmtDate(a.expires_at)}</div></div><div class="code mt">${esc(JSON.stringify(a.params, null, 2))}</div><div class="row mt"><button class="btn danger" onclick="S.decideApproval('${a.id}',false)">Refuser</button><div class="spacer"></div><button class="btn primary" onclick="S.decideApproval('${a.id}',true)">Approuver</button></div></div>`).join('') : `<div class="card" style="grid-column:1/-1"><div class="empty"><div class="icon">✓</div><h3>Aucune approbation en attente</h3><p>Les agents peuvent continuer leur travail.</p></div></div>`}</div>
    <div class="section-title">Historique</div><div class="card"><table class="table"><thead><tr><th>Action</th><th>Risque</th><th>Statut</th><th>Décidée</th></tr></thead><tbody>${history.length ? history.map((a) => `<tr><td>${esc(a.action)}<div class="small muted mono">${esc(a.tool)}</div></td><td>${riskBadge(a.risk)}</td><td>${badge(a.status)}</td><td class="small muted">${relTime(a.decided_at || a.requested_at)}</td></tr>`).join('') : `<tr><td colspan="4" class="muted">Aucune décision.</td></tr>`}</tbody></table></div>`;
}
async function decideApproval(id, approved) {
  const note = prompt(approved ? 'Note d’approbation (optionnel)' : 'Raison du refus (optionnel)') || null;
  try {
    const result = await api(`/approvals/${id}/${approved ? 'approve' : 'reject'}`, { method: 'POST', body: { note } });
    toast(approved ? 'Action approuvée et reprise.' : 'Action refusée.', approved ? 'success' : 'info');
    if (result.resumed?.error) toast(result.resumed.error, 'error');
    await renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

// ---------------------------------------------------------------- providers
async function renderProviders(root) {
  await Promise.all([loadProviders(), loadDashboard()]);
  const vault = await api('/vault/status');
  state.vault = vault;
  root.innerHTML = `<div class="page-head"><div><h2>Providers</h2><p>Les clés API sont chiffrées dans le Vault. Les capacités non disponibles sont déclarées, jamais simulées.</p></div><div class="page-actions"><button class="btn" onclick="S.openVaultUnlock()">${vault.vault?.state === 'unlocked' ? 'Vault ouvert' : 'Déverrouiller le Vault'}</button><button class="btn primary" onclick="S.openProviderModal()">Ajouter un provider</button></div></div>
    ${vault.vault?.state !== 'unlocked' ? `<div class="card pad mb" style="border-color:rgba(246,193,119,.3);background:var(--amber-soft)"><div class="row"><span class="badge warning">Vault verrouillé</span><span class="small">Les providers avec clé API ne peuvent pas être testés tant que le Vault est verrouillé.</span><div class="spacer"></div><button class="btn small" onclick="S.openVaultUnlock()">Déverrouiller</button></div></div>` : ''}
    <div class="card"><table class="table"><thead><tr><th>Nom</th><th>Type</th><th>Modèle</th><th>Statut</th><th class="right"></th></tr></thead><tbody>
    ${state.providers.length ? state.providers.map((p) => `<tr><td><div style="font-weight:500">${esc(p.name)}</div><div class="small muted mono">${esc(p.base_url)}</div></td><td><span class="badge">${esc(p.kind)}</span></td><td class="mono small">${esc(p.default_model || '—')}</td><td>${badge(p.status)}${p.last_error ? `<div class="small" style="color:var(--danger)">${esc(p.last_error.slice(0, 100))}</div>` : ''}</td><td class="right"><button class="btn small" onclick="S.testProvider('${p.id}')">Tester</button> <button class="btn danger small" onclick="S.deleteProvider('${p.id}')">Suppr.</button></td></tr>`).join('') : `<tr><td colspan="5">${emptyRow('Aucun provider', 'Commencez par Ollama en local ou un endpoint compatible OpenAI.')}</td></tr>`}
    </tbody></table></div>`;
}
async function openProviderModal() {
  const catalog = await api('/providers/catalog');
  openModal({
    title: 'Ajouter un provider',
    body: `<div class="form-grid"><div class="field"><label>Nom</label><input class="input" id="provider-name" placeholder="Ollama local"></div><div class="field"><label>Type</label><select class="select" id="provider-kind">${catalog.kinds.map((k) => `<option value="${esc(k.kind)}" data-url="${esc(k.base_url || '')}">${esc(k.kind)}</option>`).join('')}</select></div><div class="field full"><label>Base URL</label><input class="input mono" id="provider-url" placeholder="laisser vide pour l’URL par défaut"><div class="hint">Pour Ollama : http://127.0.0.1:11434/v1. Pour un endpoint OpenAI-compatible : l’URL /v1.</div></div><div class="field"><label>Modèle par défaut</label><input class="input mono" id="provider-model" placeholder="llama3.2"></div><div class="field"><label>Clé API (optionnel)</label><input class="input" id="provider-key" type="password" placeholder="stockée dans le Vault"></div><div class="field full"><label>Capacités</label><div class="checks"><label class="check"><input type="checkbox" id="cap-tools" checked> tool calling</label><label class="check"><input type="checkbox" id="cap-vision"> vision</label><label class="check"><input type="checkbox" id="cap-json" checked> sorties structurées</label></div></div></div>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createProvider()">Ajouter</button>`,
  });
  $('#provider-kind').addEventListener('change', (event) => { const url = event.target.selectedOptions[0]?.dataset.url; if (url) $('#provider-url').value = ''; });
}
async function createProvider() {
  const payload = { name: $('#provider-name').value.trim(), kind: $('#provider-kind').value, base_url: $('#provider-url').value.trim() || null, default_model: $('#provider-model').value.trim() || null, api_key: $('#provider-key').value || null, capabilities: { streaming: true, tool_calling: $('#cap-tools').checked, vision: $('#cap-vision').checked, structured_output: $('#cap-json').checked, embeddings: false, json_mode: true, max_context_tokens: 8192 } };
  if (!payload.name) return toast('Nom requis.', 'error');
  try { await api('/providers', { method: 'POST', body: payload }); closeModal(); toast('Provider ajouté.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function testProvider(id) { try { const result = await api(`/providers/${id}/test`, { method: 'POST', body: {} }); toast(`Connexion OK — ${result.models?.length || 0} modèles.`, 'success'); await renderPage(); } catch (error) { toast(error.message, 'error'); await renderPage(); } }
async function deleteProvider(id) { if (!(await ask('Supprimer le provider', 'La clé reste dans le Vault et peut être supprimée séparément.', 'Supprimer', true))) return; await api(`/providers/${id}`, { method: 'DELETE' }); toast('Provider supprimé.'); await renderPage(); }

// ---------------------------------------------------------------- vault
async function openVaultUnlock() {
  const status = await api('/vault/status');
  const initialized = status.initialized;
  openModal({
    title: initialized ? 'Déverrouiller le Vault' : 'Initialiser le Vault',
    body: `<p class="small muted">${initialized ? 'Le mot de passe dérive la clé locale (Argon2id). Il n’est jamais stocké.' : 'Choisissez une phrase secrète de 8 caractères minimum. Sans elle, les secrets sont irrécupérables.'}</p><div class="field"><label>Phrase secrète</label><input class="input" type="password" id="vault-pass"></div>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.submitVault('${initialized ? 'unlock' : 'init'}')">${initialized ? 'Déverrouiller' : 'Initialiser'}</button>`,
  });
}
async function submitVault(action) {
  const passphrase = $('#vault-pass').value;
  if (passphrase.length < 8) return toast('8 caractères minimum.', 'error');
  try { await api(`/vault/${action}`, { method: 'POST', body: { passphrase } }); closeModal(); toast('Vault déverrouillé.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function renderVault(root) {
  const status = await api('/vault/status');
  const items = (await api('/vault/items')).items || [];
  state.vault = status;
  root.innerHTML = `<div class="page-head"><div><h2>Vault</h2><p>Secrets chiffrés au repos (XChaCha20-Poly1305, clé Argon2id). Les modèles ne voient jamais les valeurs.</p></div><div class="page-actions">${status.vault?.state === 'unlocked' ? `<button class="btn" onclick="S.lockVault()">Verrouiller</button><button class="btn primary" onclick="S.openVaultItemModal()">Ajouter un secret</button>` : `<button class="btn primary" onclick="S.openVaultUnlock()">${status.initialized ? 'Déverrouiller' : 'Initialiser'}</button>`}</div></div>
    <div class="grid cols-3"><div class="card stat"><div class="label">État</div><div class="value" style="font-size:20px">${status.vault?.state === 'unlocked' ? 'Ouvert' : 'Verrouillé'}</div><div class="meta">verrouillage auto ${status.vault?.auto_lock_minutes} min</div></div><div class="card stat"><div class="label">Secrets</div><div class="value">${items.length}</div><div class="meta">références opaques</div></div><div class="card stat"><div class="label">Dernière utilisation</div><div class="value" style="font-size:16px">${status.vault?.last_used_at ? relTime(status.vault.last_used_at) : '—'}</div></div></div>
    <div class="section-title">Entrées</div><div class="card"><table class="table"><thead><tr><th>Nom</th><th>Type</th><th>Créé</th><th class="right"></th></tr></thead><tbody>${items.length ? items.map((item) => `<tr><td>${esc(item.name)}<div class="small muted mono">${shortId(item.id)}</div></td><td><span class="badge">${esc(item.kind)}</span></td><td class="small muted">${fmtDate(item.created_at)}</td><td class="right"><button class="btn small" onclick="S.revealVaultItem('${item.id}')">Révéler</button> <button class="btn danger small" onclick="S.deleteVaultItem('${item.id}')">Suppr.</button></td></tr>`).join('') : `<tr><td colspan="4">${emptyRow('Aucun secret', 'Ajoutez une clé API, un token OAuth ou un identifiant.')}</td></tr>`}</tbody></table></div>`;
}
async function openVaultItemModal() {
  openModal({ title: 'Ajouter un secret', body: `<div class="field"><label>Nom</label><input class="input" id="vault-name" placeholder="OpenAI production"></div><div class="field"><label>Type</label><select class="select" id="vault-kind"><option value="api_key">Clé API</option><option value="oauth_token">Token OAuth</option><option value="password">Mot de passe</option><option value="certificate">Certificat</option><option value="reference">Référence</option></select></div><div class="field"><label>Valeur</label><textarea class="textarea mono" id="vault-secret" placeholder="La valeur est chiffrée avant stockage."></textarea></div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.saveVaultItem()">Enregistrer</button>` });
}
async function saveVaultItem() {
  const payload = { name: $('#vault-name').value.trim(), kind: $('#vault-kind').value, secret: $('#vault-secret').value, metadata: {} };
  if (!payload.name || !payload.secret) return toast('Nom et valeur requis.', 'error');
  try { await api('/vault/items', { method: 'POST', body: payload }); closeModal(); toast('Secret enregistré.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function revealVaultItem(id) {
  const purpose = prompt('Pourquoi révéler ce secret ? (audité)');
  if (!purpose || purpose.trim().length < 3) return;
  try { const result = await api(`/vault/items/${id}/reveal`, { method: 'POST', body: { purpose } }); openModal({ title: 'Secret révélé', body: `<p class="small muted">Cette révélation est auditée. Ne collez pas cette valeur dans un prompt.</p><div class="code">${esc(result.secret)}</div>`, footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>` }); }
  catch (error) { toast(error.message, 'error'); }
}
async function deleteVaultItem(id) { if (!(await ask('Supprimer le secret', 'Les providers qui le référencent cesseront de fonctionner.', 'Supprimer', true))) return; await api(`/vault/items/${id}`, { method: 'DELETE' }); toast('Secret supprimé.'); await renderPage(); }
async function lockVault() { await api('/vault/lock', { method: 'POST', body: {} }); toast('Vault verrouillé.'); await renderPage(); }


async function renderProfiles(root) {
  await loadProfiles();
  const profiles = state.profiles || [];
  root.innerHTML = `<div class="page-head"><div><h2>Profils de modèles</h2><p>Configurations réutilisables appliquées au moment de l’exécution.</p></div><div class="page-actions"><button class="btn primary" onclick="S.openProfileModal()">Créer un profil</button></div></div>
    <div class="card"><div class="list">${profiles.length ? profiles.map((p) => `<div class="list-row"><div class="list-main"><div class="list-title">${esc(p.display_name || p.name)}</div><div class="list-sub">${esc(p.mode)} · ${esc(p.provider_id || 'routeur')} · ${esc(p.model || 'auto')} · ${(p.required_capabilities || []).map(esc).join(', ') || 'aucune capacité requise'}</div></div><div class="list-actions"><button class="btn small" onclick="S.openProfileModal('${p.id}')">Modifier</button><button class="btn small" onclick="S.duplicateProfile('${p.id}')">Dupliquer</button><button class="btn danger small" onclick="S.deleteProfile('${p.id}')">Supprimer</button></div></div>`).join('') : emptyRow('Aucun profil', 'Créez un profil réutilisable.')}</div></div>`;
}
async function openProfileModal(id = null) {
  await loadProviders();
  const profile = id ? (state.profiles || []).find((p) => p.id === id) : null;
  const providerOptions = (state.providers || []).map((p) => `<option value="${esc(p.id)}" ${profile?.provider_id === p.id ? 'selected' : ''}>${esc(p.name)}</option>`).join('');
  openModal({ title: profile ? 'Modifier le profil' : 'Créer un profil', body: `<div class="form-grid">
    <div class="field"><label>Nom technique</label><input class="input" id="profile-name" value="${esc(profile?.name || '')}"></div>
    <div class="field"><label>Nom affiché</label><input class="input" id="profile-display" value="${esc(profile?.display_name || '')}"></div>
    <div class="field"><label>Mode</label><select class="select" id="profile-mode">${['inherit','fixed','automatic','quality','speed','economy'].map((m) => `<option value="${m}" ${(profile?.mode || 'automatic') === m ? 'selected' : ''}>${m}</option>`).join('')}</select></div>
    <div class="field"><label>Provider</label><select class="select" id="profile-provider"><option value="">Routeur</option>${providerOptions}</select></div>
    <div class="field"><label>Modèle</label><input class="input" id="profile-model" value="${esc(profile?.model || '')}" placeholder="auto"></div>
    <div class="field"><label>Capacités requises</label><input class="input" id="profile-caps" value="${esc((profile?.required_capabilities || []).join(','))}" placeholder="vision,tools,long_context"></div>
    <div class="field"><label>Température</label><input class="input" id="profile-temperature" type="number" step="0.05" min="0" max="2" value="${profile?.parameters?.temperature ?? ''}" placeholder="héritée"></div>
    <div class="field"><label>Top P</label><input class="input" id="profile-top-p" type="number" step="0.05" min="0" max="1" value="${profile?.parameters?.top_p ?? ''}" placeholder="hérité"></div>
    <div class="field"><label>Max tokens</label><input class="input" id="profile-max-tokens" type="number" min="1" value="${profile?.parameters?.max_tokens ?? ''}" placeholder="hérité"></div>
    <div class="field full"><label>Description</label><input class="input" id="profile-description" value="${esc(profile?.description || '')}"></div>
  </div>`, footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.saveProfile('${id || ''}')">Enregistrer</button>` });
}
async function saveProfile(id) {
  const payload = { name: $('#profile-name').value.trim(), display_name: $('#profile-display').value.trim(), description: $('#profile-description').value.trim(), mode: $('#profile-mode').value, provider_id: $('#profile-provider').value || null, model: $('#profile-model').value.trim() || null, required_capabilities: $('#profile-caps').value.split(',').map((v) => v.trim()).filter(Boolean), fallback_models: [], min_context: 0, prefer_local: false, parameters: $('#profile-temperature').value || $('#profile-top-p').value || $('#profile-max-tokens').value ? { temperature: Number($('#profile-temperature').value || 0.3), top_p: Number($('#profile-top-p').value || 1), max_tokens: Number($('#profile-max-tokens').value || 4096), frequency_penalty: 0, presence_penalty: 0 } : null };
  if (parameterPayload.parameters) payload.parameters = parameterPayload.parameters;
  if (!payload.name) return toast('Le nom est requis.', 'error');
  try { if (id) await api(`/model-profiles/${id}`, { method: 'PUT', body: payload }); else await api('/model-profiles', { method: 'POST', body: payload }); closeModal(); toast('Profil enregistré.', 'success'); await loadProfiles(); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function duplicateProfile(id) { try { await api(`/model-profiles/${id}/duplicate`, { method: 'POST', body: {} }); toast('Profil dupliqué.', 'success'); await loadProfiles(); await renderPage(); } catch (error) { toast(error.message, 'error'); } }
async function deleteProfile(id) { if (!(await ask('Supprimer le profil', 'La suppression est refusée si des agents l’utilisent.', 'Supprimer', true))) return; try { await api(`/model-profiles/${id}`, { method: 'DELETE' }); toast('Profil supprimé.', 'success'); await loadProfiles(); await renderPage(); } catch (error) { toast(error.message, 'error'); } }


async function renderCapabilities(root) {
  const extensions = (await api('/ecosystem/extensions')).extensions || [];
  const rows = [];
  for (const extension of extensions) {
    const extensionId = extension.id || extension.manifest?.id;
    if (!extensionId) continue;
    const data = await api(`/ecosystem/extensions/${extensionId}/capabilities`).catch(() => ({ capabilities: [] }));
    for (const entry of data.capabilities || []) {
      const verification = entry.verification;
      rows.push(`<div class="list-row"><div class="list-main"><div class="list-title">${esc(entry.capability)}</div><div class="list-sub">${esc(extension.manifest.name)} · ${esc(extension.status)} · ${esc(entry.state || (verification?.verified ? 'verified' : 'unknown'))}${verification?.expires_at ? ' · expire ' + esc(verification.expires_at) : ''}${verification?.error ? ' · ' + esc(verification.error) : ''}</div></div><div class="list-actions"><button class="btn small" onclick="S.verifyCapability('${esc(extensionId)}','${esc(entry.capability)}')">Vérifier</button><button class="btn small" onclick="S.capabilityHistory('${esc(extensionId)}','${esc(entry.capability)}')">Historique</button></div></div>`);
    }
  }
  const mcpServers = (await api('/mcp/servers').catch(() => ({ servers: [] }))).servers || [];
  const mcpRows = [];
  for (const server of mcpServers) {
    const caps = await api(`/mcp/servers/${server.id}/capabilities`).catch(() => ({ capabilities: [] }));
    for (const cap of caps.capabilities || []) {
      mcpRows.push(`<div class="list-row"><div class="list-main"><div class="list-title">${esc(cap.tool)}</div><div class="list-sub">MCP ${esc(server.name)} · ${esc(cap.state)} · fingerprint ${esc((cap.schema_fingerprint || '').slice(0, 12))}…</div></div><div class="list-actions"><span class="badge">${esc(cap.executable ? 'exécutable' : 'non exécutable')}</span></div></div>`);
    }
  }
  const connectors = (await api('/connectors').catch(() => ({ connectors: [] }))).connectors || [];
  const connectorRows = [];
  for (const connector of connectors) {
    const caps = await api(`/connectors/${connector.id}/capabilities`).catch(() => ({ capabilities: [] }));
    const cap = (caps.capabilities || [])[0];
    if (!cap) continue;
    connectorRows.push(`<div class="list-row"><div class="list-main"><div class="list-title">${esc(connector.name)}</div><div class="list-sub">${esc(cap.capability)} · ${esc(cap.state)} · ${esc(cap.reason || '')}</div></div><div class="list-actions"><span class="badge">${esc(cap.executable ? 'exécutable' : 'non exécutable')}</span></div></div>`);
  }
  root.innerHTML = `<div class="page-head"><div><h2>Capacités</h2><p>Capacités déclarées, vérification, outils MCP et connecteurs — données réelles du backend.</p></div></div>
    <div class="card"><div class="section-title">Extensions</div><div class="list">${rows.length ? rows.join('') : emptyRow('Aucune capacité', 'Enregistrez une extension déclarant des capacités.')}</div></div>
    <div class="card" style="margin-top:16px"><div class="section-title">Outils MCP découverts</div><div class="list">${mcpRows.length ? mcpRows.join('') : emptyRow('Aucun outil MCP', 'Connectez un serveur MCP pour découvrir ses outils.')}</div></div>
    <div class="card" style="margin-top:16px"><div class="section-title">Connecteurs</div><div class="list">${connectorRows.length ? connectorRows.join('') : emptyRow('Aucun connecteur', 'Ajoutez un connecteur pour voir son diagnostic.')}</div></div>`;
}
function capabilityTool(capability) {
  return { 'tool.files.read': 'fs.read', 'tool.files.write': 'fs.write', 'tool.files.list': 'fs.list', 'tool.files.delete': 'fs.delete', 'tool.terminal.exec': 'shell.exec', 'tool.network.access': 'http.fetch', 'tool.mcp.execute': 'mcp.call' }[capability] || '';
}
async function verifyCapability(extensionId, capability) {
  const tool = capabilityTool(capability);
  if (!tool) return toast('Aucun outil runtime associé à cette capacité.', 'error');
  try { const result = await api(`/ecosystem/extensions/${extensionId}/capabilities/${capability}/verify`, { method: 'POST', body: { tool } }); toast(result.decision?.verified ? 'Capacité vérifiée.' : 'Vérification échouée.', result.decision?.verified ? 'success' : 'error'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function capabilityHistory(extensionId, capability) {
  try { const data = await api(`/ecosystem/extensions/${extensionId}/capabilities/${capability}/history`); const rows = (data.history || []).map((entry) => `<tr><td>${esc(entry.state)}</td><td>${esc(entry.verification_type)}</td><td class="mono small">${esc(entry.verified_at)}</td><td class="small">${esc(entry.error || '—')}</td></tr>`).join(''); openModal(`Historique ${capability}`, `<div class="table-wrap"><table><thead><tr><th>État</th><th>Type</th><th>Date</th><th>Erreur</th></tr></thead><tbody>${rows || '<tr><td colspan="4">Aucune vérification.</td></tr>'}</tbody></table></div>`); }
  catch (error) { toast(error.message, 'error'); }
}

Object.assign(S, { renderCapabilities, verifyCapability, capabilityHistory });
