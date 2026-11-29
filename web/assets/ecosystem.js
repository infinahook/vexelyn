// VEXELYN Studio — Ecosystem: app registry, connections, capabilities.
// Every control calls the real /api/v1/ecosystem endpoints; no placeholder data.


function securitySummary(apps) {
  const quarantined = apps.filter((app) => app.status === 'quarantined');
  const failed = apps.filter((app) => app.status === 'failed');
  const levels = {};
  for (const app of apps) {
    const level = app.manifest?.validation?.level || 'unverified';
    levels[level] = (levels[level] || 0) + 1;
  }
  return { quarantined, failed, levels };
}

const ecosystemFilters = { q: '', kind: '', tab: 'overview' };

async function renderEcosystem(content) {
  const overview = await api('/ecosystem/overview');
  const query = new URLSearchParams();
  if (ecosystemFilters.q) query.set('q', ecosystemFilters.q);
  if (ecosystemFilters.kind) query.set('kind', ecosystemFilters.kind);
  const apps = (await api(`/ecosystem/apps${query.toString() ? `?${query}` : ''}`)).apps || [];
  const intelligence = await api('/ecosystem/intelligence');
  const discover = await api('/ecosystem/discover');
  const drafts = (await api('/ecosystem/builder/drafts')).drafts || [];
  let agentOptions = '';
  try {
    const agents = (await api('/agents')).agents || [];
    agentOptions = agents.map((agent) => `<option value="${esc(agent.id)}">${esc(agent.name)} (${esc(agent.model || 'modèle non épinglé')})</option>`).join('');
  } catch (error) {
    agentOptions = '';
  }
  const stats = overview.apps || {};
  const security = securitySummary(apps);
  const card = (label, value, hint = '') => `
    <div class="card stat"><div class="label">${esc(label)}</div>
      <div class="value">${esc(String(value))}</div>${hint ? `<div class="meta">${esc(hint)}</div>` : ''}</div>`;
  const rows = apps.length
    ? apps.map((app) => `
      <tr>
        <td><strong>${esc(app.name)}</strong><div class="muted small">${esc(app.id)}</div></td>
        <td><span class="badge">${esc(app.kind)}</span></td>
        <td>${esc(app.version)}</td>
        <td><span class="badge ${app.status === 'failed' ? 'danger' : app.status === 'connected' ? 'ok' : ''}">${esc(app.status)}</span></td>
        <td><span class="badge ${app.connection_state === 'connected' ? 'ok' : ''}">${esc(app.connection_state)}</span></td>
        <td>${app.capabilities.length}</td>
        <td><span class="badge ${app.manifest?.validation?.level === 'certified' ? 'ok' : ''}">${esc(app.manifest?.validation?.level || 'unverified')}</span></td>
        <td class="row-actions">
          <button class="btn small" onclick="S.verifyApp('${app.id}')">Vérifier</button>
          ${app.kind === 'connector' ? `<button class="btn small" onclick="S.testApp('${app.id}')">Tester</button>` : ''}
          <button class="btn small" onclick="S.showAppCapabilities('${app.id}')">Capacités</button>
          <button class="btn small" onclick="S.toggleAppFavorite('${app.id}')">${app.favorite ? '★' : '☆'}</button>
          <button class="btn small" onclick="S.toggleApp('${app.id}', ${app.status !== 'disabled'})">${app.status === 'disabled' ? 'Activer' : 'Désactiver'}</button>
          <button class="btn small danger" onclick="S.uninstallApp('${app.id}')">Désinstaller</button>
        </td>
      </tr>`).join('')
    : '<tr><td colspan="8"><div class="empty"><h3>Aucune application</h3><p>Installez un connecteur REST ou importez une documentation OpenAPI.</p></div></td></tr>';
  const events = (overview.recent_events || []).map((event) => `
    <li><span class="muted small">${esc(new Date(event.created_at).toLocaleString())}</span>
      <strong>${esc(event.kind)}</strong> <span class="muted">${esc(event.app_id)}</span>
      ${event.detail ? `<div class="small">${esc(event.detail)}</div>` : ''}</li>`).join('');
  const tab = ecosystemFilters.tab;
  const tabs = ['overview', 'accounts', 'websocket', 'ssh', 'security', 'runtime', 'certification'];
  const tabBar = `<nav class="tabs" aria-label="Sections écosystème">${tabs.map((name) => `<button class="tab ${tab === name ? 'active' : ''}" onclick="S.switchEcosystemTab('${name}')">${esc(name)}</button>`).join('')}</nav>`;
  const overviewOnly = tab === 'overview' ? '' : 'hidden';
  content.innerHTML = `
    <div class="page-head">
      <div><h2>Écosystème</h2><p class="muted">Applications, connecteurs et capacités réellement installés dans cet espace de travail.</p></div>
      <div class="row-actions">
        <input id="eco-search" class="input" placeholder="Rechercher…" value="${esc(ecosystemFilters.q)}"
          oninput="S.applyEcosystemFilters()" style="min-width:180px">
        <select id="eco-kind" class="input" onchange="S.applyEcosystemFilters()">
          <option value="">Tous types</option>
          ${['connector', 'extension', 'plugin', 'mcp'].map((kind) => `<option value="${kind}" ${ecosystemFilters.kind === kind ? 'selected' : ''}>${kind}</option>`).join('')}
        </select>
        <button class="btn" onclick="S.openConnectorAppForm()">Connecteur REST</button>
        <button class="btn" onclick="S.openOpenApiImport()">Importer OpenAPI</button>
        <button class="btn" onclick="S.renderPage()">Actualiser</button>
      </div>
    </div>
    ${tabBar}
    <div class="grid stats mt ${overviewOnly}">
      ${card('Applications', stats.total || 0)}
      ${card('Connectées', stats.connected || 0, `${stats.connectors || 0} connecteurs`)}
      ${card('Extensions', overview.extensions || 0)}
      ${card('Plugins isolés', overview.plugins || 0)}
      ${card('Serveurs MCP', overview.mcp_servers || 0, `${overview.mcp_connected || 0} connectés`)}
      ${card('Connexions en échec', stats.failed || 0)}
    </div>
    <div class="card pad mt ${overviewOnly}">
      <h3>Applications enregistrées</h3>
      <div class="table-wrap"><table>
        <thead><tr><th>Nom</th><th>Type</th><th>Version</th><th>État</th><th>Connexion</th><th>Capacités</th><th>Vérification</th><th>Actions</th></tr></thead>
        <tbody>${rows}</tbody>
      </table></div>
    </div>
    ${tab !== 'overview' ? `<div id="ecosystem-tab" class="card pad mt"><div class="empty"><h3>Chargement…</h3><p>Les données arrivent du serveur local.</p></div></div>` : ''}
    <div class="card pad mt ${tab === 'overview' ? '' : 'hidden'}" id="ecosystem-overview"><h3>App Builder (IA)</h3>
      <p class="muted small">L’agent lit la documentation et propose un manifeste. Rien n’est installé sans acceptation explicite des permissions.</p>
      ${agentOptions
        ? `<div class="builder-grid">
             <div class="field"><label>Agent générateur</label><select id="builder-agent" class="input">${agentOptions}</select></div>
             <div class="field"><label>Documentation API</label><textarea id="builder-docs" class="textarea" rows="6" placeholder="Endpoints, méthodes, base URL, authentification…"></textarea></div>
           </div>
           <div class="row-actions mt"><button class="btn primary" onclick="S.generateBuilderDraft()">Générer un brouillon</button></div>`
        : '<p class="muted">Aucun agent disponible : créez un agent avec un modèle pour générer des connecteurs.</p>'}
      ${drafts.length ? `<h4 class="mt">Brouillons récents</h4><ul class="list">${drafts.map((draft) => `<li>
        <strong>${esc(draft.manifest?.name || draft.id)}</strong>
        <span class="badge">${esc(draft.status)}</span>
        <span class="muted small">${draft.manifest?.capabilities?.length || 0} capacité(s)</span>
        ${draft.status === 'draft' ? `<button class="btn small" onclick="S.installBuilderDraft('${draft.id}')">Installer</button>
          <button class="btn small danger" onclick="S.rejectBuilderDraft('${draft.id}')">Rejeter</button>` : ''}
      </li>`).join('')}</ul>` : '<p class="muted small">Aucun brouillon généré.</p>'}
    </div>
    <div class="card pad mt ${overviewOnly}"><h3>Découvrir</h3>
      ${(discover.entries || []).length
        ? `<div class="table-wrap"><table><thead><tr><th>Nom</th><th>Version</th><th>Source</th><th>Signature</th><th>Installé</th><th></th></tr></thead>
          <tbody>${discover.entries.map((entry) => `<tr>
            <td><strong>${esc(entry.name)}</strong><div class="muted small">${esc(entry.description || '')}</div></td>
            <td>${esc(entry.version || '—')}</td>
            <td>${entry.remote ? 'dépôt distant' : 'catalogue local'}</td>
            <td><span class="badge ${entry.signed ? 'ok' : 'danger'}">${entry.signed ? 'signé' : 'non signé'}</span></td>
            <td>${entry.installed ? 'oui' : 'non'}</td>
            <td>${entry.installed || !entry.install_allowed ? '' : `<button class="btn small" onclick="S.installFromDiscover('${entry.id}')">Installer</button>`}</td>
          </tr>`).join('')}</tbody></table></div>`
        : '<p class="muted">Aucune entrée dans le catalogue local ou les dépôts configurés. Ajoutez un plugin dans le répertoire marketplace ou rafraîchissez un dépôt depuis la page Marketplace.</p>'}
      <p class="small muted">Seuls les plugins signés sont installables ; aucun bouton n’est affiché pour les autres.</p>
    </div>
    <div class="card pad mt ${overviewOnly}"><h3>Diagnostics de l’écosystème</h3>
      ${(intelligence.issues || []).length
        ? `<ul class="list">${intelligence.issues.map((issue) => `<li><strong>${esc(issue.kind)}</strong> · ${esc(issue.app)}
            <div class="small muted">${esc(issue.detail)}</div>
            ${(intelligence.recommendations || []).some((recommendation) => recommendation.app_id === issue.app_id)
              ? `<div class="small">${intelligence.recommendations.filter((recommendation) => recommendation.app_id === issue.app_id).map((recommendation) => `→ ${esc(recommendation.reason)}`).join(' ')}</div>` : ''}
          </li>`).join('')}</ul>`
        : '<p class="muted">Aucun problème détecté. Les capacités connectées sont disponibles pour les agents autorisés.</p>'}
      <p class="small muted">Couverture : ${intelligence.coverage?.connected_capabilities || 0} capacité(s) connectée(s). Aucune installation ou élévation de privilège automatique.</p>
    </div>
    <div class="card pad mt"><h3>Connexions</h3>
      ${apps.length
        ? `<div class="table-wrap"><table><thead><tr><th>Application</th><th>Auth</th><th>Référence Vault</th><th>État</th><th>Dernière erreur</th></tr></thead>
          <tbody>${apps.map((app) => `<tr>
            <td>${esc(app.name)}</td>
            <td><span class="badge">${esc(app.auth_kind)}</span></td>
            <td>${app.manifest?.vault_ref ? 'référencée (secret non exposé)' : 'aucune'}</td>
            <td><span class="badge ${app.connection_state === 'connected' ? 'ok' : app.connection_state === 'failed' ? 'danger' : ''}">${esc(app.connection_state)}</span></td>
            <td class="small muted">${esc(app.last_error || '—')}</td>
          </tr>`).join('')}</tbody></table></div>`
        : '<p class="muted">Aucune connexion. Installez un connecteur pour en créer une.</p>'}
      <p class="small muted">Les applications API-key utilisent une référence Vault ; OAuth multi-comptes reste géré par la page Connecteurs existante. Aucun token n’est affiché.</p>
    </div>
    <div class="card pad mt ${tab === 'overview' ? '' : 'hidden'}"><h3>Sécurité & Developer</h3>
      <div class="grid two">
        <div>
          <h4>Niveaux de validation</h4>
          ${Object.keys(security.levels).length
            ? `<ul class="list">${Object.entries(security.levels).map(([level, count]) => `<li><span class="badge">${esc(level)}</span> ${count} application(s)</li>`).join('')}</ul>`
            : '<p class="muted">Aucune application enregistrée.</p>'}
          <p class="small muted">${security.quarantined.length} en quarantaine · ${security.failed.length} en échec. Aucune élévation de privilège automatique.</p>
        </div>
        <div>
          <h4>Développeurs</h4>
          <ul class="list">
            <li><code>docs/ecosystem/PLUGIN_SDK.md</code> — manifeste, connecteur, sécurité.</li>
            <li><code>examples/rest-connector.json</code>, <code>extension-manifest.json</code>, <code>plugin-manifest.json</code>.</li>
            <li>API : <code>POST /ecosystem/apps/connector</code>, <code>/from-openapi</code>, <code>/builder/draft</code>, <code>/apps/&#123;id&#125;/verify</code>, <code>/export</code>.</li>
            <li>Tests : <code>cargo test -p vexelyn-api --test apps_e2e</code>, <code>--test apps_agent_e2e</code>, <code>--test builder_e2e</code>.</li>
          </ul>
        </div>
      </div>
    </div>
    <div class="card pad mt ${tab === 'overview' ? '' : 'hidden'}"><h3>Dernières opérations</h3>${events ? `<ul class="list">${events}</ul>` : '<p class="muted">Aucune opération enregistrée.</p>'}</div>`;
  if (tab !== 'overview') {
    await renderEcosystemTab(tab, apps);
  }
}

async function renderEcosystemTab(tab, apps) {
  const root = $('#ecosystem-tab');
  if (!root) return;
  try {
    if (tab === 'accounts') {
      const connectorApps = apps.filter((app) => app.kind === 'connector');
      const groups = [];
      for (const app of connectorApps) {
        const data = await api(`/ecosystem/apps/${app.id}/accounts`);
        groups.push({ app, accounts: data.accounts || [] });
      }
      root.innerHTML = `<h3>Comptes (${groups.reduce((total, group) => total + group.accounts.length, 0)})</h3>
        ${groups.length ? groups.map((group) => `<h4>${esc(group.app.name)}</h4>
          ${group.accounts.length ? `<table><thead><tr><th>Libellé</th><th>Distant</th><th>Scopes</th><th>Statut</th><th>Défaut</th><th></th></tr></thead><tbody>
            ${group.accounts.map((item) => `<tr>
              <td>${esc(item.account.label)}</td>
              <td>${esc(item.account.remote_account_id || item.account.display_name || '—')}</td>
              <td class="small">${esc((item.account.scopes || []).join(', ') || '—')}</td>
              <td><span class="badge ${item.account.status === 'connected' ? 'ok' : ''}">${esc(item.account.status)}</span></td>
              <td>${item.account.is_default ? '★' : ''}</td>
              <td class="row-actions">
                <button class="btn small" onclick="S.setDefaultAccount('${group.app.id}','${item.account.id}')">Défaut</button>
                <button class="btn small" onclick="S.disconnectAccount('${group.app.id}','${item.account.id}')">Déconnecter</button>
                <button class="btn small danger" onclick="S.revokeAccount('${group.app.id}','${item.account.id}')">Révoquer</button>
              </td></tr>`).join('')}</tbody></table>`
              : '<p class="muted small">Aucun compte pour cette application.</p>'}`).join('')
          : '<p class="muted">Aucune application connecteur : créez-en une pour ajouter des comptes.</p>'}`;
    } else if (tab === 'websocket') {
      const data = await api('/ecosystem/websockets');
      root.innerHTML = `<h3>WebSocket (${data.count})</h3>
        <div class="row-actions"><input id="ws-url" class="input" placeholder="wss://…" style="min-width:280px">
          <button class="btn primary" onclick="S.connectWebSocket()">Connecter</button></div>
        ${data.sessions.length ? `<table><thead><tr><th>URL</th><th>Statut</th><th>Envoyés</th><th>Reçus</th><th>Erreur</th><th></th></tr></thead><tbody>
          ${data.sessions.map((session) => `<tr><td class="small mono">${esc(session.url)}</td>
            <td><span class="badge">${esc(session.status)}</span></td><td>${session.messages_sent}</td><td>${session.messages_received}</td>
            <td class="small muted">${esc(session.last_error || '—')}</td>
            <td class="row-actions"><button class="btn small" onclick="S.sendWebSocket('${session.id}')">Envoyer</button>
              <button class="btn small" onclick="S.receiveWebSocket('${session.id}')">Recevoir</button>
              <button class="btn small danger" onclick="S.closeWebSocket('${session.id}')">Fermer</button></td></tr>`).join('')}</tbody></table>`
          : '<p class="muted">Aucune session WebSocket. La connexion exige une approbation selon la politique.</p>'}`;
    } else if (tab === 'ssh') {
      const data = await api('/ecosystem/ssh/hosts');
      root.innerHTML = `<h3>SSH (${data.count})</h3>
        <div class="row-actions"><button class="btn primary" onclick="S.openSshHostForm()">Nouvel hôte</button></div>
        ${data.hosts.length ? `<table><thead><tr><th>Hôte</th><th>Utilisateur</th><th>Clé</th><th>known_hosts</th><th>Commandes</th><th></th></tr></thead><tbody>
          ${data.hosts.map((host) => `<tr><td>${esc(host.label)}<div class="muted small">${esc(host.host)}:${host.port}</div></td>
            <td>${esc(host.username)}</td><td>${host.key_configured ? 'Vault' : 'absente'}</td>
            <td>${host.known_hosts_configured ? 'configuré' : 'absent'}</td>
            <td class="small">${esc((host.allowed_commands || []).join(', '))}</td>
            <td class="row-actions"><button class="btn small" onclick="S.execSsh('${host.id}')">Exécuter</button>
              <button class="btn small" onclick="S.showSshHistory('${host.id}')">Historique</button>
              <button class="btn small danger" onclick="S.deleteSshHost('${host.id}')">Supprimer</button></td></tr>`).join('')}</tbody></table>`
          : '<p class="muted">Aucun hôte SSH. known_hosts et clé Vault obligatoires.</p>'}`;
    } else if (tab === 'security') {
      const scans = [];
      for (const app of apps) {
        const data = await api(`/ecosystem/apps/${app.id}/scans`);
        for (const scan of data.scans || []) scans.push({ app, scan });
      }
      scans.sort((left, right) => String(right.scan.created_at).localeCompare(String(left.scan.created_at)));
      const advisories = await api('/ecosystem/security/advisories');
      root.innerHTML = `<h3>Security Center</h3>
        <div class="row-actions"><button class="btn primary" onclick="S.openAnalyzeForm()">Analyser une application</button></div>
        <p class="small muted">${advisories.advisories.length} avis local(aux). Analyse par motifs et lockfiles, hors ligne.</p>
        ${scans.length ? `<table><thead><tr><th>Application</th><th>Date</th><th>Score</th><th>Décision</th><th></th></tr></thead><tbody>
          ${scans.map(({ app, scan }) => `<tr><td>${esc(app.name)}</td><td class="small">${esc(new Date(scan.created_at).toLocaleString())}</td>
            <td>${Number(scan.score).toFixed(0)}</td><td><span class="badge ${scan.decision === 'block' ? 'danger' : scan.decision === 'allow' ? 'ok' : ''}">${esc(scan.decision)}</span></td>
            <td><button class="btn small" onclick="S.showScan('${app.id}','${scan.id}')">Rapport</button></td></tr>`).join('')}</tbody></table>`
          : '<p class="muted">Aucune analyse enregistrée.</p>'}`;
    } else if (tab === 'runtime') {
      const data = await api('/plugins');
      const plugins = data.plugins || [];
      root.innerHTML = `<h3>Runtime Monitor</h3>
        ${plugins.length ? `<table><thead><tr><th>Plugin</th><th>Profil</th><th>Statut</th><th>Quotas appliqués</th><th>Sandbox</th></tr></thead><tbody>
          ${plugins.map((plugin) => `<tr><td>${esc(plugin.name)}</td><td>${esc(plugin.profile || '—')}</td>
            <td><span class="badge">${esc(plugin.status)}</span></td>
            <td class="small">RAM ${esc(String(plugin.enforced?.max_memory_mb ?? '—'))} Mo · CPU ${esc(String(plugin.enforced?.max_cpu_seconds ?? '—'))} s · init ${esc(String(plugin.enforced?.init_timeout_seconds ?? '—'))} s · runtime ${esc(String(plugin.enforced?.max_runtime_seconds ?? '∞'))} s</td>
            <td>${esc(plugin.sandbox)}<div class="muted small">${esc(plugin.enforced?.mechanism || '')}</div></td></tr>`).join('')}</tbody></table>`
          : '<p class="muted">Aucun plugin installé.</p>'}
        <p class="small muted">Les quotas affichés sont ceux réellement appliqués (prlimit + bubblewrap), pas seulement configurés.</p>`;
    } else if (tab === 'certification') {
      root.innerHTML = `<h3>Certification</h3>
        ${apps.length ? `<table><thead><tr><th>Application</th><th>Validation</th><th>Analyse</th><th>Quarantaine</th></tr></thead><tbody>
          ${apps.map((app) => {
            const validation = app.manifest?.validation?.level || 'unverified';
            const security = app.manifest?.security;
            return `<tr><td>${esc(app.name)}</td>
              <td><span class="badge">${esc(validation)}</span></td>
              <td>${security ? `<span class="badge ${security.decision === 'block' ? 'danger' : 'ok'}">${esc(security.level || security.decision)}</span><div class="muted small">score ${esc(String(security.score ?? '—'))}</div>` : '<span class="muted">aucune</span>'}</td>
              <td>${app.status === 'quarantined' ? '<span class="badge danger">quarantined</span>' : '—'}</td></tr>`;
          }).join('')}</tbody></table>`
          : '<p class="muted">Aucune application enregistrée.</p>'}
        <p class="small muted">Un niveau n’est affiché que s’il a été réellement obtenu par les contrôles exécutés.</p>`;
    }
  } catch (error) {
    root.innerHTML = `<p class="muted">Erreur de chargement : ${esc(error.message)}</p>`;
  }
}

function switchEcosystemTab(tab) {
  ecosystemFilters.tab = tab;
  S.renderPage();
}

async function setDefaultAccount(appId, accountId) {
  try { await api(`/ecosystem/apps/${appId}/accounts/${accountId}/default`, { method: 'POST', body: {} }); toast('Compte par défaut mis à jour.', 'success'); await S.renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function disconnectAccount(appId, accountId) {
  try { await api(`/ecosystem/apps/${appId}/accounts/${accountId}/disconnect`, { method: 'POST', body: {} }); toast('Compte déconnecté, secret supprimé.', 'success'); await S.renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function revokeAccount(appId, accountId) {
  try { await api(`/ecosystem/apps/${appId}/accounts/${accountId}/revoke`, { method: 'POST', body: {} }); toast('Compte révoqué.', 'success'); await S.renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function connectWebSocket() {
  try {
    const url = $('#ws-url').value.trim();
    if (!url) throw new Error('URL requise');
    const result = await api('/ecosystem/websockets', { method: 'POST', body: { url } });
    toast(`Session ${result.session.status}.`, 'success');
    await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}
async function sendWebSocket(id) {
  const message = prompt('Message à envoyer :');
  if (!message) return;
  try { await api(`/ecosystem/websockets/${id}/send`, { method: 'POST', body: { message } }); toast('Message envoyé.', 'success'); await S.renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function receiveWebSocket(id) {
  try {
    const data = await api(`/ecosystem/websockets/${id}/receive`, { method: 'POST', body: { timeout_ms: 1500, limit: 10 } });
    openModal({ title: 'Messages reçus', body: `<pre class="mono small">${esc(JSON.stringify(data.messages, null, 2))}</pre>`, footer: '<button class="btn" onclick="S.closeModal()">Fermer</button>' });
  } catch (error) { toast(error.message, 'error'); }
}
async function closeWebSocket(id) {
  try { await api(`/ecosystem/websockets/${id}/close`, { method: 'POST', body: {} }); toast('Session fermée.', 'success'); await S.renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
function openSshHostForm() {
  openModal({ title: 'Nouvel hôte SSH', wide: true, body: `
    <label>Libellé<input id="ssh-label"></label>
    <label>Hôte<input id="ssh-host" placeholder="serveur.exemple"></label>
    <label>Port<input id="ssh-port" value="22"></label>
    <label>Utilisateur<input id="ssh-user"></label>
    <label>known_hosts (obligatoire)<textarea id="ssh-known" rows="3" placeholder="[host]:22 ssh-ed25519 AAAA…"></textarea></label>
    <label>Commandes autorisées (une par ligne, prefixe * permis)<textarea id="ssh-commands" rows="3" placeholder="uptime&#10;journalctl *"></textarea></label>
    <label>Clé privée (écrite dans le Vault)<textarea id="ssh-key" rows="5"></textarea></label>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.createSshHost()">Créer</button>` });
}
async function createSshHost() {
  try {
    const body = { label: $('#ssh-label').value.trim(), host: $('#ssh-host').value.trim(),
      port: Number($('#ssh-port').value || 22), username: $('#ssh-user').value.trim(),
      known_hosts: $('#ssh-known').value, private_key: $('#ssh-key').value,
      allowed_commands: $('#ssh-commands').value.split('\n').map((line) => line.trim()).filter(Boolean) };
    await api('/ecosystem/ssh/hosts', { method: 'POST', body });
    toast('Hôte SSH créé.', 'success'); closeModal(); await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}
async function execSsh(id) {
  const command = prompt('Commande à exécuter (allow-list) :');
  if (!command) return;
  try {
    const result = await api(`/ecosystem/ssh/hosts/${id}/exec`, { method: 'POST', body: { command } });
    openModal({ title: 'Exécution SSH', wide: true, body: `<p>exit ${esc(String(result.exit_code))} · ${result.success ? 'succès' : 'échec'}</p><pre class="mono small">${esc(result.stdout)}${esc(result.stderr)}</pre>`, footer: '<button class="btn" onclick="S.closeModal()">Fermer</button>' });
  } catch (error) { toast(error.message, 'error'); }
}
async function showSshHistory(id) {
  try {
    const data = await api(`/ecosystem/ssh/hosts/${id}/executions`);
    openModal({ title: 'Historique SSH', wide: true, body: data.executions.length ? `<ul class="list">${data.executions.map((execution) => `<li><code>${esc(execution.command)}</code> — exit ${esc(String(execution.exit_code))} · ${esc(execution.created_at)}<div class="small muted">${esc(execution.stderr_tail || execution.error || '')}</div></li>`).join('')}</ul>` : '<p class="muted">Aucune exécution.</p>', footer: '<button class="btn" onclick="S.closeModal()">Fermer</button>' });
  } catch (error) { toast(error.message, 'error'); }
}
async function deleteSshHost(id) {
  if (!confirm('Supprimer cet hôte et sa clé Vault ?')) return;
  try { await api(`/ecosystem/ssh/hosts/${id}`, { method: 'DELETE' }); toast('Hôte supprimé.', 'success'); await S.renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
function openAnalyzeForm() {
  openModal({ title: 'Analyser une application', wide: true, body: `
    <label>Application<select id="analyze-app"></select></label>
    <label>Fichiers (JSON chemin→contenu)<textarea id="analyze-files" rows="5" placeholder='{"main.py":"os.system(...)"}'></textarea></label>
    <label>Lockfiles (JSON nom→contenu)<textarea id="analyze-locks" rows="5" placeholder='{"package-lock.json":"{...}"}'></textarea></label>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button><button class="btn primary" onclick="S.runAnalyze()">Analyser</button>` });
  api('/ecosystem/apps').then((data) => {
    const select = $('#analyze-app');
    if (select) select.innerHTML = (data.apps || []).map((app) => `<option value="${esc(app.id)}">${esc(app.name)}</option>`).join('');
  }).catch((error) => toast(error.message, 'error'));
}
async function runAnalyze() {
  try {
    const appId = $('#analyze-app').value;
    const files = JSON.parse($('#analyze-files').value || '{}');
    const lockfiles = JSON.parse($('#analyze-locks').value || '{}');
    const result = await api(`/ecosystem/apps/${appId}/analyze`, { method: 'POST', body: { files, lockfiles } });
    toast(`Décision : ${result.decision} (score ${Number(result.score).toFixed(0)}).`, result.decision === 'block' ? 'error' : 'success');
    closeModal(); await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}
async function showScan(appId, scanId) {
  try {
    const data = await api(`/ecosystem/apps/${appId}/scans/${scanId}`);
    openModal({ title: 'Rapport de sécurité', wide: true, body: `<pre class="mono small">${esc(JSON.stringify(data.scan, null, 2))}</pre>`, footer: '<button class="btn" onclick="S.closeModal()">Fermer</button>' });
  } catch (error) { toast(error.message, 'error'); }
}

function parseCapabilities(raw) {
  const value = JSON.parse(raw || '[]');
  if (!Array.isArray(value) || value.length === 0) throw new Error('au moins une capacité est requise');
  return value.map((capability) => ({
    id: String(capability.id || ''),
    method: String(capability.method || 'GET').toUpperCase(),
    path: String(capability.path || ''),
    description: String(capability.description || ''),
  }));
}

function openConnectorAppForm() {
  openModal({
    title: 'Nouveau connecteur REST',
    wide: true,
    body: `
      <p class="muted small">Les secrets éventuels sont stockés dans le Vault ; le manifeste ne contient que des références.</p>
      <label>Nom<input id="app-name" placeholder="Notes interne"></label>
      <label>URL de base<input id="app-base-url" placeholder="http://127.0.0.1:8080/api"></label>
      <label>Chemin de test (optionnel)<input id="app-test-path" placeholder="/health"></label>
      <label>Catégorie<input id="app-category" placeholder="developer"></label>
      <label>Clé API (optionnelle, Vault)<input id="app-api-key" type="password" autocomplete="off"></label>
      <label>Capacités (JSON)<textarea id="app-capabilities" rows="6">[{"id":"list_items","method":"GET","path":"/items","description":"Liste les éléments"}]</textarea></label>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button>
      <button class="btn primary" onclick="S.createConnectorApp()">Installer</button>`,
  });
}

async function createConnectorApp() {
  try {
    const body = {
      name: $('#app-name').value.trim(),
      base_url: $('#app-base-url').value.trim(),
      test_path: $('#app-test-path').value.trim() || null,
      category: $('#app-category').value.trim(),
      api_key: $('#app-api-key').value || null,
      capabilities: parseCapabilities($('#app-capabilities').value),
    };
    if (!body.name || !body.base_url) throw new Error('nom et URL de base requis');
    const created = await api('/ecosystem/apps/connector', { method: 'POST', body });
    toast(`Application « ${created.app.name} » installée.`, 'success');
    closeModal();
    await S.renderPage();
  } catch (error) {
    toast(error.message, 'error');
  }
}

function openOpenApiImport() {
  openModal({
    title: 'Générer depuis une documentation OpenAPI',
    wide: true,
    body: `
      <p class="muted small">Le manifeste est généré localement (sans modèle) à partir de <code>paths</code>, puis installé explicitement.</p>
      <label>Document JSON<textarea id="openapi-doc" rows="12" placeholder='{"openapi":"3.0.0","info":{"title":"API"},"servers":[{"url":"https://api.example.test"}],"paths":{"/items":{"get":{}}}}'></textarea></label>
      <label>URL de base (si absente du document)<input id="openapi-base" placeholder="https://api.example.test"></label>
      <label>Clé API (optionnelle, Vault)<input id="openapi-key" type="password" autocomplete="off"></label>`,
    footer: `<button class="btn" onclick="S.closeModal()">Annuler</button>
      <button class="btn primary" onclick="S.importOpenApi()">Générer et installer</button>`,
  });
}

async function importOpenApi() {
  try {
    const document = JSON.parse($('#openapi-doc').value || '{}');
    const created = await api('/ecosystem/apps/from-openapi', {
      method: 'POST',
      body: { document, base_url: $('#openapi-base').value.trim() || null, api_key: $('#openapi-key').value || null },
    });
    toast(`Connecteur généré : ${created.capabilities.length} capacité(s).`, 'success');
    closeModal();
    await S.renderPage();
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function testApp(id) {
  try {
    const result = await api(`/ecosystem/apps/${id}/test`, { method: 'POST', body: {} });
    toast(result.ok ? `Connexion vérifiée (HTTP ${result.response.status}).` : `Échec : ${result.error}`, result.ok ? 'success' : 'error');
    await S.renderPage();
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function showAppCapabilities(id) {
  try {
    const data = await api(`/ecosystem/apps/${id}/capabilities`);
    const rows = data.capabilities.length
      ? data.capabilities.map((capability) => `<li><strong>${esc(capability.id)}</strong> ${capability.method ? `<span class="badge">${esc(capability.method)} ${esc(capability.path)}</span>` : ''}
          <div class="small">outil : <code>${esc(capability.tool || '')}</code> — ${capability.executable ? 'exécutable' : 'non exécutable'} ${capability.reason ? `· ${esc(capability.reason)}` : ''}</div></li>`).join('')
      : '<li class="muted">Aucune capacité déclarée.</li>';
    openModal({
      title: 'Capacités de l’application',
      wide: true,
      body: `<p class="muted small">Connexion : ${esc(data.connected ? 'connectée' : 'non connectée')} · type : ${esc(data.kind)}</p><ul class="list">${rows}</ul>`,
      footer: `${data.kind === 'mcp' ? `<button class="btn" onclick="S.editMcpAllowList('${id}')">Modifier l’allow-list</button>` : ''}<button class="btn" onclick="S.closeModal()">Fermer</button>`,
    });
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function editMcpAllowList(id) {
  try {
    const data = await api(`/ecosystem/apps/${id}/capabilities`);
    const names = (data.capabilities || []).map((capability) => capability.id);
    const allowed = (data.capabilities || []).filter((capability) => capability.allowed !== false).map((capability) => capability.id);
    const current = (data.capabilities || []).some((capability) => capability.allowed === false) ? allowed.join(', ') : '';
    const input = prompt('Outils autorisés (noms séparés par des virgules — vide = tous) :', current);
    if (input === null) return;
    const tools = input.split(',').map((tool) => tool.trim()).filter(Boolean);
    const result = await api(`/ecosystem/apps/${id}/allowed-tools`, { method: 'POST', body: { tools } });
    toast(`Allow-list mise à jour : ${result.server.allowed_tools.length} outil(s) autorisé(s).`, 'success');
    closeModal();
    await S.renderPage();
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function generateBuilderDraft() {
  try {
    const docs = $('#builder-docs').value.trim();
    const agentId = $('#builder-agent').value;
    if (!docs || !agentId) throw new Error('agent et documentation requis');
    const result = await api('/ecosystem/builder/draft', { method: 'POST', body: { agent_id: agentId, documentation: docs } });
    openModal({
      title: 'Brouillon de connecteur',
      wide: true,
      body: `<p class="muted small">Aucune installation n’a eu lieu. Permissions demandées :</p>
        <ul class="list">${(result.permissions || []).map((permission) => `<li><code>${esc(permission)}</code></li>`).join('')}</ul>
        <label>Manifeste proposé<pre class="mono small">${esc(JSON.stringify(result.draft.manifest, null, 2))}</pre></label>`,
      footer: `<button class="btn" onclick="S.closeModal()">Fermer</button>
        <button class="btn danger" onclick="S.rejectBuilderDraft('${result.draft.id}')">Rejeter</button>
        <button class="btn primary" onclick="S.installBuilderDraft('${result.draft.id}')">Accepter et installer</button>`,
    });
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function installBuilderDraft(id) {
  try {
    const result = await api(`/ecosystem/builder/drafts/${id}/install`, { method: 'POST', body: { accept_permissions: true } });
    toast(`Connecteur « ${result.app.name} » installé après acceptation.`, 'success');
    closeModal();
    await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

async function rejectBuilderDraft(id) {
  try {
    await api(`/ecosystem/builder/drafts/${id}/reject`, { method: 'POST', body: {} });
    toast('Brouillon rejeté : aucune installation.', 'success');
    closeModal();
    await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

async function installFromDiscover(id) {
  try {
    const result = await api(`/ecosystem/discover/${encodeURIComponent(id)}/install`, { method: 'POST', body: {} });
    toast(`Plugin « ${result.plugin.name} » installé et enregistré.`, 'success');
    await S.renderPage();
  } catch (error) {
    toast(error.message, 'error');
  }
}

function applyEcosystemFilters() {
  ecosystemFilters.q = ($('#eco-search')?.value || '').trim();
  ecosystemFilters.kind = $('#eco-kind')?.value || '';
  S.renderPage();
}

async function verifyApp(id) {
  try {
    const result = await api(`/ecosystem/apps/${id}/verify`, { method: 'POST', body: {} });
    const passed = result.checks.filter((check) => check.passed).length;
    toast(`Niveau : ${result.level} (${passed}/${result.checks.length} contrôles passés).`, result.level === 'unverified' ? 'error' : 'success');
    await S.renderPage();
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function toggleAppFavorite(id) {
  try {
    await api(`/ecosystem/apps/${id}/favorite`, { method: 'POST', body: {} });
    await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

async function toggleApp(id, disable) {
  try {
    await api(`/ecosystem/apps/${id}/${disable ? 'disable' : 'enable'}`, { method: 'POST', body: {} });
    await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

async function uninstallApp(id) {
  if (!confirm('Désinstaller cette application ? Les capacités seront retirées du registre.')) return;
  try {
    const result = await api(`/ecosystem/apps/${id}/uninstall`, { method: 'POST', body: {} });
    toast(result.note, 'success');
    await S.renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

if (typeof S !== 'undefined') {
  Object.assign(S, {
    renderEcosystem, switchEcosystemTab, setDefaultAccount, disconnectAccount, revokeAccount, connectWebSocket, sendWebSocket, receiveWebSocket, closeWebSocket, openSshHostForm, createSshHost, execSsh, showSshHistory, deleteSshHost, openAnalyzeForm, runAnalyze, showScan, openConnectorAppForm, createConnectorApp, openOpenApiImport,
    importOpenApi, testApp, applyEcosystemFilters, verifyApp, installFromDiscover, generateBuilderDraft, installBuilderDraft, rejectBuilderDraft, editMcpAllowList, showAppCapabilities, toggleAppFavorite, toggleApp, uninstallApp,
  });
}
