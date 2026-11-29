const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmtDate = (value) => {
  if (!value) return '—';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '—';
  return new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' }).format(date);
};
const relTime = (value) => {
  if (!value) return '—';
  const seconds = Math.round((Date.now() - new Date(value).getTime()) / 1000);
  if (seconds < 60) return 'à l’instant';
  if (seconds < 3600) return `il y a ${Math.floor(seconds / 60)} min`;
  if (seconds < 86400) return `il y a ${Math.floor(seconds / 3600)} h`;
  return `il y a ${Math.floor(seconds / 86400)} j`;
};
const shortId = (value) => String(value || '').slice(0, 8);

const state = {
  meta: null,
  dashboard: null,
  agents: [],
  providers: [],
  profiles: [],
  tools: [],
  conversations: [],
  teams: [],
  missions: [],
  workflows: [],
  approvals: [],
  schedules: [],
  memories: [],
  docs: [],
  route: 'dashboard',
  theme: localStorage.getItem('vexelyn.theme') || 'dark',
  lang: localStorage.getItem('vexelyn.lang') || 'fr',
  chat: { agentId: null, conversationId: null, providerId: null, model: null, mode: 'auto', executionId: null, branchId: null, branches: [], branchBusy: false, messages: [], attachments: [], images: [], storedAttachments: [], live: '', activity: [], sending: false, loading: false },
  lastEvents: [],
  filePath: null,
  term: {
    sessions: [], activeId: null, splitId: null, splitDir: 'row', splitRatio: 0.5,
    dock: 'agents', dockOpen: true, fontSize: 13, maxSessions: 8,
    executions: [], selected: null, loading: false, live: [], executionsError: null,
    systemTimer: null, cargoTimer: null, processQuery: '', processTimer: null,
    devPath: null, gitStatus: null, history: [], historyTimer: null,
  },
  browser: { sessions: [], current: null, observation: null },
  computer: { sessions: [], current: null },
  mcp: { servers: [] },
  connectors: { items: [] },
  plugins: { items: [], keys: [], revoked: [], revokedChecksums: [] },
  notifications: { channels: [], items: [], deliveries: [] },
  marketplace: { entries: [], root: '' },
  i18n: {
    fr: { dashboard: 'Tableau de bord', assistant: 'Assistant', conversations: 'Conversations', agents: 'Agents', teams: 'Équipes', missions: 'Missions', workflows: 'Workflows', approvals: 'Approbations', scheduler: 'Planification', executions: 'Exécutions', providers: 'Providers', vault: 'Vault', memory: 'Mémoire', knowledge: 'Connaissances', usage: 'Consommation', settings: 'Réglages', audit: 'Audit', policies: 'Politiques' },
    en: { dashboard: 'Dashboard', assistant: 'Assistant', conversations: 'Conversations', agents: 'Agents', teams: 'Teams', missions: 'Missions', workflows: 'Workflows', approvals: 'Approvals', scheduler: 'Scheduler', executions: 'Executions', providers: 'Providers', vault: 'Vault', memory: 'Memory', knowledge: 'Knowledge', usage: 'Usage', settings: 'Settings', audit: 'Audit', policies: 'Policies' },
  },
};

function t(key) { return state.i18n[state.lang]?.[key] || state.i18n.fr[key] || key; }

async function api(path, options = {}) {
  const response = await fetch(`/api/v1${path}`, {
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
    ...options,
    body: options.body === undefined ? undefined : JSON.stringify(options.body),
  });
  const text = await response.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch { data = text; }
  if (!response.ok) {
    const message = data?.error?.message || data?.message || `HTTP ${response.status}`;
    if (response.status === 401) {
      document.body.innerHTML = `<div class="empty" style="padding-top:20vh"><h3>Session VEXELYN expirée</h3><p>Rechargez la page depuis le serveur local.</p></div>`;
    }
    throw new Error(message);
  }
  return data;
}

function toast(message, kind = 'info') {
  let stack = $('#toasts');
  if (!stack) { stack = document.createElement('div'); stack.id = 'toasts'; stack.className = 'toast-stack'; document.body.appendChild(stack); }
  const node = document.createElement('div');
  node.className = `toast ${kind}`;
  node.textContent = message;
  stack.appendChild(node);
  setTimeout(() => { node.style.opacity = '0'; node.style.transition = 'opacity .3s'; }, 4200);
  setTimeout(() => node.remove(), 4700);
}

function openModal({ title, body, footer = '', wide = false }) {
  closeModal();
  const overlay = document.createElement('div');
  overlay.className = 'modal-backdrop';
  overlay.id = 'modal-overlay';
  overlay.innerHTML = `<div class="modal ${wide ? 'wide' : ''}" role="dialog" aria-modal="true">
    <div class="modal-head"><h3>${esc(title)}</h3><div class="spacer"></div><button class="btn ghost small" onclick="S.closeModal()">✕</button></div>
    <div class="modal-body">${body}</div>
    ${footer ? `<div class="modal-foot">${footer}</div>` : ''}
  </div>`;
  overlay.addEventListener('mousedown', (event) => { if (event.target === overlay) closeModal(); });
  document.body.appendChild(overlay);
  setTimeout(() => overlay.querySelector('input,textarea,select')?.focus(), 30);
}
function closeModal() { $('#modal-overlay')?.remove(); }

function ask(title, message, confirmLabel = 'Confirmer', danger = false) {
  return new Promise((resolve) => {
    openModal({
      title,
      body: `<p>${esc(message)}</p>`,
      footer: `<button class="btn" onclick="S.closeModal();S._resolveAsk(false)">Annuler</button>
               <button class="btn ${danger ? 'danger' : 'primary'}" onclick="S.closeModal();S._resolveAsk(true)">${esc(confirmLabel)}</button>`,
    });
    state._askResolve = resolve;
  });
}
function _resolveAsk(value) { state._askResolve?.(value); state._askResolve = null; }

function setLoading(target, label = 'Chargement…') {
  const node = typeof target === 'string' ? $(target) : target;
  if (node) node.innerHTML = `<div class="empty"><div class="icon">◌</div><h3>${esc(label)}</h3><p>Les données arrivent du serveur local.</p></div>`;
}

function badge(value, tone = '') {
  const tones = { active: 'success', ready: 'success', completed: 'success', idle: 'success', approved: 'success', executed: 'success', running: 'accent', planning: 'violet', pending: 'warning', waiting: 'warning', waiting_approval: 'warning', paused: 'warning', draft: '', failed: 'danger', rejected: 'danger', error: 'danger', cancelled: 'danger', expired: 'danger', archived: '' };
  const map = { running: 'en cours', waiting_approval: 'attente approbation', completed: 'terminé', failed: 'échec', ready: 'prêt', idle: 'inactif', pending: 'en attente', approved: 'approuvé', rejected: 'refusé', executed: 'exécuté', expired: 'expiré', paused: 'en pause', planning: 'planification', cancelled: 'annulé', draft: 'brouillon', active: 'actif', disabled: 'désactivé', error: 'erreur', archived: 'archivé', created: 'créé', configured: 'configuré', stopping: 'arrêt' };
  return `<span class="badge ${tone || tones[value] || ''}">${esc(map[value] || value || '—')}</span>`;
}

function riskBadge(risk) {
  const tone = ['financial', 'secrets', 'system_control'].includes(risk) ? 'danger' : ['external_communication', 'publish', 'delete', 'execute'].includes(risk) ? 'warning' : risk === 'read' ? 'accent' : 'violet';
  return `<span class="badge ${tone}">${esc(risk)}</span>`;
}

const NAV = [
  { group: 'Pilotage', items: [['dashboard', 'Tableau de bord', 'grid'], ['assistant', 'Assistant', 'spark'], ['conversations', 'Conversations', 'chat']] },
  { group: 'Intelligence', items: [['agents', 'Agents', 'bot'], ['teams', 'Équipes', 'users'], ['missions', 'Missions', 'flag']] },
  { group: 'Automatisation', items: [['workflows', 'Workflows', 'flow'], ['scheduler', 'Planification', 'clock'], ['executions', 'Exécutions', 'activity'], ['notifications', 'Notifications', 'chat']] },
  { group: 'Ordinateur', items: [['computer', 'Computer', 'monitor'], ['browser', 'Navigateur', 'globe'], ['terminal', 'Terminal', 'terminal'], ['files', 'Fichiers', 'folder']] },
  { group: 'Données', items: [['ecosystem', 'Écosystème', 'puzzle'], ['connectors', 'Connecteurs', 'plug'], ['mcp', 'MCP', 'node'], ['memory', 'Mémoire', 'brain'], ['knowledge', 'Connaissances', 'book']] },
  { group: 'Confiance', items: [['approvals', 'Approbations', 'shield'], ['vault', 'Vault', 'lock'], ['audit', 'Audit', 'receipt'], ['policies', 'Politiques', 'scale']] },
  { group: 'Système', items: [['providers', 'Providers', 'cpu'], ['profiles', 'Profils de modèles', 'spark'], ['capabilities', 'Capacités', 'shield'], ['plugins', 'Plugins', 'puzzle'], ['marketplace', 'Marketplace', 'store'], ['usage', 'Consommation', 'chart'], ['settings', 'Réglages', 'gear']] },
];

function icon(name) {
  const paths = {
    grid: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
    spark: '<path d="M12 2l1.7 5.3L19 9l-5.3 1.7L12 16l-1.7-5.3L5 9l5.3-1.7L12 2z"/><path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8L19 15z"/>',
    chat: '<path d="M21 11.5a8.4 8.4 0 0 1-9 8.5 9.7 9.7 0 0 1-4-.9L3 21l1.7-4.6A8.4 8.4 0 0 1 12 3a8.4 8.4 0 0 1 9 8.5z"/>',
    bot: '<rect x="4" y="7" width="16" height="12" rx="4"/><path d="M12 3v4M8 12h.01M16 12h.01M8 16h8"/>',
    users: '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8"/>',
    flag: '<path d="M4 21V4a1 1 0 0 1 1-1h13l-2 5 2 5H5"/>',
    flow: '<rect x="3" y="3" width="6" height="6" rx="1.5"/><rect x="15" y="15" width="6" height="6" rx="1.5"/><path d="M9 6h4a3 3 0 0 1 3 3v3M6 9v4a3 3 0 0 0 3 3h6"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    activity: '<path d="M3 12h4l3-7 4 14 3-7h4"/>',
    monitor: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18"/>',
    terminal: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3M13 15h4"/>',
    folder: '<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/>',
    plug: '<path d="M8 12h8M12 8v8M7 4v4M17 4v4M5 8h14v5a7 7 0 0 1-14 0V8zM12 20v2"/>',
    node: '<circle cx="5" cy="6" r="2.5"/><circle cx="19" cy="6" r="2.5"/><circle cx="12" cy="18" r="2.5"/><path d="M7 7l3.5 8M17 7l-3.5 8M7.5 6h9"/>',
    brain: '<path d="M9 4a3 3 0 0 0-3 3v1a3 3 0 0 0-1 5.8V16a4 4 0 0 0 4 4h1V4H9zM15 4a3 3 0 0 1 3 3v1a3 3 0 0 1 1 5.8V16a4 4 0 0 1-4 4h-1V4h1z"/>',
    book: '<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20V3H6.5A2.5 2.5 0 0 0 4 5.5v14zM4 19.5A2.5 2.5 0 0 0 6.5 22H20v-5"/>',
    shield: '<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6l8-3z"/><path d="M9 12l2 2 4-4"/>',
    lock: '<rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
    receipt: '<path d="M5 3v18l3-2 4 2 4-2 3 2V3H5zM9 8h6M9 12h6M9 16h4"/>',
    scale: '<path d="M12 3v18M5 7l7-2 7 2M5 7l-3 7h6L5 7zM19 7l-3 7h6l-3-7z"/>',
    cpu: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M1 9h3M1 15h3M20 9h3M20 15h3"/>',
    puzzle: '<path d="M10 3a2 2 0 1 1 4 0v2h3a2 2 0 0 1 2 2v3h2a2 2 0 1 1 0 4h-2v3a2 2 0 0 1-2 2h-3v2a2 2 0 1 1-4 0v-2H7a2 2 0 0 1-2-2v-3H3a2 2 0 1 1 0-4h2V7a2 2 0 0 1 2-2h3V3z"/>',
    store: '<path d="M3 9l2-5h14l2 5M3 9h18v11H3zM3 9a3 3 0 0 0 6 0 3 3 0 0 0 6 0 3 3 0 0 0 6 0"/>',
    chart: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>',
    gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  };
  return `<svg class="nav-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">${paths[name] || paths.grid}</svg>`;
}

function applyTheme() {
  document.documentElement.dataset.theme = state.theme;
  localStorage.setItem('vexelyn.theme', state.theme);
}
function toggleTheme() { state.theme = state.theme === 'dark' ? 'light' : 'dark'; applyTheme(); renderShell(); renderPage(); }

function renderShell() {
  const pending = state.dashboard?.counts?.approvals_pending || 0;
  document.body.innerHTML = `<div class="app">
    <aside class="sidebar" id="sidebar">
      <div class="brand"><img class="brand-mark" src="/assets/logo.svg" alt=""><div><div class="brand-name">VEXELYN</div><div class="brand-sub">Autonomous workspace</div></div></div>
      ${NAV.map((group) => `<div class="nav-group"><div class="nav-label">${group.group}</div>${group.items.map(([id, label, ico]) => `
        <button class="nav-item" data-route="${id}" onclick="S.nav('${id}')">${icon(ico)}<span>${label}</span>${id === 'approvals' && pending ? `<span class="nav-badge">${pending}</span>` : ''}</button>`).join('')}</div>`).join('')}
      <div class="sidebar-footer">
        <div class="status"><span class="dot" id="server-dot"></span><span id="server-label">Serveur local</span></div>
        <div class="row small muted" style="margin-top:6px"><span id="version-label">v—</span><span class="spacer"></span><span id="workspace-label">—</span></div>
      </div>
    </aside>
    <div class="main">
      <header class="topbar">
        <button class="btn ghost small" id="mobile-menu" onclick="document.getElementById('sidebar').classList.toggle('open')" style="display:none">☰</button>
        <div><div class="crumb">VEXELYN / <span id="crumb">${state.route}</span></div><h1 id="page-title">${t('dashboard')}</h1></div>
        <div class="topbar-actions">
          <span class="status-pill"><span class="dot" id="top-dot"></span><span id="top-status">local</span></span>
          <button class="btn ghost small" onclick="S.toggleTheme()" title="Thème">${state.theme === 'dark' ? '☾' : '☀'}</button>
          <button class="btn small" onclick="S.nav('settings')">Réglages</button>
        </div>
      </header>
      <main class="content" id="content"></main>
    </div>
  </div><div id="toasts" class="toast-stack"></div>`;
  applyTheme();
  updateShellMeta();
  if (window.innerWidth < 820) $('#mobile-menu').style.display = 'inline-flex';
}

function updateShellMeta() {
  if (!state.meta) return;
  $('#version-label').textContent = `v${state.meta.version}`;
  $('#workspace-label').textContent = state.meta.workspace?.name || 'Local';
  $('#server-label').textContent = 'Serveur local actif';
  $('#top-status').textContent = state.meta.vault?.state === 'unlocked' ? 'Vault ouvert' : 'local';
  $('#server-dot').className = 'dot';
  $('#top-dot').className = 'dot';
}

function updateActiveNav() {
  $$('.nav-item').forEach((node) => node.classList.toggle('active', node.dataset.route === state.route));
  const all = NAV.flatMap((group) => group.items);
  const found = all.find(([id]) => id === state.route);
  const title = found ? found[1] : state.route;
  $('#page-title').textContent = title;
  $('#crumb').textContent = title;
}

async function nav(route) {
  state.route = route;
  location.hash = `#${route}`;
  updateActiveNav();
  await renderPage();
  $('#sidebar')?.classList.remove('open');
}

async function renderPage() {
  const content = $('#content');
  if (!content) return;
  if (state.route !== 'terminal' && typeof S.termNavAway === 'function') {
    S.termNavAway();
  }
  setLoading(content);
  try {
    switch (state.route) {
      case 'dashboard': await renderDashboard(content); break;
      case 'assistant': await renderAssistant(content); break;
      case 'conversations': await renderConversations(content); break;
      case 'agents': await renderAgents(content); break;
      case 'teams': await renderTeams(content); break;
      case 'missions': await renderMissions(content); break;
      case 'workflows': await renderWorkflows(content); break;
      case 'approvals': await renderApprovals(content); break;
      case 'scheduler': await renderScheduler(content); break;
      case 'executions': await renderExecutions(content); break;
      case 'notifications': await renderNotifications(content); break;
      case 'marketplace': await renderMarketplace(content); break;
      case 'files': await renderFiles(content); break;
      case 'terminal': await renderTerminal(content); break;
      case 'browser': await renderBrowser(content); break;
      case 'computer': await renderComputer(content); break;
      case 'mcp': await renderMcp(content); break;
      case 'ecosystem': await renderEcosystem(content); break;
      case 'connectors': await renderConnectors(content); break;
      case 'plugins': await renderPlugins(content); break;
      case 'profiles': await renderProfiles(content); break;
      case 'capabilities': await renderCapabilities(content); break;
      case 'providers': await renderProviders(content); break;
      case 'vault': await renderVault(content); break;
      case 'memory': await renderMemory(content); break;
      case 'knowledge': await renderKnowledge(content); break;
      case 'usage': await renderUsage(content); break;
      case 'audit': await renderAudit(content); break;
      case 'policies': await renderPolicies(content); break;
      case 'settings': await renderSettings(content); break;
      default: renderUnavailable(content, state.route); break;
    }
  } catch (error) {
    content.innerHTML = `<div class="empty"><h3>Impossible de charger la page</h3><p>${esc(error.message)}</p><button class="btn mt" onclick="S.renderPage()">Réessayer</button></div>`;
    toast(error.message, 'error');
  }
}

async function loadDashboard() {
  state.dashboard = await api('/dashboard');
}
async function loadAgents() { state.agents = (await api('/agents?include_archived=true')).agents || []; }
async function loadProviders() { state.providers = (await api('/providers')).providers || []; }
async function loadProfiles() { state.profiles = (await api("/model-profiles")).profiles || []; }
async function loadTools() { state.tools = await api('/tools'); }
async function loadConversations() { state.conversations = (await api('/conversations')).conversations || []; }

window.addEventListener('hashchange', () => {
  const route = location.hash.replace(/^#\/?/, '') || 'dashboard';
  if (route !== state.route) { state.route = route; updateActiveNav(); renderPage(); }
});

document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') closeModal();
  if ((event.metaKey || event.ctrlKey) && event.key === 'k') { event.preventDefault(); nav('assistant'); }
});

window.S = {
  nav, renderPage, toggleTheme, closeModal, _resolveAsk, setChatMode, openResearch, researchResume, researchCancel,
  state, api, toast, openModal, ask, fmtDate, relTime, esc, badge, riskBadge,
};

// ---------------------------------------------------------------- dashboard
async function renderDashboard(root) {
  await loadDashboard();
  const d = state.dashboard;
  const c = d.counts || {};
  const missions = d.missions || [];
  const approvals = d.approvals || [];
  const events = d.events || [];
  const providers = d.providers || [];
  root.innerHTML = `
    <div class="page-head"><div><h2>Bonjour.</h2><p>Votre espace autonome local. Tout ce qui est affiché provient de la base SQLite et des services réels de VEXELYN.</p></div>
      <div class="page-actions"><button class="btn" onclick="S.nav('assistant')">Ouvrir l’assistant</button><button class="btn primary" onclick="S.openMissionModal()">Nouvelle mission</button></div></div>
    <div class="grid cols-4">
      <div class="card stat accent"><div class="label">Missions actives</div><div class="value">${c.missions_active ?? 0}</div><div class="meta">${c.missions_completed ?? 0} terminées</div></div>
      <div class="card stat violet"><div class="label">Agents disponibles</div><div class="value">${c.agents ?? 0}</div><div class="meta">${c.agents_busy ?? 0} en activité</div></div>
      <div class="card stat amber"><div class="label">Approbations</div><div class="value">${c.approvals_pending ?? 0}</div><div class="meta">décisions humaines requises</div></div>
      <div class="card stat"><div class="label">Consommation</div><div class="value">$${(c.cost_usd ?? 0).toFixed(2)}</div><div class="meta">${((c.tokens_input ?? 0) + (c.tokens_output ?? 0)).toLocaleString('fr-FR')} tokens</div></div>
    </div>
    <div class="grid cols-3 mt">
      <div class="card" style="grid-column: span 2">
        <div class="card-header"><h3>Missions récentes</h3><span class="sub">${missions.length} affichées</span><div class="spacer"></div><button class="btn ghost small" onclick="S.nav('missions')">Tout voir</button></div>
        <div class="list">${missions.length ? missions.slice(0, 5).map((m) => `<div class="list-row pointer" onclick="S.openMission('${m.id}')"><div class="list-main"><div class="list-title">${esc(m.title)}</div><div class="list-sub">${esc(m.mode)} · ${relTime(m.created_at)}</div></div>${badge(m.status)}</div>`).join('') : emptyRow('Aucune mission', 'Créez une mission pour mobiliser vos agents.')}</div>
      </div>
      <div class="card">
        <div class="card-header"><h3>Approbations en attente</h3><div class="spacer"></div><button class="btn ghost small" onclick="S.nav('approvals')">Voir</button></div>
        <div class="list">${approvals.length ? approvals.slice(0, 4).map((a) => `<div class="list-row pointer" onclick="S.nav('approvals')"><div class="list-main"><div class="list-title">${esc(a.action)}</div><div class="list-sub">${esc(a.tool)} · ${esc(a.risk)}</div></div>${badge('pending')}</div>`).join('') : emptyRow('Rien à approuver', 'Les actions sensibles apparaîtront ici.')}</div>
      </div>
    </div>
    <div class="grid cols-3 mt">
      <div class="card" style="grid-column: span 2">
        <div class="card-header"><h3>Activité récente</h3><span class="sub">SSE en direct</span></div>
        <div class="card-body" style="padding:0"><table class="table"><thead><tr><th>Événement</th><th>Niveau</th><th>Temps</th></tr></thead><tbody>
        ${events.length ? events.slice(0, 7).map((e) => `<tr><td class="mono small">${esc(e.kind)}</td><td>${badge(e.level === 'error' || e.level === 'critical' ? 'failed' : e.level === 'warning' ? 'pending' : 'active', e.level === 'error' || e.level === 'critical' ? 'danger' : e.level === 'warning' ? 'warning' : 'accent')}</td><td class="muted small">${relTime(e.timestamp)}</td></tr>`).join('') : `<tr><td colspan="3" class="muted">Aucun événement.</td></tr>`}
        </tbody></table></div>
      </div>
      <div class="card">
        <div class="card-header"><h3>Providers</h3><div class="spacer"></div><button class="btn ghost small" onclick="S.nav('providers')">Configurer</button></div>
        <div class="list">${providers.length ? providers.map((p) => `<div class="list-row"><div class="list-main"><div class="list-title">${esc(p.name)}</div><div class="list-sub">${esc(p.kind)}</div></div>${badge(p.status)}</div>`).join('') : emptyRow('Aucun provider', 'Ajoutez Ollama, OpenAI ou un endpoint compatible.')}</div>
      </div>
    </div>`;
}

function emptyRow(title, text) {
  return `<div class="empty"><h3>${esc(title)}</h3><p>${esc(text)}</p></div>`;
}

// ---------------------------------------------------------------- assistant
async function renderAssistant(root) {
  if (!state.agents.length) await loadAgents();
  await Promise.all([loadConversations(), loadProviders()]);
  if (!state.chat.agentId && state.agents.length) state.chat.agentId = state.agents[0].id;
  const conversations = state.conversations;
  if (state.chat.conversationId) {
    try {
      const data = await api(`/conversations/${state.chat.conversationId}`);
      state.chat.messages = data.messages || [];
      state.chat.agentId = data.conversation?.agent_id || state.chat.agentId;
      state.chat.providerId = data.conversation?.provider_id || null;
      state.chat.model = data.conversation?.model || null;
      state.chat.storedAttachments = (await api(`/conversations/${state.chat.conversationId}/attachments`)).attachments || [];
      await loadBranches();
    } catch { state.chat.conversationId = null; }
  }
  try {
    const pending = (await api('/approvals?status=pending')).approvals || [];
    const execution = state.chat.executionId;
    const agentId = state.chat.agentId;
    const cached = state.chat.pendingApprovals || [];
    let relevant = pending.filter((item) => (agentId && item.agent_id === agentId)
      || (execution && (item.execution_id === execution || item.params?.execution_id === execution))
      || cached.some((known) => known.id === item.id));
    // Never hide human decisions: if nothing matched but approvals exist, show
    // them in the thread so the run cannot silently stall.
    if (!relevant.length && pending.length) relevant = pending;
    state.chat.pendingApprovals = relevant;
  } catch (error) {
    state.chat.pendingApprovals = [];
  }
  const agent = state.agents.find((a) => a.id === state.chat.agentId);
  if (!state.chat.providerId && agent) {
    state.chat.providerId = agent.provider_id || null;
    state.chat.model = agent.model || null;
  }
  const modelOptions = chatModelOptions();
  root.innerHTML = `<div class="page-head"><div><h2>Assistant</h2><p>Parlez à un agent. Les actions sensibles s’arrêtent au centre d’approbation ; rien n’est exécuté sans décision.</p></div>
    <div class="page-actions"><select class="select" id="chat-agent" style="width:220px" onchange="S.selectChatAgent(this.value)">${state.agents.map((a) => `<option value="${esc(a.id)}" ${a.id === state.chat.agentId ? 'selected' : ''}>${esc(a.name)}</option>`).join('')}</select><button class="btn" onclick="S.newChat()">Nouvelle conversation</button></div></div>
    <div class="card assistant-shell" style="overflow:hidden">
      <div class="chat">
        <div class="chat-list">
          <div class="row small muted" style="padding:0 8px 8px">Conversations</div>
          ${conversations.length ? conversations.slice(0, 40).map((c) => `<div class="item ${c.id === state.chat.conversationId ? 'active' : ''}" onclick="S.openConversation('${c.id}')"><div class="row"><div class="title">${esc(c.title)}</div><div class="spacer"></div><button class="btn danger small" onclick="event.stopPropagation();S.deleteConversation('${c.id}')">×</button></div><div class="sub">${relTime(c.updated_at)} · ${c.message_count || 0} messages</div></div>`).join('') : `<div class="empty" style="padding:24px 8px"><p>Aucune conversation.</p></div>`}
        </div>
        <div class="chat-main">
          ${state.chat.storedAttachments?.length ? `<div class="row wrap" style="padding:8px 16px;border-bottom:1px solid var(--border)">${state.chat.storedAttachments.map((a) => `<a class="badge" href="/api/v1/attachments/${a.id}" target="_blank" rel="noopener">${esc(a.original_name)} · ${Math.ceil((a.size || 0) / 1024)} Ko</a>`).join('')}</div>` : ''}${renderBranchBar()}<div class="chat-head">${agent ? `<div class="avatar" style="width:28px;height:28px;border-radius:8px;background:var(--violet-soft);color:var(--violet);display:grid;place-items:center;font-size:12px;font-weight:600">${esc(agent.avatar || 'S')}</div><div><div style="font-weight:600">${esc(agent.name)}</div><div class="small muted">${esc(agent.role)} · ${esc(agent.model || 'route automatique')}</div></div>` : '<div class="muted">Aucun agent configuré</div>'}<div class="spacer"></div>${agent ? badge(agent.status) : ''}<select class="select" id="chat-mode" style="max-width:190px" onchange="S.setChatMode(this.value)"><option value="auto" ${state.chat.mode === 'auto' ? 'selected' : ''}>Auto</option><option value="direct" ${state.chat.mode === 'direct' ? 'selected' : ''}>Réponse directe</option><option value="web" ${state.chat.mode === 'web' ? 'selected' : ''}>Recherche Web</option><option value="research" ${state.chat.mode === 'research' ? 'selected' : ''}>Recherche approfondie</option><option value="documents" ${state.chat.mode === 'documents' ? 'selected' : ''}>Documents</option><option value="analysis" ${state.chat.mode === 'analysis' ? 'selected' : ''}>Analyse de données</option><option value="agent" ${state.chat.mode === 'agent' ? 'selected' : ''}>Agent</option><option value="mission" ${state.chat.mode === 'mission' ? 'selected' : ''}>Mission</option></select><select class="select" id="chat-model" style="max-width:260px" onchange="S.changeChatModel(this.value)">${modelOptions}</select></div>
          <div id="chat-activity" class="chat-activity">${chatActivityMarkup()}</div><div class="chat-log" id="chat-log">${renderMessages()}</div>
          ${renderWitness()}
          ${chatApprovalBanner()}
          <div class="composer" ondragover="event.preventDefault()" ondrop="S.dropChatFiles(event)">
            <div id="chat-attachments" class="row wrap" style="padding:0 0 8px"></div>
            <div class="composer-row"><textarea class="textarea" id="chat-input" placeholder="Décrivez votre objectif… (Entrée pour envoyer, Maj+Entrée pour un retour à la ligne)" ${!agent || state.chat.sending ? 'disabled' : ''}></textarea><input type="file" id="chat-files" accept="image/png,image/jpeg,image/webp,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.openxmlformats-officedocument.presentationml.presentation,text/*,.md,.json,.csv,.xml,.yaml,.yml,.rs,.py,.js,.ts,.tsx,.jsx,.toml,.sql,.docx,.xlsx,.pptx" multiple hidden onchange="S.addChatFiles(this.files)"><button class="btn" onclick="$('#chat-files').click()" ${!agent || state.chat.sending ? 'disabled' : ''} title="Joindre un fichier texte">📎</button><button class="btn primary" onclick="S.sendChat()" ${!agent || state.chat.sending ? 'disabled' : ''}>${state.chat.sending ? '…' : 'Envoyer'}</button>${state.chat.sending && state.chat.executionId ? `<button class="btn danger" onclick="S.stopChat()">Arrêter</button>` : ''}</div>
            <div class="small muted mt">Les événements du serveur sont diffusés en SSE. Les secrets ne sont jamais affichés ici.</div>
          </div>
        </div>
      </div>
    </div>`;
  const input = $('#chat-input');
  if (input) input.addEventListener('keydown', (event) => { if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); S.sendChat(); } });
  renderChatAttachments();
  setupChatFollow();
}

async function loadBranches() {
  if (!state.chat.conversationId) { state.chat.branches = []; state.chat.branchId = null; return; }
  try {
    const data = await api(`/conversations/${state.chat.conversationId}/branches`);
    state.chat.branches = data.branches || [];
    const conversation = await api(`/conversations/${state.chat.conversationId}`);
    state.chat.branchId = conversation.conversation?.active_branch_id || null;
  } catch (error) { state.chat.branches = []; toast(error.message, 'error'); }
}
function renderBranchBar() {
  const branches = state.chat.branches || [];
  if (!state.chat.conversationId || !branches.length) return '';
  const options = branches.map((b) => `<option value="${esc(b.id)}" ${b.id === state.chat.branchId ? 'selected' : ''}>${b.parent_branch_id ? 'Bifurcation' : 'Initiale'} · ${shortId(b.id)}${b.archived ? ' (archivée)' : ''}</option>`).join('');
  const active = branches.find((b) => b.id === state.chat.branchId);
  const variantCount = active?.fork_message_id ? branches.filter((b) => b.fork_message_id === active.fork_message_id).length : 0;
  return `<div class="row wrap" style="padding:8px 16px;border-bottom:1px solid var(--border);gap:8px">
    <span class="badge">Branche</span><select class="select" id="chat-branch" style="max-width:300px" onchange="S.changeBranch(this.value)" ${state.chat.branchBusy ? 'disabled' : ''}>${options}</select>
    <span class="small muted">${branches.length} branche(s)${variantCount > 1 ? ` · ${variantCount} variantes` : ''}${active?.parent_branch_id ? ' · dérivée de ' + shortId(active.parent_branch_id) : ''}</span>
    <div class="spacer"></div>
    ${active && !active.archived ? `<button class="btn small" onclick="S.archiveBranch('${active.id}')" ${state.chat.branchBusy ? 'disabled' : ''}>Archiver</button>` : ''}
    ${active?.archived ? `<button class="btn small" onclick="S.restoreBranch('${active.id}')" ${state.chat.branchBusy ? 'disabled' : ''}>Restaurer</button>` : ''}
    <button class="btn danger small" onclick="S.deleteBranch('${active?.id || ''}')" ${branches.length < 2 || state.chat.branchBusy ? 'disabled' : ''}>Supprimer</button>
    <button class="btn small" onclick="S.compareBranches()" ${branches.length < 2 ? 'disabled' : ''}>Comparer</button>
  </div>`;
}
async function changeBranch(branchId) {
  if (!state.chat.conversationId || branchId === state.chat.branchId) return;
  state.chat.branchBusy = true;
  const conversationId = state.chat.conversationId;
  try {
    await api(`/conversations/${conversationId}/active-branch`, { method: 'PUT', body: { branch_id: branchId } });
    if (state.chat.conversationId !== conversationId) return;
    state.chat.branchId = branchId;
    const data = await api(`/conversations/${conversationId}`);
    if (state.chat.conversationId !== conversationId) return;
    state.chat.messages = data.messages || [];
    await loadBranches();
    await renderPage();
    toast('Branche sélectionnée.', 'success');
  } catch (error) { toast(error.message, 'error'); }
  finally { state.chat.branchBusy = false; }
}
async function archiveBranch(branchId) {
  if (!state.chat.conversationId) return;
  state.chat.branchBusy = true;
  try { await api(`/conversations/${state.chat.conversationId}/branches/${branchId}/archive`, { method: 'POST', body: {} }); await loadBranches(); await renderPage(); toast('Branche archivée.', 'success'); }
  catch (error) { toast(error.message, 'error'); }
  finally { state.chat.branchBusy = false; }
}
async function restoreBranch(branchId) {
  if (!state.chat.conversationId) return;
  state.chat.branchBusy = true;
  try { await api(`/conversations/${state.chat.conversationId}/branches/${branchId}/restore`, { method: 'POST', body: {} }); await loadBranches(); await renderPage(); toast('Branche restaurée.', 'success'); }
  catch (error) { toast(error.message, 'error'); }
  finally { state.chat.branchBusy = false; }
}
async function deleteBranch(branchId) {
  if (!state.chat.conversationId || !branchId) return;
  const branch = state.chat.branches.find((b) => b.id === branchId);
  const hasChildren = state.chat.branches.some((b) => b.parent_branch_id === branchId);
  if (hasChildren) { toast('Cette branche a des enfants ; supprimez-les d’abord.', 'error'); return; }
  if (!(await ask('Supprimer la branche', 'Les messages et pièces jointes propres à cette branche seront supprimés. Les autres branches sont conservées. Continuer ?', 'Supprimer', true))) return;
  state.chat.branchBusy = true;
  try {
    await api(`/conversations/${state.chat.conversationId}/branches/${branchId}`, { method: 'DELETE' });
    state.chat.branchId = null;
    await renderPage();
    toast('Branche supprimée.', 'success');
  } catch (error) { toast(error.message, 'error'); }
  finally { state.chat.branchBusy = false; }
}
async function compareBranches() {
  if (!state.chat.conversationId) return;
  const active = state.chat.branches.find((b) => b.id === state.chat.branchId);
  const parentId = active?.parent_branch_id;
  if (!parentId) { toast('Sélectionnez une branche dérivée pour comparer.', 'error'); return; }
  try {
    const [a, b] = await Promise.all([
      api(`/conversations/${state.chat.conversationId}/branches/${parentId}/messages`),
      api(`/conversations/${state.chat.conversationId}/branches/${state.chat.branchId}/messages`),
    ]);
    const am = a.messages || [], bm = b.messages || [];
    let common = 0;
    while (common < am.length && common < bm.length && (am[common].content || '') === (bm[common].content || '')) common += 1;
    const rows = Array.from({ length: Math.max(am.length, bm.length) - common }, (_, offset) => {
      const i = common + offset;
      return `<tr><td class="mono small">${i + 1}</td><td class="small">${esc((am[i]?.content || '—').slice(0, 220))}</td><td class="small">${esc((bm[i]?.content || '—').slice(0, 220))}</td></tr>`;
    }).join('');
    openModal(`Bifurcation ${shortId(parentId)} → ${shortId(state.chat.branchId)}`, `<p class="small muted">${common} message(s) commun(s) avant la bifurcation.</p><div class="table-wrap"><table><thead><tr><th>#</th><th>Branche parente</th><th>Branche active</th></tr></thead><tbody>${rows}</tbody></table></div>`);
  } catch (error) { toast(error.message, 'error'); }
}
function sourceHost(url) {
  try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return 'source'; }
}

function renderSources(sources) {
  const items = sources.map((source, index) => {
    const label = source.title || source.url || source.path || 'Source';
    const meta = source.url ? sourceHost(source.url) : [source.path, source.line ? ':' + source.line : ''].join('');
    const link = source.url
      ? `<a href="${esc(source.url)}" target="_blank" rel="noopener noreferrer">${esc(label)}</a>`
      : `<span class="mono">${esc(label)}</span>`;
    return `<div class="source-item"><div class="source-index">${String(index + 1).padStart(2, '0')}</div><div class="source-body"><div class="source-title">${link}</div><div class="source-meta"><span class="source-host">${esc(meta)}</span>${source.snippet ? `<span class="source-snippet">${esc(source.snippet)}</span>` : ''}</div></div></div>`;
  }).join('');
  return `<details class="msg-sources"><summary><span class="source-summary-label">Sources consultées</span><span class="badge">${sources.length}</span><span class="source-chevron">⌄</span></summary><div class="sources-list">${items}</div></details>`;
}

function renderMessages() {
  const messages = state.chat.messages || [];
  if (!messages.length && !state.chat.live) {
    return `<div class="empty"><div class="icon">✦</div><h3>Commencez par un objectif</h3><p>« Analyse ce dossier et prépare un plan d’action » ou « Résume mes notes récentes ».</p></div>`;
  }
  return messages.map((m) => `<div class="msg ${m.role === 'user' ? 'user' : ''}"><div class="avatar">${m.role === 'user' ? 'V' : 'S'}</div><div><div class="bubble">${formatMessage(m.content)}</div>${m.metadata?.attachments?.length ? `<div class="row wrap mt">${m.metadata.attachments.map((a) => `<span class="badge mono">${esc(a.name)} · ${Math.ceil((a.size || 0) / 1024)} Ko</span>`).join('')}</div>` : ''}${m.metadata?.sources?.length ? renderSources(m.metadata.sources) : ''}<div class="meta">${m.role === 'user' ? 'vous' : 'agent'}${m.metadata?.model ? ' · ' + esc(m.metadata.model) : ''} · ${fmtDate(m.created_at)} <button class="btn small" style="padding:0 5px" onclick="S.copyMessage('${m.id}')">Copier</button>${m.role === 'user' ? ` <button class="btn small" onclick="S.editMessage('${m.id}')">Modifier</button>` : ` <button class="btn small" onclick="S.regenerateMessage('${m.id}')">Régénérer</button>`}${m.metadata?.mode === 'research' && m.metadata?.execution_id ? ` <button class="btn small" onclick="S.openResearch('${m.metadata.execution_id}')">Recherche</button>` : ''} <button class="btn danger small" onclick="S.deleteMessage('${m.id}')">Supprimer</button></div></div></div>`).join('') +
    (state.chat.live ? `<div class="msg" id="live-bubble"><div class="avatar">S</div><div><div class="bubble">${formatMessage(state.chat.live)}</div><div class="meta">en direct</div></div></div>` : '');
}

function chatActivityMarkup() {
  const items = (state.chat.activity || []).slice(0, 4);
  if (!items.length) return '';
  return `<div class="chat-activity-strip">${items.map((item) => `<span class="badge ${item.error ? 'danger' : ''}">${esc(item.label)}</span>`).join('')}</div>`;
}

function witnessLabel() {
  const latest = (state.chat.activity || [])[0];
  if (!latest) return 'Raisonnement…';
  if (latest.error) return 'Attention · ' + latest.label;
  return 'Travail · ' + latest.label;
}

function witnessMark() {
  return `<svg viewBox="0 0 44 32" width="40" height="30" aria-hidden="true">
    <g class="witness-tail">
      <path d="M5 25 C12 29 17 22 22 23 C28 24 29 17 34 15" fill="none" stroke="#0b0d10" stroke-width="3.4" stroke-linecap="round"/>
      <path d="M33 15 C36 11 40 10 43 8 C41 13 41 16 43 20 C39 19 36 17 33 17 Z" fill="#0b0d10" stroke="#35e0c2" stroke-width="1.1" stroke-linejoin="round"/>
    </g>
    <path d="M11 12 L11 7 L17 10 Z" fill="#0b0d10" stroke="#35e0c2" stroke-width="1.1" stroke-linejoin="round"/>
    <path d="M29 10 L35 7 L35 12 Z" fill="#0b0d10" stroke="#35e0c2" stroke-width="1.1" stroke-linejoin="round"/>
    <circle cx="23" cy="18" r="10.5" fill="#0b0d10" stroke="#35e0c2" stroke-width="1.2"/>
    <circle cx="19.5" cy="17" r="1.5" fill="#35e0c2"/>
    <circle cx="26.5" cy="17" r="1.5" fill="#35e0c2"/>
    <path d="M20.5 22 Q23 24 25.5 22" fill="none" stroke="#35e0c2" stroke-width="1.1" stroke-linecap="round"/>
  </svg>`;
}

function renderWitness() {
  const active = Boolean(state.chat.sending);
  return `<div id="chat-witness" class="chat-witness ${active ? 'active' : ''}" ${active ? '' : 'hidden'} aria-live="polite">
    <div class="witness-mark">${witnessMark()}</div>
    <div class="witness-copy"><span class="witness-kicker">VEXELYN</span><span id="witness-label">${esc(active ? witnessLabel() : '')}</span></div>
    <div class="witness-dots" aria-hidden="true"><i></i><i></i><i></i></div>
  </div>`;
}

function renderChatActivity() {
  const el = $('#chat-activity');
  if (el) el.innerHTML = chatActivityMarkup();
}

function renderChatWitness() {
  const el = $('#chat-witness');
  if (!el) return;
  el.classList.toggle('active', state.chat.sending);
  el.hidden = !state.chat.sending;
  const label = $('#witness-label');
  if (label) label.textContent = state.chat.sending ? witnessLabel() : '';
}

function formatMessage(text) {
  let safe = esc(text || '');
  safe = safe.replace(/```([\s\S]*?)```/g, (_, code) => `<pre class="code" style="margin:8px 0">${code.trim()}</pre>`);
  safe = safe.replace(/`([^`]+)`/g, '<code style="background:rgba(255,255,255,.06);padding:1px 4px;border-radius:4px">$1</code>');
  safe = safe.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
  safe = safe.replace(/\n/g, '<br>');
  return safe;
}



async function researchResume(id) {
  try { await api(`/research/${encodeURIComponent(id)}/resume`, { method: 'POST' }); toast('Recherche reprise.'); await openResearch(id); }
  catch (error) { toast(error.message, 'error'); }
}
async function researchCancel(id) {
  try { await api(`/research/${encodeURIComponent(id)}/cancel`, { method: 'POST', body: { reason: 'cancelled from Studio' } }); toast('Recherche arrêtée.'); closeModal(); }
  catch (error) { toast(error.message, 'error'); }
}

async function openResearch(id) {
  try {
    const report = await api(`/research/${encodeURIComponent(id)}`);
    const steps = (report.steps || []).map((step, index) => `<div class="list-row"><div class="list-main"><div class="list-title">${index + 1}. ${esc(step.tool || 'outil')}</div><div class="list-sub mono">${esc(JSON.stringify(step.arguments || {}).slice(0, 400))}</div></div></div>`).join('');
    const sources = (report.sources || []).map((source, index) => `<div class="list-row"><div class="list-main"><a class="list-title" href="${esc(source.url)}" target="_blank" rel="noopener noreferrer">[${index + 1}] ${esc(source.title || source.url)}</a></div></div>`).join('');
    openModal({
      title: 'Recherche approfondie',
      wide: true,
      body: `<div class="row wrap"><span class="small muted">Statut : ${esc(report.status || 'inconnu')} · étape ${esc(String(report.step ?? '—'))}</span><div class="spacer"></div><button class="btn small" onclick="S.researchResume('${esc(id)}')">Reprendre</button><button class="btn danger small" onclick="S.researchCancel('${esc(id)}')">Arrêter</button></div>
        <h3 style="margin-top:16px">Plan de recherche</h3><div class="list">${(report.queries || []).length ? report.queries.map((query, index) => `<div class="list-row"><div class="list-main"><div class="list-title">${index + 1}. ${esc(query)}</div></div></div>`).join('') : '<div class="muted">Aucune requête enregistrée.</div>'}</div>
        <h3 style="margin-top:16px">Étapes</h3><div class="list">${steps || '<div class="muted">Aucune étape enregistrée.</div>'}</div>
        <h3 style="margin-top:16px">Sources</h3><div class="list">${sources || '<div class="muted">Aucune source.</div>'}</div>
        <h3 style="margin-top:16px">Rapport</h3><div class="bubble" style="max-height:45vh;overflow:auto">${formatMessage(report.report || 'Rapport non disponible.')}</div>`,
    });
  } catch (error) { toast(error.message, 'error'); }
}

async function copyMessage(id) {
  const message = (state.chat.messages || []).find((m) => m.id === id);
  if (!message) return;
  try { await navigator.clipboard.writeText(message.content || ''); toast('Message copié.', 'success'); }
  catch { toast('Copie impossible dans ce navigateur.', 'error'); }
}
async function stopChat() {
  if (!state.chat.executionId) return;
  try {
    await api(`/executions/${state.chat.executionId}/cancel`, { method: 'POST', body: { reason: 'cancelled by user' } });
    toast('Annulation demandée.', 'success');
  } catch (error) { toast(error.message, 'error'); }
}
async function editMessage(id) {
  const message = (state.chat.messages || []).find((m) => m.id === id);
  if (!message) return;
  const content = prompt('Modifier le message', message.content || '');
  if (content === null || !content.trim()) return;
  try {
    await api(`/messages/${id}`, { method: 'PUT', body: { content } });
    toast('Message modifié ; les réponses suivantes ont été retirées.', 'success');
    await renderPage();
  } catch (error) { toast(error.message, 'error'); }
}
async function deleteMessage(id) {
  if (!(await ask('Supprimer le message', 'Ce message et les suivants seront supprimés.', 'Supprimer', true))) return;
  try { await api(`/messages/${id}`, { method: 'DELETE' }); toast('Message supprimé.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function regenerateMessage(id) {
  if (!state.chat.conversationId) return;
  try { toast('Régénération…'); await api(`/conversations/${state.chat.conversationId}/regenerate`, { method: 'POST', body: {} }); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
function scrollChat(force = false) {
  const log = $('#chat-log');
  if (!log) return;
  if (force) state.chat.follow = true;
  if (state.chat.follow === false) return;
  const toBottom = () => { log.scrollTop = log.scrollHeight; };
  // Double rAF: the flex layout and markdown/code blocks must be measured first.
  requestAnimationFrame(() => requestAnimationFrame(toBottom));
}

function chatAtBottom(log) {
  return log.scrollHeight - log.scrollTop - log.clientHeight < 80;
}

function chatApprovalBanner() {
  const approvals = state.chat.pendingApprovals || [];
  if (!approvals.length) return '';
  return approvals.map((approval) => `
    <div class="chat-approval">
      <div class="row"><span class="badge warning">approbation requise</span><div class="spacer"></div>
        <span class="small muted">expire ${esc(fmtDate(approval.expires_at))}</span></div>
      <div class="chat-approval-title">${esc(approval.action)}</div>
      <div class="small muted">${esc(approval.tool)}${approval.target ? ` · ${esc(approval.target)}` : ''} · risque ${esc(approval.risk)}</div>
      ${approval.reason ? `<div class="small mt">${esc(approval.reason)}</div>` : ''}
      <details class="mt"><summary class="small muted">Paramètres exacts (empreinte ${esc((approval.fingerprint || '').slice(0, 12))}…)</summary>
        <div class="code small mt">${esc(JSON.stringify(approval.params, null, 2))}</div></details>
      <div class="row-actions mt">
        <button class="btn danger" onclick="S.decideChatApproval('${approval.id}', false)" ${state.chat.approvalBusy ? 'disabled' : ''}>Refuser</button>
        <button class="btn primary" onclick="S.decideChatApproval('${approval.id}', true)" ${state.chat.approvalBusy ? 'disabled' : ''}>Approuver et reprendre</button>
      </div>
    </div>`).join('');
}

async function decideChatApproval(id, approved) {
  if (state.chat.approvalBusy) return;
  state.chat.approvalBusy = true;
  try {
    const result = await api(`/approvals/${id}/${approved ? 'approve' : 'reject'}`, { method: 'POST', body: { note: null } });
    toast(approved ? 'Approuvé — reprise de l’action…' : 'Action refusée.', approved ? 'success' : 'info');
    if (result.resumed?.error) toast(result.resumed.error, 'error');
    if (approved) {
      // Wait for the resumed execution to consume the approval (approved →
      // executed) before refreshing the thread.
      for (let attempt = 0; attempt < 12; attempt += 1) {
        await new Promise((resolve) => setTimeout(resolve, 600));
        try {
          const current = (await api(`/approvals/${id}`)).approval;
          if (current.status !== 'approved') break;
        } catch { break; }
      }
    } else {
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
    await renderPage();
  } catch (error) {
    toast(error.message, 'error');
  } finally {
    state.chat.approvalBusy = false;
  }
}

function setupChatFollow() {
  const log = $('#chat-log');
  if (!log) return;
  if (window.__vexChatObserver) {
    try { window.__vexChatObserver.disconnect(); } catch {}
  }
  const conversation = state.chat.conversationId || 'new';
  if (state.chat.followFor !== conversation) {
    state.chat.followFor = conversation;
    state.chat.follow = true;
  }
  log.addEventListener('scroll', () => {
    state.chat.follow = chatAtBottom(log);
  }, { passive: true });
  const observer = new MutationObserver(() => {
    if (state.chat.follow !== false) scrollChat();
  });
  observer.observe(log, { childList: true, subtree: true, characterData: true });
  window.__vexChatObserver = observer;
  scrollChat(true);
}

function chatModelOptions() {
  const providers = (state.providers || []).filter((p) => p.enabled !== false);
  const selected = `${state.chat.providerId || ''}|${state.chat.model || ''}`;
  let html = `<option value="|" ${selected === '|' ? 'selected' : ''}>Routage automatique</option>`;
  for (const provider of providers) {
    const models = provider.models && provider.models.length
      ? provider.models
      : (provider.default_model ? [{ id: provider.default_model, name: provider.default_model, enabled: true }] : []);
    for (const model of models) {
      const value = `${provider.id}|${model.id}`;
      const disabled = model.enabled === false;
      html += `<option value="${esc(value)}" ${selected === value ? 'selected' : ''} ${disabled ? 'disabled' : ''}>${esc(provider.name)} · ${esc(model.name || model.id)}${model.capabilities?.vision ? ' · vision' : ''}${disabled ? ' (indisponible)' : ''}</option>`;
    }
  }
  return html;
}

async function changeChatModel(value) {
  if (value === '|') { state.chat.providerId = null; state.chat.model = null; toast('Routage automatique.'); return; }
  const [providerId, model] = value.split('|');
  state.chat.providerId = providerId;
  state.chat.model = model;
  toast(`Modèle sélectionné : ${model}`, 'success');
}

async function addChatFiles(files) {
  for (const file of Array.from(files || [])) {
    if (state.chat.attachments.length >= 5) { toast('Maximum 5 pièces jointes.', 'error'); break; }
    const type = file.type || '';
    const officeTypes = ['application/vnd.openxmlformats-officedocument.wordprocessingml.document', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', 'application/vnd.openxmlformats-officedocument.presentationml.presentation'];
    if (file.size > 1_000_000 && type !== 'application/pdf' && !officeTypes.includes(type)) { toast(`${file.name} dépasse 1 Mo.`, 'error'); continue; }
    if (type === 'image/png' || type === 'image/jpeg' || type === 'image/webp') {
      if (file.size > 4_000_000) { toast(`${file.name} dépasse 4 Mo.`, 'error'); continue; }
      if (state.chat.images.length >= 3) { toast('Maximum 3 images.', 'error'); break; }
      const dataUrl = await new Promise((resolve, reject) => { const reader = new FileReader(); reader.onload = () => resolve(reader.result); reader.onerror = reject; reader.readAsDataURL(file); });
      state.chat.images.push({ name: file.name, media_type: type, size: file.size, data_base64: String(dataUrl).split(',')[1] || '', preview: dataUrl });
      continue;
    }
    if (type === 'application/pdf' || officeTypes.includes(type)) {
      if (file.size > 20_000_000) { toast(`${file.name} dépasse 20 Mo.`, 'error'); continue; }
      const dataUrl = await new Promise((resolve, reject) => { const reader = new FileReader(); reader.onload = () => resolve(reader.result); reader.onerror = reject; reader.readAsDataURL(file); });
      state.chat.attachments.push({ name: file.name, media_type: type, size: file.size, data_base64: String(dataUrl).split(',')[1] || '' });
      continue;
    }
    const supported = type.startsWith('text/') || ['application/json', 'application/xml', 'application/x-yaml', 'application/javascript', 'application/typescript', 'application/x-rust', 'application/sql', 'application/csv'].includes(type);
    if (!supported) { toast(`${file.name} : type non pris en charge (PDF, DOCX, XLSX, PPTX, texte, code, JSON, CSV, Markdown, images).`, 'error'); continue; }
    try {
      const content = await file.text();
      if (content.includes('\u0000')) { toast(`${file.name} semble binaire.`, 'error'); continue; }
      state.chat.attachments.push({ name: file.name, media_type: type || 'text/plain', size: file.size, content });
    } catch (error) { toast(`${file.name} : lecture impossible.`, 'error'); }
  }
  renderChatAttachments();
}
function renderChatAttachments() {
  const el = $('#chat-attachments'); if (!el) return;
  const text = state.chat.attachments.map((a, i) => `<span class="badge">${esc(a.name)} · ${Math.ceil(a.size / 1024)} Ko <button class="btn small" style="padding:0 4px;margin-left:4px" onclick="S.removeChatAttachment(${i})">×</button></span>`).join('');
  const images = state.chat.images.map((a, i) => `<span class="badge" style="display:flex;gap:6px;align-items:center;padding:3px 6px"><img src="${a.preview}" alt="" style="width:42px;height:42px;object-fit:cover;border-radius:4px">${esc(a.name)} <button class="btn small" style="padding:0 4px" onclick="S.removeChatImage(${i})">×</button></span>`).join('');
  el.innerHTML = text + images;
}
function removeChatAttachment(index) { state.chat.attachments.splice(index, 1); renderChatAttachments(); }
function removeChatImage(index) { state.chat.images.splice(index, 1); renderChatAttachments(); }
function dropChatFiles(event) { event.preventDefault(); S.addChatFiles(event.dataTransfer?.files); }

async function selectChatAgent(id) {
  state.chat.follow = true;
  state.chat.followFor = null;
  state.chat.agentId = id;
  state.chat.conversationId = null;
  state.chat.messages = [];
  await renderPage();
}
async function newChat() { state.chat.follow = true; state.chat.followFor = null; state.chat.conversationId = null; state.chat.branchId = null; state.chat.branches = []; state.chat.messages = []; state.chat.attachments = []; state.chat.images = []; state.chat.live = ''; await renderPage(); }
async function openConversation(id) {
  state.chat.follow = true;
  state.chat.followFor = null;
  state.chat.conversationId = id;
  await renderPage();
}

function setChatMode(mode) { state.chat.mode = mode; }


function connectChatEvents() {
  if (window.__vexChatEvents) return;
  window.__vexChatEvents = new EventSource('/api/v1/events/stream');
  const onEvent = (type) => (event) => {
    try {
      const data = JSON.parse(event.data);
      const payload = data.payload || {};
      const execution = payload.execution_id || data.execution_id;
      if (state.chat.executionId && execution && execution !== state.chat.executionId) return;
      if (type === 'tool.started') {
        state.chat.activity.unshift({ label: `outil : ${payload.tool || 'inconnu'}`, error: false });
      } else if (type === 'tool.completed') {
        const outcome = payload.outcome || {};
        state.chat.activity.unshift({ label: `résultat : ${payload.tool || 'outil'}`, error: Boolean(outcome.error || outcome.denied) });
      } else if (type === 'approval.requested') {
        state.chat.activity.unshift({ label: 'approbation requise', error: false });
      } else if (type === 'security.alert') {
        state.chat.activity.unshift({ label: `refus : ${payload.reason || 'sécurité'}`, error: true });
      } else {
        return;
      }
      state.chat.activity = state.chat.activity.slice(0, 8);
      if (state.route === 'assistant') {
        renderChatActivity();
        renderChatWitness();
      }
      if (typeof window.__vexTerminalEvent === 'function') {
        window.__vexTerminalEvent(type, payload, data);
      }
    } catch {}
  };
  for (const type of ['tool.started', 'tool.completed', 'approval.requested', 'security.alert']) {
    window.__vexChatEvents.addEventListener(type, onEvent(type));
  }
}
window.addEventListener('load', connectChatEvents);

async function sendChat() {
  const input = $('#chat-input');
  const prompt = input?.value?.trim();
  if (!prompt || !state.chat.agentId || state.chat.sending) return;
  if (state.chat.mode === 'mission') {
    state.chat.sending = true;
    try {
      const created = await api('/missions', { method: 'POST', body: {
        title: prompt.slice(0, 80), objective: prompt, mode: 'balanced',
        agent_ids: [state.chat.agentId], plan: true,
      } });
      state.chat.sending = false;
      toast('Mission planifiée depuis le Chat.', 'success');
      if (input) input.value = '';
      await renderPage();
      if (created.mission?.id) await S.openMission(created.mission.id);
    } catch (error) {
      state.chat.sending = false;
      toast(error.message, 'error');
    }
    return;
  }
  state.chat.sending = true;
  state.chat.executionId = crypto.randomUUID();
  state.chat.live = '';
  state.chat.activity = [];
  renderChatWitness();
  state.chat.messages.push({ role: 'user', content: prompt, created_at: new Date().toISOString() });
  if (input) input.value = '';
  state.chat.follow = true;
  $('#chat-log').innerHTML = renderMessages();
  scrollChat(true);
  try {
    const payload = { prompt, mode: state.chat.mode };
    if (state.chat.executionId) payload.execution_id = state.chat.executionId;
    if (state.chat.conversationId) payload.conversation_id = state.chat.conversationId;
    if (state.chat.providerId) payload.provider_id = state.chat.providerId;
    if (state.chat.model) payload.model = state.chat.model;
    if (state.chat.attachments.length) payload.attachments = state.chat.attachments.map((a) => ({ name: a.name, media_type: a.media_type, content: a.content || '', data_base64: a.data_base64 || null }));
    if (state.chat.images.length) payload.images = state.chat.images.map((a) => ({ media_type: a.media_type, data_base64: a.data_base64 }));
    const result = await api(`/agents/${state.chat.agentId}/run`, { method: 'POST', body: payload });
    state.chat.conversationId = result.conversation_id || state.chat.conversationId;
    if (result.execution_id) state.chat.executionId = result.execution_id;
    if (result.status === 'completed') { state.chat.attachments = []; state.chat.images = []; }
    if (result.provider_id) state.chat.providerId = result.provider_id;
    if (result.model) state.chat.model = result.model;
    state.chat.live = '';
    state.chat.sending = false;
    if (result.execution_id) state.chat.executionId = result.execution_id;
    if (result.status === 'waiting_approval') {
      toast('Action en attente : décidez directement dans la conversation.', 'info');
      if (result.approval) state.chat.pendingApprovals = [result.approval];
      state.chat.messages.push({ role: 'assistant', content: `${result.content || ''}\n\n⏸ Action en attente d’approbation (${result.approval?.action || result.approval?.tool || 'action'}). Utilisez la carte ci-dessous pour approuver ou refuser.`, created_at: new Date().toISOString() });
    } else if (result.status === 'failed') {
      toast(result.error || 'Échec de l’agent', 'error');
      state.chat.messages.push({ role: 'assistant', content: `Erreur : ${result.error || 'inconnue'}`, created_at: new Date().toISOString() });
    }
    await renderPage();
  } catch (error) {
    state.chat.sending = false;
    state.chat.live = '';
    toast(error.message, 'error');
    await renderPage();
  }
}

// ---------------------------------------------------------------- conversations
async function renderConversations(root) {
  await loadConversations();
  root.innerHTML = `<div class="page-head"><div><h2>Conversations</h2><p>Historique persistant des échanges avec vos agents.</p></div><div class="page-actions"><button class="btn primary" onclick="S.nav('assistant')">Nouvelle conversation</button></div></div>
    <div class="card"><div class="card-header"><h3>Conversations</h3><div class="spacer"></div><input class="input" id="conversation-search" placeholder="Rechercher…" oninput="S.filterConversations(this.value)" style="width:240px"></div><div class="list" id="conversation-list">${conversationRows(state.conversations)}</div></div>`;
}
function conversationRows(conversations) {
  return conversations.length ? conversations.map((c) => `<div class="list-row pointer" onclick="S.openConversationFromList('${c.id}')"><div class="list-main"><div class="list-title">${esc(c.title)}</div><div class="list-sub">${relTime(c.updated_at)} · ${c.message_count || 0} messages</div></div><div class="list-actions"><button class="btn small" onclick="event.stopPropagation();S.renameConversation('${c.id}')">Renommer</button><button class="btn danger small" onclick="event.stopPropagation();S.deleteConversation('${c.id}')">Supprimer</button><span class="badge mono">${shortId(c.id)}</span></div></div>`).join('') : emptyRow('Aucune conversation', 'Lancez une conversation depuis l’assistant.');
}
function filterConversations(query) {
  const q = query.trim().toLowerCase();
  const filtered = (state.conversations || []).filter((c) => c.title.toLowerCase().includes(q));
  const list = $('#conversation-list'); if (list) list.innerHTML = conversationRows(filtered);
}
async function renameConversation(id) {
  const conversation = (state.conversations || []).find((c) => c.id === id);
  const title = prompt('Nouveau titre', conversation?.title || '');
  if (!title || !title.trim()) return;
  try { await api(`/conversations/${id}`, { method: 'PUT', body: { title: title.trim() } }); toast('Conversation renommée.', 'success'); await renderPage(); }
  catch (error) { toast(error.message, 'error'); }
}
async function openConversationFromList(id) { state.chat.conversationId = id; state.route = 'assistant'; location.hash = '#assistant'; updateActiveNav(); await renderPage(); }
async function deleteConversation(id) {
  if (!(await ask('Supprimer la conversation', 'Les messages de cette conversation seront supprimés définitivement.', 'Supprimer', true))) return;
  try {
    await api(`/conversations/${id}`, { method: 'DELETE' });
    if (state.chat.conversationId === id) { state.chat.conversationId = null; state.chat.messages = []; state.chat.storedAttachments = []; }
    toast('Conversation supprimée.');
    await renderPage();
  } catch (error) { toast(error.message, 'error'); }
}

// ---------------------------------------------------------------- agents
async function renderAgents(root) {
  await Promise.all([loadAgents(), loadProviders(), loadTools()]);
  const agents = state.agents.filter((a) => a.status !== 'archived');
  root.innerHTML = `<div class="page-head"><div><h2>Agents</h2><p>Chaque agent possède ses instructions, ses outils, ses limites et ses permissions. Les droits ne sont jamais hérités automatiquement.</p></div>
    <div class="page-actions"><button class="btn primary" onclick="S.openAgentModal()">Créer un agent</button></div></div>
    <div class="grid cols-3">${agents.length ? agents.map(agentCard).join('') : `<div class="card"><div class="empty"><h3>Aucun agent</h3><p>Créez votre premier agent et donnez-lui un rôle précis.</p><button class="btn primary mt" onclick="S.openAgentModal()">Créer un agent</button></div></div>`}</div>`;
}
function agentCard(agent) {
  return `<div class="card pad"><div class="row"><div style="width:38px;height:38px;border-radius:11px;background:var(--violet-soft);color:var(--violet);display:grid;place-items:center;font-weight:700">${esc(agent.avatar || 'S')}</div><div><div style="font-weight:600">${esc(agent.name)}</div><div class="small muted">${esc(agent.role)}</div></div><div class="spacer"></div>${badge(agent.status)}</div>
    <p class="small muted" style="min-height:36px;margin:12px 0">${esc(agent.description || 'Aucune description.')}</p>
    <div class="row wrap small"><span class="badge mono">${esc(agent.model || 'auto')}</span><span class="badge">${(agent.tools || []).length} outils</span><span class="badge">${agent.stats?.tasks_completed || 0} tâches</span></div>
    <div class="divider"></div><div class="row"><button class="btn small" onclick="S.openAgentDetail('${agent.id}')">Inspecter</button><button class="btn small" onclick="S.openAgentModal('${agent.id}')">Modifier</button><div class="spacer"></div><button class="btn primary small" onclick="S.openAgentRun('${agent.id}')">Tester</button></div></div>`;
}
