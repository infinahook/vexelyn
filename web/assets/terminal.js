// ---------------------------------------------------------------- terminal
// VEXELYN Terminal Command Center.
//
// One PTY session per tab, kept alive server-side; the browser attaches to a
// session id over WebSocket and replays the bounded server ring buffer. The
// user shell is a real shell and is deliberately not filtered by the
// PolicyEngine; agent tool executions stay in their own console.

const TERM_FONTS = ['ui-monospace, SFMono-Regular, Menlo, Consolas, monospace'];

function termRemember() {
  try {
    if (state.term.activeId) localStorage.setItem('vexelyn.terminal.session', state.term.activeId);
  } catch {}
}
function termRememberedSession() {
  try { return localStorage.getItem('vexelyn.terminal.session'); } catch { return null; }
}

function termSessionById(id) {
  return (state.term.sessions || []).find((session) => session.id === id) || null;
}
function termActive() {
  return termSessionById(state.term.activeId) || null;
}
function termSplit() {
  return termSessionById(state.term.splitId) || null;
}
function termVisible() {
  return [termActive(), termSplit()].filter(Boolean);
}

// --------------------------------------------------------------- xterm setup
function termOptions(fontSize) {
  return {
    cursorBlink: true,
    cursorStyle: 'bar',
    fontFamily: TERM_FONTS[0],
    fontSize: fontSize || 13,
    fontWeight: 450,
    lineHeight: 1.2,
    letterSpacing: 0,
    scrollback: 10000,
    allowProposedApi: false,
    allowTransparency: false,
    macOptionIsMeta: true,
    theme: {
      background: '#05070d', foreground: '#d7fff5', cursor: '#35e0c2', cursorAccent: '#05070d',
      selectionBackground: 'rgba(53,224,194,.28)',
      black: '#0b0d10', red: '#ff6b7a', green: '#4ade80', yellow: '#f6c177', blue: '#7aa2ff',
      magenta: '#c792ea', cyan: '#35e0c2', white: '#e6edf3', brightBlack: '#5b6673',
      brightRed: '#ff8a95', brightGreen: '#77e6a0', brightYellow: '#ffd79a', brightBlue: '#9bb8ff',
      brightMagenta: '#dbb3ff', brightCyan: '#7ff0dc', brightWhite: '#ffffff',
    },
  };
}

function termPaneHtml(session) {
  return `<div class="term-pane" data-session="${esc(session.id)}">
    <div class="term-pane-head">
      <span class="term-dot" data-role="dot"></span>
      <span class="term-pane-title" data-role="title">${esc(session.title)}</span>
      <span class="term-pane-meta" data-role="meta"></span>
      <span class="spacer"></span>
      <span class="term-pane-dims" data-role="dims">—</span>
      <button class="btn small ghost" data-role="split-h" title="Diviser horizontalement">⇄</button>
      <button class="btn small ghost" data-role="split-v" title="Diviser verticalement">⇅</button>
      <button class="btn small ghost" data-role="close" title="Fermer cette session">×</button>
    </div>
    <div class="term-host" data-role="host"></div>
  </div>`;
}

function termEnsureEmulator(session) {
  const pane = document.querySelector(`.term-pane[data-session="${session.id}"]`);
  if (!pane) return null;
  const host = pane.querySelector('[data-role="host"]');
  session.pane = pane;
  session.host = host;
  const dot = pane.querySelector('[data-role="dot"]');
  const meta = pane.querySelector('[data-role="meta"]');
  const dims = pane.querySelector('[data-role="dims"]');
  if (session.term) return session.term;
  if (!host || !window.Terminal) return null;
  const term = new window.Terminal(termOptions(state.term.fontSize));
  const fit = new window.FitAddon.FitAddon();
  term.loadAddon(fit);
  // Handlers must exist before open()/fit(): the first resize already carries
  // the real dimensions and must reach the PTY.
  term.onData((data) => termSendInput(session, data));
  term.onResize(({ cols, rows }) => {
    session.cols = cols;
    session.rows = rows;
    if (dims) dims.textContent = `${cols} × ${rows}`;
    if (session.ws?.readyState === WebSocket.OPEN) {
      session.ws.send(JSON.stringify({ type: 'resize', cols, rows }));
    }
  });
  term.onTitleChange((title) => {
    if (title && title !== session.title && !session.renamed) {
      session.remoteTitle = String(title).slice(0, 120);
      if (meta) meta.textContent = session.remoteTitle;
    }
  });
  term.open(host);
  session.term = term;
  session.fit = fit;
  session.dot = dot;
  session.metaEl = meta;
  session.dimsEl = dims;
  const observer = new ResizeObserver(() => {
    if (!session.term || pane.offsetParent === null) return;
    requestAnimationFrame(() => termFit(session));
  });
  observer.observe(host);
  session.ro = observer;
  pane.querySelector('[data-role="close"]')?.addEventListener('click', () => termClose(session.id));
  pane.querySelector('[data-role="split-h"]')?.addEventListener('click', () => termSplitWith(session.id, 'row'));
  pane.querySelector('[data-role="split-v"]')?.addEventListener('click', () => termSplitWith(session.id, 'column'));
  pane.querySelector('[data-role="title"]')?.addEventListener('dblclick', () => termRename(session.id));
  host.addEventListener('mouseup', () => termUpdateSelectionHint());
  return term;
}

function termFit(session) {
  if (!session?.term || !session.host) return;
  const width = session.host.clientWidth;
  const height = session.host.clientHeight;
  if (width < 40 || height < 40) return;
  try { session.fit.fit(); } catch { return; }
  if (session.ws?.readyState === WebSocket.OPEN) {
    session.ws.send(JSON.stringify({ type: 'resize', cols: session.term.cols, rows: session.term.rows }));
  }
}

function termFitVisible() {
  requestAnimationFrame(() => {
    for (const session of termVisible()) termFit(session);
  });
}

function termSendInput(session, data) {
  if (session.ws?.readyState === WebSocket.OPEN) {
    session.ws.send(JSON.stringify({ type: 'input', data }));
  }
}

// --------------------------------------------------------------- session flow
function termNewModel(view) {
  return {
    id: view.id,
    title: view.title || view.cwd || 'terminal',
    shell: view.shell || '',
    cwd: view.cwd || '',
    cols: view.cols || 0,
    rows: view.rows || 0,
    alive: view.alive !== false,
    attached: Number(view.attached) || 0,
    status: 'idle',
    ws: null,
    term: null,
    fit: null,
    ro: null,
    pane: null,
    host: null,
    reconnecting: false,
    renamed: false,
    remoteTitle: '',
  };
}

async function termCreateSession(options = {}) {
  const payload = {
    title: options.title || `Terminal ${(state.term.sessions?.length || 0) + 1}`,
    shell: options.shell || undefined,
    cwd: options.cwd || undefined,
    cols: 100,
    rows: 30,
  };
  const data = await api('/terminal/sessions', { method: 'POST', body: payload });
  const session = termNewModel(data.session);
  state.term.sessions.push(session);
  if (!state.term.activeId) state.term.activeId = session.id;
  return session;
}

async function termLoadSessions() {
  const data = await api('/terminal/sessions');
  state.term.sessions = (data.sessions || []).map(termNewModel);
  state.term.maxSessions = data.max_sessions || 8;
}

async function termBootstrap() {
  await termLoadSessions();
  if (!state.term.sessions.length) {
    await termCreateSession({});
  }
  const ordered = state.term.sessions;
  const remembered = termRememberedSession();
  if (!state.term.activeId) {
    state.term.activeId = ordered.some((session) => session.id === remembered)
      ? remembered
      : (ordered[ordered.length - 1]?.id || null);
  }
  if (!ordered.some((session) => session.id === state.term.activeId)) {
    state.term.activeId = ordered[ordered.length - 1]?.id || null;
  }
  termRemember();
  if (state.term.splitId && !ordered.some((session) => session.id === state.term.splitId)) {
    state.term.splitId = null;
  }
}

function termAttach(session) {
  if (!session || session.ws?.readyState === WebSocket.OPEN || session.reconnecting) return;
  const protocol = location.protocol === 'https:' ? 'wss' : 'ws';
  const term = termEnsureEmulator(session);
  if (!term) return;
  if (session.host) termFit(session);
  const cols = term.cols || 100;
  const rows = term.rows || 30;
  const ws = new WebSocket(`${protocol}://${location.host}/api/v1/terminal/ws?session=${encodeURIComponent(session.id)}&cols=${cols}&rows=${rows}`);
  ws.binaryType = 'arraybuffer';
  session.ws = ws;
  session.status = 'connecting';
  termPaintSession(session);
  ws.onopen = () => {
    if (session.ws !== ws) return;
    session.status = 'connected';
    session.alive = true;
    // Always synchronise the PTY with the real fitted size.
    ws.send(JSON.stringify({ type: 'resize', cols: term.cols, rows: term.rows }));
    termPaintSession(session);
    termFit(session);
    term.focus();
  };
  ws.onclose = () => {
    if (session.ws !== ws) return;
    session.ws = null;
    if (session.status !== 'exited') session.status = 'disconnected';
    termPaintSession(session);
  };
  ws.onerror = () => {
    if (session.ws === ws) {
      session.status = 'error';
      termPaintSession(session);
    }
  };
  ws.onmessage = (event) => {
    if (!session.term) return;
    if (typeof event.data === 'string') {
      let control = null;
      try { control = JSON.parse(event.data); } catch {}
      if (control) {
        if (control.type === 'attached') {
          if (control.title && !session.renamed) session.title = control.title;
          termPaintSession(session);
        } else if (control.type === 'pong') {
          session.alive = Boolean(control.alive);
        }
        return;
      }
      session.term.write(event.data);
      return;
    }
    if (event.data instanceof ArrayBuffer) {
      session.term.write(new Uint8Array(event.data));
    } else if (event.data instanceof Blob) {
      event.data.arrayBuffer().then((buffer) => session.term?.write(new Uint8Array(buffer))).catch(() => {});
    }
  };
  term.focus();
}

function termDetachSession(session, keepStatus = false) {
  const ws = session.ws;
  session.ws = null;
  if (ws) {
    ws.onclose = null;
    try { ws.close(); } catch {}
  }
  if (!keepStatus) {
    session.status = 'idle';
    termPaintSession(session);
  }
}

/** Route change: release browser resources, never kill the server-side PTY. */
function termNavAway() {
  for (const session of state.term.sessions || []) {
    termDetachSession(session, true);
    session.ro?.disconnect();
    session.ro = null;
    try { session.term?.dispose(); } catch {}
    session.term = null;
    session.fit = null;
    session.pane = null;
    session.host = null;
  }
  state.term.sessions = [];
  state.term.activeId = null;
  state.term.splitId = null;
  clearInterval(state.term.systemTimer);
  state.term.systemTimer = null;
  clearInterval(state.term.cargoTimer);
  state.term.cargoTimer = null;
  if (window.__vexTerminalEvent) window.__vexTerminalEvent = null;
}

function termPaintSession(session) {
  if (!session) return;
  const pane = session.pane || document.querySelector(`.term-pane[data-session="${session.id}"]`);
  if (!pane) return;
  session.pane = pane;
  const dot = pane.querySelector('[data-role="dot"]');
  if (dot) dot.className = `term-dot ${session.status}`;
  const title = pane.querySelector('[data-role="title"]');
  if (title) title.textContent = session.title;
  const meta = pane.querySelector('[data-role="meta"]');
  if (meta) {
    const suffix = session.status === 'exited' ? ' · processus terminé' : '';
    meta.textContent = `${session.shell ? session.shell.split('/').pop() : 'shell'}${suffix}`;
  }
  termRenderTabs();
  const status = $('#term-status');
  if (status) {
    const active = termActive();
    const label = { connected: 'PTY connecté', connecting: 'connexion…', disconnected: 'déconnecté', error: 'erreur WebSocket', exited: 'processus terminé', idle: 'inactif' }[active?.status || 'idle'] || 'inactif';
    const tone = { connected: 'success', connecting: 'warning', disconnected: 'danger', error: 'danger', exited: 'warning', idle: '' }[active?.status || 'idle'] || '';
    status.textContent = label;
    status.className = `badge ${tone}`;
  }
}

// ---------------------------------------------------------------------- view
async function renderTerminal(root) {
  if (typeof S.termDispose === 'function' && state.term.sessions?.length) S.termDispose();
  state.term.tab = 'shell';
  await Promise.all([loadAgents(), loadMissions(), loadTerminalExecutions()]);
  root.innerHTML = `<div class="page-head term-page-head"><div><h2>Terminal</h2><p>Command center : shell réel, sessions multiples, console des agents, système, Git et Cargo. Les commandes manuelles ne sont pas filtrées par le PolicyEngine ; les outils des agents le sont et restent séparés.</p></div>
      <div class="page-actions"><button class="btn small" onclick="S.termPalette()" title="Ctrl/Cmd + K">Palette ⌘K</button><span class="badge" id="term-status">inactif</span></div></div>
    <div class="term-workspace" id="term-workspace">
      <section class="term-main">
        <div class="term-tabbar" id="term-tabs"></div>
        <div class="term-toolbar">
          <button class="btn small" onclick="S.termNew()">+ Session</button>
          <button class="btn small" onclick="S.termReconnect()">Reconnecter</button>
          <button class="btn small" onclick="S.termClear()">Effacer</button>
          <button class="btn small" onclick="S.termCopy()">Copier</button>
          <button class="btn small" onclick="S.termPaste()">Coller</button>
          <span class="spacer"></span>
          <select class="select small" id="term-font" title="Taille de police">${[11, 12, 13, 14, 15, 16, 18].map((size) => `<option value="${size}" ${size === state.term.fontSize ? 'selected' : ''}>${size} px</option>`).join('')}</select>
          <button class="btn small ghost" onclick="S.termToggleSplit('row')" title="Panneaux côte à côte">⇄</button>
          <button class="btn small ghost" onclick="S.termToggleSplit('column')" title="Panneaux empilés">⇅</button>
          <button class="btn small ghost" id="term-dock-toggle" onclick="S.termToggleDock()" title="Panneaux latéraux">▤</button>
        </div>
        <div class="term-stage" id="term-stage"></div>
        <div class="term-footer"><span class="small muted" id="term-cwd"></span><span class="spacer"></span><span class="small muted" id="term-selection"></span></div>
      </section>
      <aside class="term-dock" id="term-dock">
        <div class="term-dock-resize" id="term-dock-resize"></div>
        <div class="term-dock-head" id="term-dock-head"></div>
        <div class="term-dock-body" id="term-dock-body"></div>
      </aside>
    </div>`;
  $('#term-font')?.addEventListener('change', (event) => S.termFont(event.target.value));
  termBindDockResize();
  try {
    await termBootstrap();
  } catch (error) {
    toast(`Terminal indisponible : ${error.message}`, 'error');
  }
  termRenderStage();
  termRenderTabs();
  termRenderDock();
  termLayoutHeight();
  for (const session of termVisible()) {
    termEnsureEmulator(session);
    termAttach(session);
  }
  termFitVisible();
  termUpdateFooter();
  window.__vexTerminalEvent = terminalSseEvent;
}

function termRenderTabs() {
  const bar = $('#term-tabs');
  if (!bar) return;
  const sessions = state.term.sessions || [];
  const tabs = sessions.map((session) => `<button class="term-tab ${session.id === state.term.activeId ? 'active' : ''} ${session.status}" data-session="${esc(session.id)}" onclick="S.termActivate('${session.id}')" title="Double-clic pour renommer">
      <span class="term-dot ${session.status}"></span><span class="term-tab-label">${esc(session.title)}</span>
      ${session.id === state.term.splitId ? '<span class="badge violet tiny">split</span>' : ''}
      <span class="term-tab-close" onclick="event.stopPropagation();S.termClose('${session.id}')">×</span>
    </button>`).join('');
  const atLimit = sessions.length >= (state.term.maxSessions || 8);
  bar.innerHTML = `${tabs}<button class="term-tab-add" ${atLimit ? 'disabled title="Limite de sessions atteinte"' : ''} onclick="S.termNew()">+</button>
    <span class="spacer"></span>
    <span class="small muted">${sessions.length}/${state.term.maxSessions || 8}</span>`;
  bar.querySelectorAll('.term-tab').forEach((node) => {
    node.addEventListener('dblclick', (event) => {
      if (event.target.classList.contains('term-tab-close')) return;
      S.termRename(node.dataset.session);
    });
  });
}

function termRenderStage() {
  const stage = $('#term-stage');
  if (!stage) return;
  const visible = termVisible();
  const splitDir = state.term.splitId ? state.term.splitDir : null;
  stage.className = `term-stage ${splitDir ? `split-${splitDir}` : ''}`;
  stage.style.setProperty('--term-split', String(state.term.splitRatio || 0.5));
  // Every session keeps a persistent pane: a re-created host would orphan the
  // xterm DOM and freeze the terminal. Hidden panes are display:none only.
  for (const session of state.term.sessions) {
    if (!stage.querySelector(`.term-pane[data-session="${session.id}"]`)) {
      stage.insertAdjacentHTML('beforeend', termPaneHtml(session));
    }
  }
  const wanted = visible.filter(Boolean);
  for (const pane of [...stage.querySelectorAll('.term-pane')]) {
    const shown = wanted.some((session) => session.id === pane.dataset.session);
    pane.classList.toggle('hidden', !shown);
  }
  // Keep the split handle between the two visible panes.
  const handle = stage.querySelector('.term-split-handle') || document.createElement('div');
  handle.className = 'term-split-handle';
  handle.id = 'term-split-handle';
  handle.title = 'Glisser pour redimensionner';
  if (wanted.length === 2) {
    const first = stage.querySelector(`[data-session="${wanted[0].id}"]`);
    const second = stage.querySelector(`[data-session="${wanted[1].id}"]`);
    if (first && second) {
      stage.appendChild(first);
      first.after(handle);
      stage.appendChild(second);
      if (!handle.dataset.bound) {
        handle.dataset.bound = '1';
        termBindSplitHandle(handle);
      }
    }
  } else {
    handle.remove();
  }
}

function termSetVisible(session) {
  termRenderStage();
  termEnsureEmulator(session);
  if (session && !session.ws) termAttach(session);
  termFitVisible();
  termUpdateFooter();
}

function termActivate(id) {
  if (!state.term.activeId || state.term.activeId === state.term.splitId) {
    state.term.activeId = id;
  } else if (id === state.term.splitId) {
    state.term.splitId = state.term.activeId;
    state.term.activeId = id;
  } else {
    state.term.activeId = id;
  }
  if (state.term.splitId === state.term.activeId) state.term.splitId = null;
  termRemember();
  termSetVisible(termActive());
  termRenderTabs();
}

async function termNew() {
  try {
    const session = await termCreateSession({});
    state.term.activeId = session.id;
    termRemember();
    termSetVisible(session);
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function termClose(id) {
  const session = termSessionById(id);
  if (!session) return;
  try { await api(`/terminal/sessions/${id}`, { method: 'DELETE' }); } catch (error) { toast(error.message, 'error'); }
  termDetachSession(session, true);
  session.ro?.disconnect();
  try { session.term?.dispose(); } catch {}
  session.pane?.remove();
  state.term.sessions = state.term.sessions.filter((item) => item.id !== id);
  if (state.term.splitId === id) state.term.splitId = null;
  if (state.term.activeId === id) state.term.activeId = state.term.sessions[0]?.id || null;
  termRemember();
  if (!state.term.sessions.length) {
    try { await termCreateSession({}); } catch {}
  }
  termRenderStage();
  for (const visible of termVisible()) {
    termEnsureEmulator(visible);
    if (!visible.ws) termAttach(visible);
  }
  termFitVisible();
  termRenderTabs();
  termUpdateFooter();
}

/** Close sessions that are alive server-side but attached to nobody. */
async function termClean() {
  const keep = new Set([state.term.activeId, state.term.splitId].filter(Boolean));
  const stale = (state.term.sessions || []).filter((session) => !keep.has(session.id) && !session.attached);
  if (!stale.length) { toast('Aucune session inactive à fermer.', 'info'); return; }
  for (const session of stale) {
    try { await api(`/terminal/sessions/${session.id}`, { method: 'DELETE' }); } catch {}
    termDetachSession(session, true);
    session.ro?.disconnect();
    try { session.term?.dispose(); } catch {}
    session.pane?.remove();
  }
  state.term.sessions = state.term.sessions.filter((session) => !stale.includes(session));
  termRenderStage();
  termRenderTabs();
  toast(`${stale.length} session(s) inactive(s) fermée(s).`, 'success');
}

async function termRename(id) {
  const session = termSessionById(id);
  if (!session) return;
  const pane = session.pane || document.querySelector(`.term-pane[data-session="${id}"]`);
  const title = pane?.querySelector('[data-role="title"]');
  if (!title) return;
  const input = document.createElement('input');
  input.className = 'term-rename';
  input.value = session.title;
  title.replaceWith(input);
  input.focus();
  input.select();
  const commit = async (save) => {
    const value = input.value.trim();
    const restored = document.createElement('span');
    restored.dataset.role = 'title';
    restored.className = 'term-pane-title';
    if (save && value) {
      try {
        await api(`/terminal/sessions/${id}`, { method: 'PATCH', body: { title: value } });
        session.title = value;
        session.renamed = true;
      } catch (error) { toast(error.message, 'error'); }
    }
    restored.textContent = session.title;
    input.replaceWith(restored);
    termRenderTabs();
  };
  input.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') { event.preventDefault(); commit(true); }
    if (event.key === 'Escape') { event.preventDefault(); commit(false); }
  });
  input.addEventListener('blur', () => commit(true));
}

async function termSplitWith(id, direction) {
  state.term.splitDir = direction === 'column' ? 'column' : 'row';
  const active = termSessionById(id) || termActive();
  if (active) state.term.activeId = active.id;
  if (!state.term.splitId || state.term.splitId === state.term.activeId) {
    const other = (state.term.sessions || []).find((session) => session.id !== state.term.activeId);
    if (other) state.term.splitId = other.id;
    else {
      try {
        const created = await termCreateSession({});
        state.term.splitId = created.id;
      } catch (error) { toast(error.message, 'error'); return; }
    }
  }
  termSetVisible(termActive());
  termEnsureEmulator(termSplit());
  termAttach(termSplit());
  termFitVisible();
}

function termToggleSplit(direction) {
  if (state.term.splitId) {
    state.term.splitId = null;
    termRenderStage();
    termFitVisible();
    termUpdateFooter();
    return;
  }
  termSplitWith(state.term.activeId, direction);
}

function termBindSplitHandle(handle) {
  handle = handle || $('#term-split-handle');
  const stage = $('#term-stage');
  if (!handle || !stage) return;
  handle.addEventListener('pointerdown', (event) => {
    event.preventDefault();
    handle.setPointerCapture(event.pointerId);
    const move = (moveEvent) => {
      const rect = stage.getBoundingClientRect();
      const ratio = state.term.splitDir === 'column'
        ? (moveEvent.clientY - rect.top) / rect.height
        : (moveEvent.clientX - rect.left) / rect.width;
      state.term.splitRatio = Math.min(0.8, Math.max(0.2, ratio));
      stage.style.setProperty('--term-split', String(state.term.splitRatio));
      termFitVisible();
    };
    const up = () => {
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', up);
      termFitVisible();
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
  });
}

function termBindDockResize() {
  const handle = $('#term-dock-resize');
  const dock = $('#term-dock');
  if (!handle || !dock) return;
  handle.addEventListener('pointerdown', (event) => {
    event.preventDefault();
    handle.setPointerCapture(event.pointerId);
    const move = (moveEvent) => {
      const width = Math.min(680, Math.max(300, window.innerWidth - moveEvent.clientX));
      dock.style.width = `${width}px`;
      termFitVisible();
    };
    const up = () => {
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', up);
      termFitVisible();
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
  });
}

function termLayoutHeight() {
  const workspace = $('#term-workspace');
  if (!workspace) return;
  // Measure the workspace's own top after collapsing it, so the result accounts
  // for the page header and toolbar instead of assuming a fixed chrome height.
  const previous = workspace.style.height;
  workspace.style.height = '0px';
  const top = workspace.getBoundingClientRect().top + window.scrollY;
  const height = Math.max(420, window.innerHeight - top - 14);
  workspace.style.height = `${height}px`;
  if (previous === `${height}px`) return;
  termFitVisible();
}

// --------------------------------------------------------------- toolbar
function termReconnect() {
  const session = termActive();
  if (!session) return;
  if (!session.alive) {
    // The shell is gone: a reconnect is a new execution, not a resume.
    termClose(session.id).then(() => termNew());
    return;
  }
  termDetachSession(session, true);
  termAttach(session);
  toast('Session réattachée.', 'success');
}

function termClear() { termActive()?.term?.clear(); termActive()?.term?.focus(); }
function termCopy() {
  const text = termActive()?.term?.getSelection() || '';
  if (!text) { toast('Sélectionnez du texte dans le terminal.', 'error'); return; }
  navigator.clipboard.writeText(text).then(() => toast('Sélection copiée.', 'success')).catch(() => toast('Copie refusée par le navigateur.', 'error'));
}
async function termPaste() {
  try {
    const text = await navigator.clipboard.readText();
    if (text) termActive()?.term?.paste(text);
  } catch { toast('Collage refusé par le navigateur.', 'error'); }
}
function termFont(size) {
  const value = Math.min(22, Math.max(10, Number(size) || 13));
  state.term.fontSize = value;
  for (const session of state.term.sessions || []) {
    if (session.term) session.term.options.fontSize = value;
  }
  termFitVisible();
}
function termUpdateSelectionHint() {
  const el = $('#term-selection');
  if (!el) return;
  const text = termActive()?.term?.getSelection() || '';
  el.textContent = text ? `${text.length} caractère(s) sélectionné(s)` : '';
}
function termUpdateFooter() {
  const el = $('#term-cwd');
  const session = termActive();
  if (el && session) el.textContent = `${session.shell || 'shell'} · ${session.cwd || ''}`;
}


// --------------------------------------------------------------- assistant dock
function termAssistantState() {
  if (!state.term.assistant) {
    state.term.assistant = { mode: 'generate', prompt: '', command: '', output: '', answer: '', risk: null, busy: false, error: null, mode_label: '' };
  }
  return state.term.assistant;
}

function termSelectionText() {
  return String(termActive()?.term?.getSelection() || '').trim();
}

function termRecentOutput(lines = 60) {
  const term = termActive()?.term;
  if (!term) return '';
  const buffer = term.buffer.active;
  const output = [];
  for (let index = Math.max(0, buffer.length - lines); index < buffer.length; index += 1) {
    const line = buffer.getLine(index);
    const text = line ? line.translateToString(true) : '';
    if (text.trim()) output.push(text);
  }
  return output.join('\n');
}

function termAssistantEscape(value) {
  return esc(String(value || ''));
}

function termRenderMarkdown(value) {
  const text = String(value || '');
  const parts = text.split(/```/);
  return parts.map((part, index) => {
    if (index % 2 === 1) {
      const body = part.replace(/^[a-zA-Z0-9_-]+\n/, '');
      return `<pre class="term-pre term-answer-code">${esc(body.replace(/\n$/, ''))}</pre>`;
    }
    return termAssistantEscape(part).replace(/`([^`]+)`/g, '<code>$1</code>').replace(/\n/g, '<br>');
  }).join('');
}

function termAssistantFirstCommand(answer) {
  const match = String(answer || '').match(/```(?:bash|sh|shell)?\n([\s\S]*?)```/);
  return match ? match[1].trim() : '';
}

function termRenderAssistant(body) {
  const assistant = termAssistantState();
  const risk = assistant.risk;
  const riskTone = { low: 'success', medium: 'warning', high: 'danger', critical: 'danger' };
  body.innerHTML = `<div class="term-dock-section">
      <div class="term-dock-section-head"><h4>Assistant terminal</h4><span class="small muted">AgentRuntime · sans outil</span></div>
      <select class="select small" id="term-assistant-mode" onchange="S.termAssistantMode(this.value)">
        ${[['generate', 'Proposer une commande'], ['explain', 'Expliquer une commande'], ['diagnose', 'Diagnostiquer une erreur'], ['fix', 'Proposer une correction'], ['script', 'Générer un script']].map(([value, label]) => `<option value="${value}" ${assistant.mode === value ? 'selected' : ''}>${label}</option>`).join('')}
      </select>
      <textarea class="input small term-assistant-prompt" id="term-assistant-prompt" rows="3" placeholder="${esc(assistant.mode === 'explain' ? 'Question sur la commande sélectionnée…' : 'Décrivez l’objectif ou le problème…')}" oninput="S.termAssistantField('prompt', this.value)">${esc(assistant.prompt)}</textarea>
      <details class="mt" ${assistant.command || assistant.output ? 'open' : ''}><summary class="small muted pointer">Contexte (commande, sortie)</summary>
        <input class="input small mono mt" id="term-assistant-command" placeholder="commande concernée" value="${esc(assistant.command)}" oninput="S.termAssistantField('command', this.value)">
        <textarea class="input small mono term-assistant-output mt" id="term-assistant-output" rows="4" placeholder="sortie ou erreur observée" oninput="S.termAssistantField('output', this.value)">${esc(assistant.output)}</textarea>
        <div class="row wrap mt"><button class="btn small ghost" onclick="S.termAssistantFillSelection()">Depuis la sélection</button><button class="btn small ghost" onclick="S.termAssistantFillOutput()">Sortie récente</button><button class="btn small ghost" onclick="S.termAssistantClearContext()">Vider</button></div>
      </details>
      <div class="row wrap mt"><button class="btn small" onclick="S.termAssistantAnalyze()">Analyser le risque</button><button class="btn small" onclick="S.termAssistantAsk()" ${assistant.busy ? 'disabled' : ''}>${assistant.busy ? 'Interrogation…' : 'Demander à l’IA'}</button><span class="spacer"></span><button class="btn small ghost" onclick="S.termAssistantInsert()" title="Insérer la première commande proposée dans le shell actif">Insérer</button></div>
      ${risk ? `<div class="term-risk mt"><div class="row"><span class="badge ${riskTone[risk.level] || 'violet'}">risque ${esc(risk.level)}</span><span class="spacer"></span><span class="small muted">${risk.reversible ? 'réversible' : 'irréversible'}</span></div>${(risk.findings || []).map((finding) => `<div class="small term-risk-row"><span class="badge tiny ${riskTone[finding.level] || ''}">${esc(finding.level)}</span> ${esc(finding.reason)}</div>`).join('') || '<div class="small muted">Aucun motif particulier détecté ; cela ne prouve pas que la commande est sûre.</div>'}<div class="small muted mt">${esc(risk.note || '')}</div></div>` : ''}
      ${assistant.error ? `<div class="term-error mt">${esc(assistant.error)}</div>` : ''}
      ${assistant.answer ? `<div class="term-answer mt">${termRenderMarkdown(assistant.answer)}</div>` : '<div class="muted small mt">L’assistant utilise le provider configuré ; sans provider, la demande échoue explicitement.</div>'}
    </div>`;
}

function termAssistantMode(value) {
  const assistant = termAssistantState();
  assistant.mode = value;
  assistant.answer = '';
  assistant.error = null;
  termRenderAssistant($('#term-dock-body'));
}

function termAssistantField(name, value) {
  termAssistantState()[name] = value;
}

function termAssistantFillSelection() {
  const assistant = termAssistantState();
  const selection = termSelectionText();
  if (!selection) { toast('Sélectionnez du texte dans le terminal.', 'error'); return; }
  if (assistant.mode === 'explain') assistant.command = selection;
  else assistant.output = selection;
  termRenderAssistant($('#term-dock-body'));
}

function termAssistantFillOutput() {
  const assistant = termAssistantState();
  const output = termRecentOutput(60);
  if (!output) { toast('Aucune sortie dans la session active.', 'error'); return; }
  assistant.output = output.slice(-6000);
  termRenderAssistant($('#term-dock-body'));
}

function termAssistantClearContext() {
  const assistant = termAssistantState();
  assistant.command = '';
  assistant.output = '';
  assistant.risk = null;
  termRenderAssistant($('#term-dock-body'));
}

async function termAssistantAnalyze() {
  const assistant = termAssistantState();
  const command = (assistant.command || assistant.prompt || termSelectionText()).trim();
  if (!command) { toast('Entrez une commande à analyser.', 'error'); return; }
  const session = termActive();
  try {
    const report = await api('/terminal/analyze', { method: 'POST', body: { command, cwd: session?.cwd } });
    assistant.risk = report;
    assistant.command = command;
    termRenderAssistant($('#term-dock-body'));
  } catch (error) {
    assistant.error = error.message;
    termRenderAssistant($('#term-dock-body'));
  }
}

async function termAssistantAsk() {
  const assistant = termAssistantState();
  if (assistant.busy) return;
  if (!assistant.prompt.trim() && !assistant.command.trim()) {
    toast('Décrivez l’objectif ou sélectionnez une commande.', 'error');
    return;
  }
  const session = termActive();
  assistant.busy = true;
  assistant.error = null;
  termRenderAssistant($('#term-dock-body'));
  try {
    const data = await api('/terminal/assistant', { method: 'POST', body: {
      mode: assistant.mode,
      prompt: assistant.prompt,
      command: assistant.command || null,
      output: assistant.output || null,
      cwd: session?.cwd,
      session_id: session?.id,
    } });
    assistant.answer = data.content;
  } catch (error) {
    assistant.error = error.message;
  } finally {
    assistant.busy = false;
    termRenderAssistant($('#term-dock-body'));
  }
}

function termAssistantInsert() {
  const assistant = termAssistantState();
  const command = termAssistantFirstCommand(assistant.answer) || assistant.command;
  if (!command) { toast('Aucune commande à insérer.', 'error'); return; }
  const session = termActive();
  if (!session?.term) { toast('Aucune session active.', 'error'); return; }
  session.term.focus();
  termSendInput(session, command);
  toast('Commande insérée, pas exécutée. Vérifiez puis validez.', 'success');
}


// --------------------------------------------------------------- artifacts dock
async function termRenderArtifacts(body) {
  state.term.artifacts = state.term.artifacts || [];
  state.term.artifact = null;
  body.innerHTML = `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Artefacts produits</h4><span class="small muted">fichiers réellement écrits</span><span class="spacer"></span><button class="btn small ghost" onclick="S.termArtifactsRefresh()">Actualiser</button></div>
      <select class="select small" id="term-artifact-mission" onchange="S.termArtifactsFilter(this.value)"><option value="">— toutes les missions —</option>${(state.missions || []).slice(0, 40).map((mission) => `<option value="${esc(mission.id)}">${esc((mission.title || mission.id).slice(0, 60))}</option>`).join('')}</select>
      <div id="term-artifact-list"><div class="small muted pad">chargement…</div></div>
      <div id="term-artifact-preview"></div></div>`;
  await termArtifactsLoad();
}

async function termArtifactsLoad() {
  const target = $('#term-artifact-list');
  if (!target) return;
  const mission = state.term.artifactMission || '';
  try {
    const data = await api(`/artifacts?limit=120${mission ? `&mission_id=${encodeURIComponent(mission)}` : ''}`);
    state.term.artifacts = data.artifacts || [];
    state.term.artifactsNote = data.note || '';
    target.innerHTML = state.term.artifacts.length
      ? state.term.artifacts.map((artifact) => `<button class="term-artifact-row" onclick="S.termArtifactSelect('${artifact.id}')"><span class="badge ${artifact.status === 'present' ? 'success' : 'warning'}">${esc(artifact.status)}</span><span class="term-artifact-name">${esc(artifact.name)}</span><span class="spacer"></span><span class="small muted">${termBytes(artifact.size_bytes)}</span></button>`).join('')
      : `<div class="muted small pad">Aucun artefact : un artefact n'apparaît qu'après un outil fs.write réussi. ${esc(state.term.artifactsNote || '')}</div>`;
  } catch (error) {
    target.innerHTML = `<div class="term-error">${esc(error.message)}</div>`;
  }
}

function termArtifactsFilter(value) {
  state.term.artifactMission = value || '';
  termArtifactsLoad().catch(() => {});
}

async function termArtifactSelect(id) {
  const target = $('#term-artifact-preview');
  if (!target) return;
  state.term.artifact = id;
  target.innerHTML = '<div class="small muted">chargement…</div>';
  try {
    const data = await api(`/artifacts/${id}`);
    const artifact = data.artifact;
    target.innerHTML = `<div class="term-dock-section"><div class="term-dock-section-head"><h4>${esc(artifact.name)}</h4><span class="spacer"></span><a class="btn small ghost" href="/api/v1/artifacts/${artifact.id}/download">Télécharger</a></div>
      <div class="small muted mono">${esc(artifact.path)}</div>
      <div class="small muted mt">${esc(artifact.media_type)} · ${termBytes(artifact.size_bytes)} · ${esc(artifact.status)}${artifact.sha256 ? ` · sha256 ${esc(artifact.sha256.slice(0, 16))}…` : ''}</div>
      <div class="small muted">agent ${esc(agentLabel(artifact.agent_id) || artifact.agent_id || '—')}${artifact.mission_id ? ` · mission ${esc(missionLabel(artifact.mission_id) || artifact.mission_id.slice(0, 8))}` : ''}</div>
      ${data.preview !== null && data.preview !== undefined ? `<pre class="term-pre term-artifact-preview">${esc(data.preview)}</pre>` : '<div class="muted small pad">Aperçu indisponible pour ce type de fichier.</div>'}</div>`;
  } catch (error) {
    target.innerHTML = `<div class="term-error">${esc(error.message)}</div>`;
  }
}

function termArtifactsRefresh() {
  termArtifactsLoad().catch(() => {});
}

// --------------------------------------------------------------- workflow from shell
async function termCreateWorkflowFromShell() {
  const session = termActive();
  if (!session) { toast('Aucune session active.', 'error'); return; }
  const input = $('#term-workflow-name');
  const name = (input?.value || '').trim() || `Terminal — ${new Date().toLocaleString()}`;
  let commands = [];
  try {
    const data = await api(`/terminal/history/commands?session=${encodeURIComponent(session.id)}&limit=10`);
    commands = (data.commands || []).map((entry) => entry.command).reverse();
  } catch (error) {
    toast(error.message, 'error');
    return;
  }
  if (!commands.length) { toast('Aucune commande enregistrée pour cette session. Tapez des commandes, puis réessayez.', 'error'); return; }
  const steps = commands.map((command) => ({ command }));
  try {
    const created = await api('/terminal/workflows', { method: 'POST', body: { name, steps } });
    const workflow = created.workflow;
    toast(`Workflow brouillon créé (${created.steps} étapes).`, 'success');
    const target = $('#term-workflow-result');
    if (target) {
      target.innerHTML = `<div class="term-workflow-result"><div class="small"><strong>${esc(workflow.name)}</strong> · brouillon · ${created.steps} étape(s)</div><div class="small muted">Chaque étape passe par shell.exec : PolicyEngine et approbations s'appliquent.</div><button class="btn small mt" onclick="S.nav('workflows')">Ouvrir les workflows</button></div>`;
    }
  } catch (error) {
    toast(error.message, 'error');
  }
}

// --------------------------------------------------------------- agent console
function agentLabel(id) {
  const agent = (state.agents || []).find((item) => item.id === id);
  return agent ? agent.name : (id ? shortId(id) : 'agent inconnu');
}
function missionLabel(id) {
  const mission = (state.missions || []).find((item) => item.id === id);
  return mission ? mission.title : (id ? shortId(id) : '');
}
function toolDisplayName(name) {
  return String(name || 'outil').replace(/__/g, '.');
}
function toolCommand(tool, args) {
  const value = args || {};
  if (value.program && Array.isArray(value.args)) return `${value.program} ${value.args.join(' ')}`.trim();
  if (value.command) return String(value.command);
  if (value.query) return String(value.query);
  if (value.url) return String(value.url);
  if (value.path) return String(value.path);
  return '';
}
function executionStatusTone(status) {
  return status === 'completed' ? 'success' : status === 'failed' || status === 'cancelled' ? 'danger' : status === 'waiting_approval' || status === 'pending' ? 'warning' : '';
}

async function loadTerminalExecutions() {
  state.term.loading = true;
  try {
    const data = await api('/executions?limit=50');
    state.term.executions = data.executions || [];
    if (!state.term.selected || !state.term.executions.some((item) => item.id === state.term.selected)) {
      state.term.selected = state.term.executions[0]?.id || null;
    }
  } catch (error) {
    state.term.executions = [];
    state.term.executionsError = error.message;
  } finally {
    state.term.loading = false;
  }
}

function terminalSseEvent(type, payload, data) {
  if (state.route !== 'terminal') return;
  const tool = payload.tool || '';
  const outcome = payload.outcome || {};
  let output = '';
  if (outcome && typeof outcome === 'object') {
    if (outcome.output) {
      const value = outcome.output;
      output = value.stdout || value.stderr || (typeof value === 'string' ? value : JSON.stringify(value));
    } else if (outcome.error) output = String(outcome.error);
  }
  const arguments_ = payload.arguments || {};
  const event = {
    type, tool,
    agent_id: payload.agent_id, mission_id: payload.mission_id, task_id: payload.task_id,
    execution_id: payload.execution_id,
    command: toolCommand(tool, arguments_),
    output: String(output || '').slice(0, 4000),
    error: Boolean(outcome.error || outcome.denied),
    at: new Date().toISOString(),
  };
  state.term.live.unshift(event);
  state.term.live = state.term.live.slice(0, 80);
  if (state.term.dock === 'agents') termRenderDock();
  if (type === 'tool.completed') {
    clearTimeout(state.term.refreshTimer);
    state.term.refreshTimer = setTimeout(async () => {
      await loadTerminalExecutions();
      if (state.term.dock === 'agents') termRenderDock();
    }, 350);
  }
}

// --------------------------------------------------------------- dock
const TERM_DOCKS = {
  assistant: 'Assistant',
  agents: 'Agents',
  system: 'Système',
  dev: 'Git & Cargo',
  history: 'Historique',
  artifacts: 'Artefacts',
};

function termToggleDock() {
  state.term.dockOpen = !state.term.dockOpen;
  $('#term-dock')?.classList.toggle('collapsed', !state.term.dockOpen);
  termLayoutHeight();
  termFitVisible();
}

function termSetDock(name) {
  if (!TERM_DOCKS[name]) return;
  state.term.dock = name;
  if (!state.term.dockOpen) {
    state.term.dockOpen = true;
    $('#term-dock')?.classList.remove('collapsed');
  }
  termRenderDock();
  termLayoutHeight();
  termFitVisible();
}

function termRenderDock() {
  const head = $('#term-dock-head');
  const body = $('#term-dock-body');
  if (!head || !body) return;
  head.innerHTML = Object.entries(TERM_DOCKS).map(([id, label]) => `<button class="term-dock-tab ${state.term.dock === id ? 'active' : ''}" onclick="S.termSetDock('${id}')">${label}${id === 'agents' && state.term.live.length ? ` <span class="badge violet tiny">${state.term.live.length}</span>` : ''}</button>`).join('');
  if (state.term.dock === 'assistant') return termRenderAssistant(body);
  if (state.term.dock === 'agents') return termRenderAgents(body);
  if (state.term.dock === 'system') return termRenderSystem(body);
  if (state.term.dock === 'dev') return termRenderDev(body);
  if (state.term.dock === 'history') return termRenderHistory(body);
  if (state.term.dock === 'artifacts') return termRenderArtifacts(body);
}

function termMissionHtml() {
  const detail = state.term.missionDetail;
  if (!detail) return '<div class="muted small pad">Sélectionnez une mission pour suivre ses tâches, ses agents et ses preuves.</div>';
  const mission = detail.mission || {};
  const tasks = detail.tasks || [];
  const executions = detail.executions || [];
  return `<div class="term-mission-head"><span class="badge ${executionStatusTone(mission.status)}">${esc(mission.status || '?')}</span><span class="small">${esc(mission.title || '')}</span></div>
    <div class="small muted">${esc((mission.objective || '').slice(0, 220))}</div>
    <div class="row wrap mt"><button class="btn small ghost" onclick="S.termMissionExplain()" title="Demander à l’assistant d’expliquer cette activité">Expliquer</button>${mission.status === 'planning' || mission.status === 'created' ? '<button class="btn small" onclick="S.termMissionStart()">Démarrer</button>' : ''}${mission.status === 'running' ? '<button class="btn small danger" onclick="S.termMissionCancel()">Annuler</button>' : ''}${['interrupted', 'paused', 'uncertain'].includes(mission.status) ? '<button class="btn small" onclick="S.termMissionResume()">Reprendre</button>' : ''}</div>
    <div class="term-mission-tasks mt">${tasks.map((task) => `<div class="term-mission-task"><div class="row wrap"><span class="badge ${executionStatusTone(task.status)}">${esc(task.status || '?')}</span><span class="small">${esc((task.title || task.description || '').slice(0, 90))}</span><span class="spacer"></span><span class="small muted">${esc(task.agent_id ? agentLabel(task.agent_id) : '')}</span></div>${task.error ? `<div class="term-error">${esc(task.error)}</div>` : ''}${task.result ? `<pre class="term-pre">${esc(String(task.result).slice(0, 800))}</pre>` : ''}</div>`).join('') || '<div class="muted small">Aucune tâche planifiée.</div>'}</div>
    <div class="small muted mt">${executions.length} exécution(s) liée(s) · <span class="mono">${esc(String(mission.id || '').slice(0, 8))}</span></div>`;
}


async function termMissionLaunch() {
  const objective = ($('#term-mission-objective')?.value || '').trim();
  if (!objective) { toast('Décrivez l’objectif de la mission.', 'error'); return; }
  const agentId = $('#term-mission-agent')?.value || '';
  const mode = $('#term-mission-mode')?.value || 'balanced';
  const budget = Number($('#term-mission-budget')?.value) || 2;
  const result = $('#term-mission-launch-result');
  if (!(state.agents || []).length) {
    const message = 'Aucun agent disponible : le planner a besoin d’au moins un agent. Créez-en un dans Agents, puis relancez.';
    if (result) result.innerHTML = `<div class="term-error mt">${esc(message)} <button class="btn small ghost" onclick="S.nav('agents')">Ouvrir Agents</button></div>`;
    toast(message, 'error');
    return;
  }
  try {
    const created = await api('/missions', { method: 'POST', body: {
      title: objective.slice(0, 80), objective, mode,
      agent_ids: agentId ? [agentId] : [],
      budget_usd: budget, plan: true,
    } });
    state.term.missionId = created.mission.id;
    await loadMissions();
    await termMissionRefresh();
    if (result) result.innerHTML = `<div class="small mt"><span class="badge success">planifiée</span> ${created.tasks?.length || 0} tâche(s) — utilisez « Démarrer » dans le suivi ci-dessous.</div>`;
    termRenderDock();
    if (state.term.dock === 'agents') termMissionRefresh().catch(() => {});
  } catch (error) {
    if (result) result.innerHTML = `<div class="term-error mt">${esc(error.message)}</div>`;
    else toast(error.message, 'error');
  }
}

async function termMissionStart() {
  if (!state.term.missionId) return;
  try {
    const outcome = await api(`/missions/${state.term.missionId}/start`, { method: 'POST', body: {} });
    toast(`Mission : ${outcome.status || 'démarrée'}.`, 'success');
    await termMissionRefresh();
  } catch (error) { toast(error.message, 'error'); }
}

async function termMissionSelect(id) {
  state.term.missionId = id || null;
  if (!id) {
    state.term.missionDetail = null;
    if (state.term.dock === 'agents') termRenderDock();
    return;
  }
  await termMissionRefresh();
}

async function termMissionRefresh() {
  if (!state.term.missionId) { toast('Sélectionnez une mission.', 'error'); return; }
  try {
    state.term.missionDetail = await api(`/missions/${state.term.missionId}`);
  } catch (error) {
    toast(error.message, 'error');
    return;
  }
  if (state.term.dock === 'agents') {
    const target = $('#term-mission');
    if (target) target.innerHTML = termMissionHtml();
  }
}

async function termMissionCancel() {
  if (!state.term.missionId) return;
  if (!window.confirm('Annuler cette mission ? Les tâches en cours s’arrêteront.')) return;
  try {
    await api(`/missions/${state.term.missionId}/cancel`, { method: 'POST', body: {} });
    toast('Mission annulée.', 'success');
    await termMissionRefresh();
  } catch (error) { toast(error.message, 'error'); }
}

async function termMissionResume() {
  if (!state.term.missionId) return;
  try {
    await api(`/missions/${state.term.missionId}/resume`, { method: 'POST', body: {} });
    toast('Mission reprise.', 'success');
    await termMissionRefresh();
  } catch (error) { toast(error.message, 'error'); }
}

function termMissionExplain() {
  const detail = state.term.missionDetail;
  if (!detail) return;
  const assistant = termAssistantState();
  const mission = detail.mission || {};
  const tasks = (detail.tasks || []).map((task) => `- [${task.status}] ${task.title || task.description || task.id}${task.error ? ` (erreur : ${task.error})` : ''}`).join('\n');
  const executions = (detail.executions || []).map((execution) => `- ${execution.status} · ${execution.tool || 'agent'} · ${execution.prompt || ''}`).join('\n');
  assistant.mode = 'diagnose';
  assistant.prompt = `Explique l’état de cette mission, ce qui a réussi, ce qui a échoué, et ce qu’il reste à faire.`;
  assistant.output = `Mission : ${mission.title || ''}\nStatut : ${mission.status || ''}\nObjectif : ${mission.objective || ''}\nTâches :\n${tasks}\nExécutions :\n${executions}`.slice(0, 6000);
  assistant.answer = '';
  assistant.risk = null;
  state.term.dock = 'assistant';
  termRenderDock();
  termLayoutHeight();
}

function termRenderAgents(body) {
  const executions = state.term.executions || [];
  const live = state.term.live || [];
  const launcher = `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Lancer une mission</h4><span class="small muted">planner réel</span></div>
      <textarea class="input small term-assistant-prompt" id="term-mission-objective" rows="2" placeholder="Objectif de la mission…"></textarea>
      <div class="row wrap mt">
        <select class="select small" id="term-mission-agent"><option value="">— orchestrateur automatique —</option>${(state.agents || []).map((agent) => `<option value="${esc(agent.id)}">${esc(agent.name)}</option>`).join('')}</select>
        <select class="select small" id="term-mission-mode">${[['balanced', 'balanced'], ['fast', 'fast'], ['deep', 'deep'], ['research', 'research'], ['precision', 'precision'], ['economical', 'economical']].map(([value, label]) => `<option value="${value}">${label}</option>`).join('')}</select>
        <input class="input small" id="term-mission-budget" type="number" min="0" step="0.5" value="2" title="Budget USD" style="max-width:80px">
        <button class="btn small" onclick="S.termMissionLaunch()">Planifier</button>
      </div>
      <div class="small muted mt">Le planner réel (MissionExecutor) découpe l'objectif ; sans provider configuré, la planification échoue explicitement.</div>
      <div id="term-mission-launch-result"></div></div>`;
  const missionSection = launcher + `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Mission</h4><span class="small muted">suivi réel</span><span class="spacer"></span><button class="btn small ghost" onclick="S.termMissionRefresh()">Rafraîchir</button></div>
      <select class="select small" onchange="S.termMissionSelect(this.value)"><option value="">— sélectionner une mission —</option>${(state.missions || []).slice(0, 40).map((mission) => `<option value="${esc(mission.id)}" ${state.term.missionId === mission.id ? 'selected' : ''}>${esc((mission.title || mission.objective || mission.id).slice(0, 70))}</option>`).join('')}</select>
      <div id="term-mission">${termMissionHtml()}</div></div>`;
  if (!executions.length && !live.length) {
    body.innerHTML = missionSection + `<div class="empty"><h3>Aucun agent en cours d’exécution</h3><p>Les exécutions réelles des agents apparaîtront ici. Elles utilisent AgentRuntime, PolicyEngine et ToolExecutor : rien n’est injecté dans le shell utilisateur.</p></div>`;
    return;
  }
  body.innerHTML = missionSection + `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Flux live</h4><span class="small muted">${live.length} événement(s) SSE</span><span class="spacer"></span><button class="btn small ghost" onclick="S.termRefreshActivity()">Rafraîchir</button></div>
      <div class="term-live-list">${live.slice(0, 20).map((event) => `<div class="term-live-row ${event.error ? 'failed' : ''}"><div class="row"><span class="badge ${event.error ? 'danger' : 'violet'}">${esc(event.type)}</span><span class="mono small">${esc(toolDisplayName(event.tool))}</span></div><div class="small muted">${esc(agentLabel(event.agent_id))}${event.mission_id ? ' · ' + esc(missionLabel(event.mission_id)) : ''}${event.command ? ' · <span class="mono">$ ' + esc(event.command) + '</span>' : ''}</div>${event.output ? `<pre class="term-pre">${esc(event.output)}</pre>` : ''}</div>`).join('') || '<div class="muted small pad">En attente d’événements.</div>'}</div></div>
    <div class="term-dock-section"><div class="term-dock-section-head"><h4>Exécutions persistées</h4><span class="small muted">${executions.length}</span></div>
      <div class="term-exec-list">${executions.map((execution) => `<button class="term-exec-row ${execution.id === state.term.selected ? 'active' : ''}" onclick="S.termSelectExecution('${execution.id}')"><span class="badge ${executionStatusTone(execution.status)}">${esc(execution.status || '?')}</span><span class="term-exec-title">${esc((execution.prompt || 'Sans prompt').slice(0, 80))}</span><span class="small muted">${esc(agentLabel(execution.agent_id))}</span></button>`).join('')}</div>
      <div class="term-exec-detail">${termExecutionDetail()}</div></div>`;
}

function termExecutionDetail() {
  const execution = (state.term.executions || []).find((item) => item.id === state.term.selected);
  if (!execution) return '<div class="muted small pad">Sélectionnez une exécution.</div>';
  const tools = execution.tools || [];
  const model = execution.model && typeof execution.model === 'object' ? (execution.model.model || execution.model.name || '') : execution.model || '';
  return `<div class="term-exec-head"><span class="badge ${executionStatusTone(execution.status)}">${esc(execution.status)}</span>${model ? `<span class="badge">${esc(model)}</span>` : ''}<span class="small muted">${esc(fmtDate(execution.created_at))}</span></div>
    ${execution.mission_id ? `<div class="small muted">Mission : ${esc(missionLabel(execution.mission_id))}</div>` : ''}
    ${execution.error ? `<div class="term-error">${esc(execution.error)}</div>` : ''}
    ${tools.map((tool) => `<div class="term-tool-row"><div class="row wrap"><span class="badge ${tool.status === 'failed' ? 'danger' : tool.status === 'completed' ? 'success' : 'warning'}">${esc(tool.status)}</span><span class="mono small">${esc(toolDisplayName(tool.tool))}</span>${tool.exit_code !== null && tool.exit_code !== undefined ? `<span class="badge">code ${esc(String(tool.exit_code))}</span>` : ''}${tool.duration_ms ? `<span class="small muted">${esc(String(tool.duration_ms))} ms</span>` : ''}</div>${tool.command ? `<div class="mono small term-command">$ ${esc(tool.command)}</div>` : ''}${tool.stdout ? `<pre class="term-pre">${esc(tool.stdout)}</pre>` : ''}${tool.stderr ? `<pre class="term-pre stderr">${esc(tool.stderr)}</pre>` : ''}${!tool.stdout && !tool.stderr && tool.output ? `<pre class="term-pre">${esc(typeof tool.output === 'string' ? tool.output : JSON.stringify(tool.output))}</pre>` : ''}${tool.error ? `<div class="term-error">${esc(typeof tool.error === 'string' ? tool.error : JSON.stringify(tool.error))}</div>` : ''}</div>`).join('') || '<div class="muted small">Aucun outil exécuté.</div>'}
    ${execution.final_content ? `<div class="term-final">${formatMessage(execution.final_content)}</div>` : ''}`;
}

function termSelectExecution(id) {
  state.term.selected = id;
  if (state.term.dock === 'agents') termRenderDock();
}

async function termRefreshActivity() {
  await loadTerminalExecutions();
  if (state.term.dock === 'agents') termRenderDock();
  toast('Activité actualisée.', 'success');
}

// --------------------------------------------------------------- system dock
function termBytes(value) {
  const number = Number(value) || 0;
  const units = ['o', 'Ko', 'Mo', 'Go', 'To'];
  let index = 0;
  let size = Math.abs(number);
  while (size >= 1024 && index < units.length - 1) { size /= 1024; index += 1; }
  return `${size.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}
function termPercent(value) {
  const number = Number(value);
  return Number.isFinite(number) ? `${number.toFixed(1)} %` : '—';
}
function termBar(value, tone = '') {
  const number = Math.min(100, Math.max(0, Number(value) || 0));
  return `<span class="term-bar ${tone}"><span style="width:${number}%"></span></span>`;
}

async function termRenderSystem(body) {
  body.innerHTML = `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Ressources</h4><span class="small muted" id="term-sys-time">lecture…</span><span class="spacer"></span><button class="btn small ghost" onclick="S.termSystemRefresh()">Actualiser</button></div><div id="term-system"></div></div>`;
  await termSystemLoad();
  clearInterval(state.term.systemTimer);
  state.term.systemTimer = setInterval(() => {
    if (state.term.dock === 'system' && document.visibilityState === 'visible') termSystemLoad().catch(() => {});
  }, 2500);
}

async function termSystemLoad() {
  const target = $('#term-system');
  if (!target) return;
  try {
    const data = await api('/system/overview');
    if (state.term.dock !== 'system' || !$('#term-system')) return;
    const cpu = data.cpu || {};
    const memory = data.memory || {};
    const gpu = data.gpu || {};
    const load = cpu.load || {};
    const sensors = data.temperatures?.sensors || [];
    const interfaces = data.network?.interfaces || [];
    const gpuDevices = gpu.devices || [];
    target.innerHTML = `
      <div class="term-sys-block"><div class="term-sys-row"><strong>CPU</strong><span>${termPercent(cpu.overall_percent)}</span><span class="spacer"></span><span class="small muted">${esc(cpu.model || '')}</span></div>
        ${termBar(cpu.overall_percent, 'accent')}
        <div class="term-cores">${(cpu.per_core || []).map((core) => `<span class="term-core" title="cœur ${core.core} : ${termPercent(core.usage_percent)}">${termBar(core.usage_percent)}</span>`).join('')}</div>
        <div class="small muted">charge ${Number(load.load1 || 0).toFixed(2)} · ${Number(load.load5 || 0).toFixed(2)} · ${Number(load.load15 || 0).toFixed(2)}${cpu.frequency_mhz ? ` · ${Math.round(cpu.frequency_mhz)} MHz` : ''}${load.runnable ? ` · ${load.runnable} exécutables / ${load.total_threads} threads` : ''}</div></div>
      <div class="term-sys-block"><div class="term-sys-row"><strong>Mémoire</strong><span>${termPercent(memory.used_percent)}</span><span class="spacer"></span><span class="small muted">${termBytes(memory.used_bytes)} / ${termBytes(memory.total_bytes)}</span></div>
        ${termBar(memory.used_percent)}
        <div class="small muted">disponible ${termBytes(memory.available_bytes)} · cache ${termBytes(memory.cached_bytes)} · tampons ${termBytes(memory.buffers_bytes)} · swap ${termBytes(memory.swap_used_bytes)} / ${termBytes(memory.swap_total_bytes)}</div></div>
      <div class="term-sys-block"><div class="term-sys-row"><strong>GPU</strong>${gpu.available ? '' : '<span class="small muted">indisponible</span>'}</div>
        ${gpu.available ? gpuDevices.map((device) => `<div class="term-gpu"><div class="row"><span>${esc(device.name)}</span><span class="spacer"></span><span>${device.utilization_percent ?? '—'} %</span></div>${termBar(device.utilization_percent || 0, 'violet')}<div class="small muted">VRAM ${termBytes(device.memory_used_bytes)} / ${termBytes(device.memory_total_bytes)}${device.temperature_celsius !== undefined ? ` · ${device.temperature_celsius} °C` : ''}</div></div>`).join('') : `<div class="small muted">${esc(gpu.reason || 'aucun GPU NVIDIA compatible avec nvidia-smi')}</div>`}</div>
      <div class="term-sys-block"><div class="term-sys-row"><strong>Disques</strong></div>${(data.disks || []).map((disk) => `<div class="term-disk"><div class="row"><span class="mono small">${esc(disk.mount)}</span><span class="small muted">${esc(disk.filesystem || '')}</span><span class="spacer"></span><span class="small muted">${termBytes(disk.available_bytes)} libres / ${termBytes(disk.total_bytes)}</span></div>${termBar(disk.used_percent)}</div>`).join('') || '<div class="small muted">aucun système de fichiers compatible monté</div>'}</div>
      <div class="term-sys-block"><div class="term-sys-row"><strong>Réseau</strong></div>${interfaces.map((net) => `<div class="row small"><span class="mono">${esc(net.name)}</span><span class="spacer"></span><span>↓ ${termBytes(net.rx_bytes_per_sec)}/s · ↑ ${termBytes(net.tx_bytes_per_sec)}/s</span></div>`).join('') || '<div class="small muted">aucune interface</div>'}</div>
      <div class="term-sys-block"><div class="term-sys-row"><strong>Températures</strong></div>${sensors.length ? sensors.map((probe) => `<div class="row small"><span>${esc(probe.label || probe.source)}</span><span class="spacer"></span><span>${Number(probe.celsius).toFixed(1)} °C</span></div>`).join('') : '<div class="small muted">aucun capteur accessible</div>'}</div>
      <div class="term-sys-block"><div class="term-sys-row"><strong>Processus</strong><span class="spacer"></span><button class="btn small ghost" onclick="S.termSystemProcesses()">Charger</button></div><div id="term-processes"></div></div>`;
    const time = $('#term-sys-time');
    if (time) time.textContent = data.sampled_at ? relTime(data.sampled_at) : 'à l’instant';
  } catch (error) {
    target.innerHTML = `<div class="term-error">Supervision indisponible : ${esc(error.message)}</div>`;
    clearInterval(state.term.systemTimer);
    state.term.systemTimer = null;
  }
}

async function termSystemProcesses() {
  const target = $('#term-processes');
  if (!target) return;
  const query = state.term.processQuery || '';
  try {
    const data = await api(`/system/processes?sort=cpu&limit=25&q=${encodeURIComponent(query)}`);
    target.innerHTML = `<div class="term-proc-search"><input class="input small" placeholder="filtrer…" value="${esc(query)}" oninput="S.termSystemFilter(this.value)"></div>
      <div class="term-proc-list">${(data.processes || []).map((proc) => `<div class="term-proc-row"><span class="mono small">${proc.pid}</span><span class="term-proc-name">${esc(proc.name)}</span><span class="small muted">${esc(proc.user || '')}</span><span class="spacer"></span><span class="small">${termPercent(proc.cpu_percent)}</span><span class="small muted">${termBytes(proc.rss_bytes)}</span><button class="btn small ghost" title="Envoyer SIGTERM" onclick="S.termKill(${proc.pid})">◼</button></div>`).join('') || '<div class="muted small pad">Aucun processus.</div>'}</div>`;
  } catch (error) {
    target.innerHTML = `<div class="term-error">${esc(error.message)}</div>`;
  }
}

function termSystemFilter(value) {
  state.term.processQuery = value;
  clearTimeout(state.term.processTimer);
  state.term.processTimer = setTimeout(() => S.termSystemProcesses(), 250);
}

async function termKill(pid) {
  if (!window.confirm(`Envoyer SIGTERM au processus ${pid} ?`)) return;
  try {
    await api(`/system/processes/${pid}/signal`, { method: 'POST', body: { signal: 'term', confirm: true } });
    toast(`SIGTERM envoyé à ${pid}.`, 'success');
    await S.termSystemProcesses();
  } catch (error) {
    toast(error.message, 'error');
  }
}

function termSystemRefresh() {
  termSystemLoad().catch(() => {});
  if ($('#term-processes')) S.termSystemProcesses();
}

// --------------------------------------------------------------- dev dock
async function termRenderDev(body) {
  const session = termActive();
  const workspace = state.term.devPath || session?.cwd || '';
  body.innerHTML = `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Workspace</h4><span class="spacer"></span><button class="btn small ghost" onclick="S.termDevRefresh()">Actualiser</button></div>
      <div class="term-dev-path"><input class="input small mono" id="term-dev-path" value="${esc(workspace)}" placeholder="chemin du dépôt"><button class="btn small" onclick="S.termDevSetPath()">Ouvrir</button></div>
      <div id="term-dev-git"></div></div>
    <div class="term-dock-section"><div class="term-dock-section-head"><h4>Cargo</h4><span class="small muted" id="term-cargo-state">prêt</span></div>
      <div class="term-cargo-actions">${[['check', 'check'], ['build', 'build'], ['build-release', 'build --release'], ['test', 'test'], ['fmt-check', 'fmt --check'], ['clippy', 'clippy'], ['doc', 'doc']].map(([task, label]) => `<button class="btn small" onclick="S.termCargoRun('${task}')">${label}</button>`).join('')}</div>
      <pre class="term-pre term-cargo-output" id="term-cargo-output">Aucune exécution.</pre></div>
    <div class="term-dock-section"><div class="term-dock-section-head"><h4>Workflow depuis le shell</h4></div>
      <div class="small muted">Transforme les 10 dernières commandes de la session active en brouillon de workflow.</div>
      <div class="term-dev-path mt"><input class="input small" id="term-workflow-name" placeholder="nom du workflow"><button class="btn small" onclick="S.termCreateWorkflowFromShell()">Créer</button></div>
      <div id="term-workflow-result"></div></div>`;
  if (!workspace) {
    body.querySelector('#term-dev-git').innerHTML = '<div class="muted small pad">Ouvrez une session avec un répertoire de travail.</div>';
    return;
  }
  state.term.devPath = workspace;
  await termDevLoadGit();
}

function termDevSetPath() {
  const input = $('#term-dev-path');
  const value = input?.value?.trim();
  if (!value) return;
  state.term.devPath = value;
  termDevLoadGit().catch(() => {});
}
function termDevRefresh() {
  termRenderDev($('#term-dock-body')).catch(() => {});
}

async function termDevLoadGit() {
  const target = $('#term-dev-git');
  if (!target) return;
  const path = state.term.devPath;
  try {
    const data = await api(`/dev/git?path=${encodeURIComponent(path)}`);
    state.term.gitStatus = data;
    if (!data.is_repo) {
      target.innerHTML = '<div class="muted small pad">Ce répertoire n’est pas un dépôt Git.</div>';
      return;
    }
    let commits = [];
    try {
      const log = await api(`/dev/git/log?path=${encodeURIComponent(path)}&limit=12`);
      commits = log.commits || [];
    } catch {}
    const files = [
      ...(data.staged || []).map((file) => ({ ...file, staged: true })),
      ...(data.unstaged || []).map((file) => ({ ...file, staged: false })),
      ...(data.untracked || []).map((file) => ({ path: file, status: '?', staged: false })),
      ...(data.conflicted || []).map((file) => ({ ...file, staged: false, conflicted: true })),
    ];
    target.innerHTML = `<div class="term-git-head"><span class="badge ${data.clean ? 'success' : 'warning'}">${data.clean ? 'arbre propre' : `${files.length} changement(s)`}</span><span class="mono small">${esc(data.branch || 'HEAD')}</span><span class="spacer"></span><span class="small muted">${esc(data.head_short || '')}</span></div>
      <div class="small muted">${esc(data.head_subject || '')}</div>
      <div class="small muted">${data.ahead ? `↑${data.ahead} ` : ''}${data.behind ? `↓${data.behind} ` : ''}${data.stash_count ? `· ${data.stash_count} stash` : ''}${data.remotes?.[0] ? ` · ${esc(data.remotes[0].url)}` : ''}</div>
      <div class="term-git-files">${files.slice(0, 50).map((file) => `<button class="term-git-file" onclick="S.termGitDiff('${encodeURIComponent(file.path)}')" title="Voir le diff"><span class="badge ${file.conflicted ? 'danger' : file.staged ? 'success' : 'warning'}">${esc(file.status)}</span><span class="mono small">${esc(file.path)}</span></button>`).join('') || '<div class="muted small">Aucun fichier modifié.</div>'}</div>
      <details class="mt"><summary class="small muted pointer">Branches</summary>${(data.branches || []).map((branch) => `<div class="row small"><span class="mono">${esc(branch.name)}</span>${branch.current ? ' <span class="badge violet tiny">actuelle</span>' : ''}<span class="spacer"></span><span class="muted">${branch.ahead ? `↑${branch.ahead}` : ''}${branch.behind ? `↓${branch.behind}` : ''}</span></div>`).join('')}</details>
      <details class="mt"><summary class="small muted pointer">Commits</summary>${commits.map((commit) => `<div class="term-commit"><span class="mono small">${esc(commit.short || commit.hash?.slice(0, 7) || '')}</span><span class="small">${esc(commit.subject)}</span><span class="spacer"></span><span class="small muted">${esc(commit.author)}</span></div>`).join('') || '<div class="muted small">Aucun commit.</div>'}</details>
      <div id="term-git-diff"></div>`;
  } catch (error) {
    target.innerHTML = `<div class="term-error">Git indisponible : ${esc(error.message)}</div>`;
  }
}

async function termGitDiff(encodedPath) {
  const target = $('#term-git-diff');
  if (!target) return;
  const file = decodeURIComponent(encodedPath);
  target.innerHTML = '<div class="small muted">chargement…</div>';
  try {
    const response = await fetch(`/api/v1/dev/git/diff?path=${encodeURIComponent(state.term.devPath)}&file=${encodeURIComponent(file)}`, { credentials: 'same-origin' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    target.innerHTML = `<pre class="term-pre">${esc(await response.text())}</pre>`;
  } catch (error) {
    target.innerHTML = `<div class="term-error">${esc(error.message)}</div>`;
  }
}

async function termCargoRun(task) {
  const output = $('#term-cargo-output');
  const stateEl = $('#term-cargo-state');
  if (!state.term.devPath) { toast('Sélectionnez d’abord un workspace.', 'error'); return; }
  if (state.term.cargoTimer) { clearInterval(state.term.cargoTimer); state.term.cargoTimer = null; }
  output.textContent = `$ cargo ${task}\n`;
  stateEl.textContent = 'lancement…';
  let job;
  try {
    const data = await api('/dev/cargo', { method: 'POST', body: { path: state.term.devPath, task } });
    job = data.job;
  } catch (error) {
    output.textContent += `\n${error.message}`;
    stateEl.textContent = 'échec';
    return;
  }
  let offset = 0;
  const poll = async () => {
    try {
      const data = await api(`/dev/cargo/jobs/${job.id}?offset=${offset}`);
      if (data.output) {
        output.textContent += data.output;
        output.scrollTop = output.scrollHeight;
      }
      offset = data.next_offset ?? offset;
      stateEl.textContent = `${data.job.status}${data.job.exit_code !== null && data.job.exit_code !== undefined ? ` · code ${data.job.exit_code}` : ''}`;
      if (data.job.status !== 'running') {
        clearInterval(state.term.cargoTimer);
        state.term.cargoTimer = null;
      }
    } catch (error) {
      clearInterval(state.term.cargoTimer);
      state.term.cargoTimer = null;
      stateEl.textContent = 'erreur';
      output.textContent += `\n${error.message}`;
    }
  };
  await poll();
  state.term.cargoTimer = setInterval(poll, 700);
}

// --------------------------------------------------------------- history dock
async function termRenderHistory(body) {
  body.innerHTML = `<div class="term-dock-section"><div class="term-dock-section-head"><h4>Sessions</h4><span class="spacer"></span><button class="btn small ghost" onclick="S.termHistoryRefresh()">Actualiser</button></div><div id="term-history-list"><div class="small muted pad">chargement…</div></div></div>
    <div class="term-dock-section"><div class="term-dock-section-head"><h4>Commandes</h4></div><input class="input small" id="term-history-search" placeholder="rechercher une commande…" oninput="S.termHistorySearch(this.value)"><div id="term-history-commands"></div></div>
    <div class="term-dock-section" id="term-history-replay-section" hidden><div class="term-dock-section-head"><h4>Replay</h4><span class="small muted" id="term-replay-state"></span></div><pre class="term-pre term-replay" id="term-history-replay"></pre></div>`;
  await termHistoryLoad();
}

async function termHistoryLoad() {
  const target = $('#term-history-list');
  if (!target) return;
  try {
    const data = await api('/terminal/history?limit=40');
    state.term.history = data.sessions || [];
    target.innerHTML = state.term.history.length ? state.term.history.map((session) => `<button class="term-history-row" onclick="S.termHistoryReplay('${session.id}')"><span class="badge ${session.live ? 'success' : 'muted'}">${session.live ? 'live' : 'fermée'}</span><span class="term-history-title">${esc(session.title)}</span><span class="spacer"></span><span class="small muted">${termBytes(session.recording_bytes || 0)}</span></button>`).join('') : '<div class="muted small pad">Aucune session enregistrée.</div>';
  } catch (error) {
    target.innerHTML = `<div class="term-error">${esc(error.message)}</div>`;
  }
}

async function termHistorySearch(value) {
  clearTimeout(state.term.historyTimer);
  state.term.historyTimer = setTimeout(async () => {
    const target = $('#term-history-commands');
    if (!target) return;
    try {
      const data = await api(`/terminal/history/commands?q=${encodeURIComponent(value || '')}&limit=40`);
      target.innerHTML = (data.commands || []).length ? data.commands.map((command) => `<div class="term-command-row"><span class="mono small">${esc(command.command)}</span><span class="spacer"></span><span class="small muted">${relTime(command.created_at)}</span><button class="btn small ghost" onclick="S.termInsertCommand('${encodeURIComponent(command.command)}')" title="Insérer dans le shell actif">↧</button></div>`).join('') : '<div class="muted small pad">Aucune commande.</div>';
    } catch (error) {
      target.innerHTML = `<div class="term-error">${esc(error.message)}</div>`;
    }
  }, 220);
}

async function termHistoryReplay(id) {
  const section = $('#term-history-replay-section');
  const output = $('#term-history-replay');
  const stateEl = $('#term-replay-state');
  if (!section || !output) return;
  section.hidden = false;
  output.textContent = 'chargement…';
  try {
    const response = await fetch(`/api/v1/terminal/sessions/${id}/replay`, { credentials: 'same-origin' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const text = await response.text();
    const live = response.headers.get('x-vexelyn-session-live') === 'true';
    if (stateEl) stateEl.textContent = live ? 'session live · buffer en mémoire' : 'session terminée · buffer persisté';
    output.textContent = text.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, '') || '(buffer vide)';
  } catch (error) {
    output.textContent = error.message;
  }
}

function termInsertCommand(encoded) {
  const command = decodeURIComponent(encoded);
  const session = termActive();
  if (!session?.term) { toast('Aucune session active.', 'error'); return; }
  session.term.focus();
  termSendInput(session, command);
}
function termHistoryRefresh() { termHistoryLoad().catch(() => {}); }

// --------------------------------------------------------------- command palette
const TERM_PALETTE = () => [
  { id: 'new-session', label: 'Nouvelle session PTY', hint: 'crée un shell indépendant', run: () => S.termNew() },
  { id: 'reconnect', label: 'Réattacher la session active', hint: 'rejoue le buffer serveur', run: () => S.termReconnect() },
  { id: 'split-h', label: 'Diviser horizontalement', hint: 'deux shells côte à côte', run: () => S.termToggleSplit('row') },
  { id: 'split-v', label: 'Diviser verticalement', hint: 'deux shells empilés', run: () => S.termToggleSplit('column') },
  { id: 'clear', label: 'Effacer l’écran', run: () => S.termClear() },
  { id: 'clean', label: 'Fermer les sessions inactives', hint: 'libère les PTY non attachés', run: () => S.termClean() },
  { id: 'copy', label: 'Copier la sélection', run: () => S.termCopy() },
  { id: 'paste', label: 'Coller dans le shell', run: () => S.termPaste() },
  { id: 'dock-agents', label: 'Panneau Agents', hint: 'exécutions réelles + SSE', run: () => S.termSetDock('agents') },
  { id: 'dock-system', label: 'Panneau Système', hint: 'CPU, RAM, GPU, disques, réseau', run: () => S.termSetDock('system') },
  { id: 'dock-dev', label: 'Panneau Git & Cargo', run: () => S.termSetDock('dev') },
  { id: 'dock-history', label: 'Panneau Historique', hint: 'sessions et commandes', run: () => S.termSetDock('history') },
  { id: 'dock-artifacts', label: 'Panneau Artefacts', hint: 'fichiers produits par les agents', run: () => S.termSetDock('artifacts') },
  { id: 'mission-launch', label: 'Lancer une mission', hint: 'planner réel, budget et mode', run: () => { S.termSetDock('agents'); setTimeout(() => document.querySelector('#term-mission-objective')?.focus(), 100); } },
  { id: 'workflow-from-shell', label: 'Workflow depuis les commandes du shell', run: () => { S.termSetDock('dev'); S.termCreateWorkflowFromShell(); } },
  { id: 'cargo-check', label: 'Cargo check', hint: 'workspace du panneau Dev', run: () => S.termCargoRun('check') },
  { id: 'cargo-test', label: 'Cargo test', run: () => S.termCargoRun('test') },
  { id: 'git-refresh', label: 'Rafraîchir Git', run: () => termDevLoadGit() },
  { id: 'font-up', label: 'Agrandir la police', run: () => S.termFont(state.term.fontSize + 1) },
  { id: 'font-down', label: 'Réduire la police', run: () => S.termFont(state.term.fontSize - 1) },
];

function termPalette() {
  if ($('#term-palette')) { termPaletteClose(); return; }
  const commands = TERM_PALETTE();
  const overlay = document.createElement('div');
  overlay.id = 'term-palette';
  overlay.className = 'term-palette';
  overlay.innerHTML = `<div class="term-palette-box" role="dialog" aria-label="Palette de commandes">
      <input class="term-palette-input" id="term-palette-input" placeholder="Tapez une commande… (Échap pour fermer)" autocomplete="off">
      <div class="term-palette-list" id="term-palette-list"></div></div>`;
  document.body.appendChild(overlay);
  const input = $('#term-palette-input');
  let selected = 0;
  let filtered = commands;
  const draw = () => {
    filtered = commands.filter((command) => `${command.label} ${command.hint || ''}`.toLowerCase().includes(input.value.trim().toLowerCase()));
    selected = Math.min(selected, Math.max(0, filtered.length - 1));
    $('#term-palette-list').innerHTML = filtered.length ? filtered.map((command, index) => `<button class="term-palette-row ${index === selected ? 'active' : ''}" data-index="${index}"><span>${esc(command.label)}</span><span class="small muted">${esc(command.hint || '')}</span></button>`).join('') : '<div class="muted small pad">Aucune commande.</div>';
  };
  const execute = (index) => {
    const command = filtered[index];
    if (!command) return;
    termPaletteClose();
    try { command.run(); } catch (error) { toast(error.message, 'error'); }
  };
  input.addEventListener('input', draw);
  input.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown') { event.preventDefault(); selected = Math.min(filtered.length - 1, selected + 1); draw(); }
    if (event.key === 'ArrowUp') { event.preventDefault(); selected = Math.max(0, selected - 1); draw(); }
    if (event.key === 'Enter') { event.preventDefault(); execute(selected); }
    if (event.key === 'Escape') { event.preventDefault(); termPaletteClose(); }
  });
  overlay.addEventListener('mousedown', (event) => { if (event.target === overlay) termPaletteClose(); });
  $('#term-palette-list').addEventListener('click', (event) => {
    const row = event.target.closest('.term-palette-row');
    if (row) execute(Number(row.dataset.index));
  });
  draw();
  input.focus();
}

function termPaletteClose() {
  document.getElementById('term-palette')?.remove();
}

document.addEventListener('keydown', (event) => {
  if (state.route !== 'terminal') return;
  const key = String(event.key || '').toLowerCase();
  const insideTerminal = Boolean(event.target?.closest?.('.xterm'));
  const withCtrl = event.ctrlKey || event.metaKey;
  // xterm consumes Ctrl+K as a control byte, so the palette is bound to
  // Ctrl/Cmd+Shift+K there, and to Ctrl/Cmd+K elsewhere on the page.
  const palette = withCtrl && (event.shiftKey ? key === 'k' : (key === 'k' && !insideTerminal));
  if (palette) {
    event.preventDefault();
    event.stopPropagation();
    termPalette();
    return;
  }
  if (event.key === 'Escape' && document.getElementById('term-palette')) {
    event.preventDefault();
    termPaletteClose();
    return;
  }
  if (withCtrl && event.shiftKey && key === 't') {
    event.preventDefault();
    event.stopPropagation();
    S.termNew();
  }
}, true);

window.addEventListener('resize', () => {
  if (state.route === 'terminal') {
    termLayoutHeight();
    termFitVisible();
  }
});

Object.assign(S, {
  termActivate, termToggleSplit, termNew, termClose, termRename, termFont, termClean,
  termAssistantMode, termAssistantField, termAssistantFillSelection, termAssistantFillOutput,
  termAssistantClearContext, termAssistantAnalyze, termAssistantAsk, termAssistantInsert,
  termReconnect, termClear, termCopy, termPaste, termPalette, termPaletteClose,
  termSetDock, termToggleDock, termRefreshActivity, termSelectExecution,
  termSystemRefresh, termSystemProcesses, termSystemFilter, termKill,
  termDevRefresh, termDevSetPath, termGitDiff, termCargoRun,
  termHistoryRefresh, termHistorySearch, termHistoryReplay, termInsertCommand,
  termArtifactsRefresh, termArtifactsFilter, termArtifactSelect, termCreateWorkflowFromShell,
  termMissionSelect, termMissionRefresh, termMissionCancel, termMissionResume, termMissionExplain,
  termMissionLaunch, termMissionStart,
  termDispose: termNavAway, termNavAway,
});
