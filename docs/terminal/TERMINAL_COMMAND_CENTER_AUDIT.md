# TERMINAL COMMAND CENTER — AUDIT

**Date:** 2026-11-29
**Branch:** `feat/terminal-command-center` (from `main` @ `3e1bbab`, v0.41.2)
**Scope:** the Studio Terminal surface, its PTY backend, and its integration
points with the VEXELYN engines.

> The mission brief referenced an older checkout (`014c727`, v0.39.10,
> `feat/v0.40-autonomous-orchestration`). The real repository state was
> inspected first: `main` is at `3e1bbab`, version `0.41.2`, working tree clean,
> and the PTY work described as "previous chantier" is already merged. This
> audit describes the code that actually runs.

---

## 1. What exists today

| Layer | Implementation | File |
|---|---|---|
| PTY backend | `portable_pty`, one PTY per WebSocket connection, real shell, `TERM=xterm-256color`, binary output frames, JSON control messages (`resize`, `input`), process-tree SIGKILL on close | `crates/vexelyn-api/src/routes/terminal.rs` |
| Transport | `GET /api/v1/terminal/ws?cols&rows`, `GET /api/v1/terminal/info` | same |
| Frontend | xterm.js 5.5.0 + fit addon (vendored), one terminal instance, toolbar (reconnect, new, clear, copy, paste, close, font size) | `web/assets/pages4.js` |
| Agent console | Executions list + live SSE tool events + detail with stdout/stderr/exit code | `web/assets/pages4.js`, `web/assets/pages3.js` |
| CSS | `.terminal-shell`, `.terminal-toolbar`, `#terminal-host`, `.terminal-output` | `web/assets/app.css` |
| Tests | Chromium CDP E2E for prompt, exact output, multiline, ANSI, Unicode, Ctrl+C, resize, reconnect, close/new and orphan cleanup | `crates/vexelyn-api/tests/api.rs` |

Verified working end to end on an isolated instance (port 8799, temp data dir):

```
arbigenix@arbigenix:~$ echo hello-audit && printf "utf8:éàü\n"
hello-audit
utf8:éàü
arbigenix@arbigenix:~$
```

The PTY is real. The keyboard path works (CDP `Input.insertText` → `onData` →
WebSocket `input` → PTY → binary frames back). UTF-8 and ANSI survive the
transport.

---

## 2. Verified defects

Measurements below come from a headless Chromium session against the real
server (`window-size=1500x950`, font size 13 px).

### D1 — The fit addon over-counts rows and columns (padding is ignored)

`FitAddon.proposeDimensions()` measures the **parent** element
(`#terminal-host`) with `getComputedStyle().height/width`, i.e. the
**border-box** size, and then subtracts only the *terminal element's* padding.

```css
#terminal-host { flex: 1; min-height: 0; padding: 10px 12px; }
* { box-sizing: border-box; }
```

`#terminal-host` is 1184 × 658 with 20 px vertical and 24 px horizontal
padding; the usable area is 1160 × 638. The addon computes from 1184 × 658, so
the terminal is resized to **146 × 36** while only ~145 × 37 fit.

Measured: `.xterm-screen` rendered at **1168 × 648** inside a 1160 × 638 box.
The last column and the last row are therefore clipped by
`.terminal-shell { overflow: hidden }`. This is the "content looks incomplete /
black area with the prompt floating" symptom.

### D2 — `.xterm-screen { height: 100% }` distorts the screen layer

xterm.js owns the geometry of `.xterm-screen` (it is `cols × cellWidth` by
`rows × cellHeight`). Forcing `height: 100%` stretches that element past the
last row, producing a black band under the grid and making the viewport
scroll height inconsistent with the buffer.

### D3 — Vertical layout is a magic number, so the shell overflows the page

```css
.terminal-shell { height: calc(100vh - 245px); min-height: 460px; }
```

The real chrome above the shell (topbar 56 px + page padding 52 px + page head
~88 px + tabbar 41 px + margins) exceeds 245 px, so the shell extends below the
fold: the page scrolls, the bottom of the terminal — the line the user is
typing on — is off-screen, and the helper text under the terminal is
unreachable. Measured on a 950 px viewport: shell starts at y=248 and is 705 px
tall, i.e. 3 px below the viewport bottom plus the page chrome.

### D4 — Initial dimensions are never reported, and the first resize is dropped

`terminalSetup()` does:

```js
term.open(host);
fit.fit();                 // resizes 80x24 -> 146x36, no handler yet
...
term.onResize(...)         // registered after
```

Consequences:

- `#term-dims` stays `—` forever until a later resize happens (measured: `—`
  while the terminal was really 146 × 31).
- The first `resize` control frame is never sent; the PTY only gets the right
  size because `connectTerminal()` happens to read `term.cols/rows` into the
  WebSocket query.

### D5 — Detach destroys the session; reconnect loses the screen

`termDispose()` (called on every route change) closes the socket; the server
must close the PTY (one PTY per connection), so the shell process and its
scrollback are gone. Reconnecting or navigating back gives a brand-new shell
with an empty screen. There is no server-side ring buffer and no replay.

### D6 — One session only

There is no session identity: tabs, panes and renaming do not exist, "Nouvelle
session" resets the same emulator (`term.reset()`) and closes/reopens the
socket. Two terminals cannot run side by side, and a second browser tab
creates an unrelated shell with no way to find it.

### D7 — Nothing about the terminal is persisted

No session row, no command history, no replay, no per-session workspace or
shell profile. `state.term` is memory-only.

### D8 — The agent console is present but not attached to a terminal session

The activity tab renders the real execution ledger and real SSE tool events
(no simulation), but the shell tab and the agent tab are unrelated panels; there
is no way to select a mission and follow it from the terminal surface, and no
system resource awareness.

---

## 3. Root causes

| Symptom | Root cause |
|---|---|
| Prompt visible, black area below/around, last line clipped | D1 + D2 (fit over-counts, screen layer stretched) |
| Terminal bottom below the fold, page scrollbar | D3 (fixed `calc()` height instead of flex fill) |
| "contenu insuffisant" | D5 (no replay buffer; PTY killed on detach) |
| Dimensions label `—` / stale PTY size | D4 (handler registered after first fit) |
| No multi-tab/panes | D6 (no session model) |
| No history/replay | D7 (nothing persisted) |

---

## 4. Target architecture

### 4.1 Terminal sessions become first class

`TerminalManager` (new, `crates/vexelyn-api/src/terminal.rs`) owns:

- `sessions: Mutex<HashMap<SessionId, Arc<TerminalSession>>>`
- each session: shell, cwd, title, cols/rows, created/updated timestamps,
  `PtyHandle` (master + writer + child pid), a bounded **replay ring**
  (256 KiB), a `broadcast::Sender<Vec<u8>>` for attached viewers, an
  `AtomicUsize` attachment count, and an alive flag.
- A dedicated reader thread per session appends to the ring and broadcasts;
  the PTY keeps running when nobody is attached (detach ≠ kill).
- Hard limit (`terminal.max_sessions`, default 8) to bound resources.
- `close()` kills the process tree (existing logic reused).

Routes:

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/terminal/sessions` | metadata list (no secrets) |
| `POST` | `/terminal/sessions` | create a detached session |
| `PATCH` | `/terminal/sessions/{id}` | rename |
| `DELETE` | `/terminal/sessions/{id}` | close + kill tree |
| `GET` | `/terminal/sessions/{id}/replay` | ring buffer snapshot (text) |
| `WS` | `/terminal/ws?session={id}&cols&rows` | attach, replay, stream, input, resize |
| `GET` | `/terminal/info` | capabilities + limits |

Compatibility: `WS /terminal/ws` without `session` keeps working (creates a
fresh session), so existing tests and clients do not break.

### 4.2 Display contract

- `#terminal-host` loses its padding; a wrapper owns the padding, so the fit
  addon measures exactly the area the canvas may use.
- Remove `.xterm-screen { height: 100% }`.
- The shell fills the flex column (`flex: 1; min-height: 0`), no `100vh`
  arithmetic.
- Handlers are registered **before** `open()`/`fit()`; dimensions are pushed
  to the PTY immediately after attach (`resize` of the real fitted size).
- The terminal re-fits on route, tab, pane, font, zoom and window changes.

### 4.3 Surfaces (one page, docked panels — not a dashboard)

- **Shell**: tabs (multiple sessions), vertical/horizontal splits (max 4
  panes), per-pane status, rename, close, reconnect, font size, profile.
- **Agents**: same executions/SSE console, attachable to a mission.
- **Système**: real `/proc` + `statvfs` + `/sys/class/thermal` + optional
  `nvidia-smi`, explicit "unavailable" states.
- **Dev**: Git status/log/diff/branches/stash (read + guarded mutations) and
  Cargo check/build/test/fmt/clippy/doc with real streamed output; clicking a
  `file:line` opens the editor at that line.
- **Historique**: sessions, commands, agent executions, replay, search,
  secret masking.
- **Artefacts / Workflows**: existing stores surfaced, not duplicated.
- **Palette** (`Ctrl/Cmd+K`): only actions that are implemented.

### 4.4 Security invariants

- The user shell is **not** filtered by the PolicyEngine and the UI says so.
- AI-proposed commands are analysed by a real risk analyser (program, args,
  paths, flags, composition, privileges) and never executed automatically;
  the user confirms in the shell.
- Agent executions never enter the user PTY; they stay on
  `AgentRuntime → PolicyEngine → ToolExecutor`.
- Path-confined endpoints refuse anything outside `allowed_file_roots`.
- Session ids are unguessable; every route is behind the existing auth layer;
  a session is bound to the authenticated server instance (single-user model)
  and never exposes argv/env/secrets.

---

## 5. Delivery plan

| Priority | Work |
|---|---|
| **P0** | Session manager + replay ring + detach/attach; display contract (D1–D4); multi-tab shell; agent console attached |
| **P1** | Splits; system monitor; Git/Cargo; command palette |
| **P2** | Terminal AI assistant (NL→shell, explain, diagnose, risk analysis); history search/replay; artifacts; workflow generation |

The audit is the starting point, not the deliverable: implementation proceeds
immediately in this branch.

---

## 6. Delivered (branch `feat/terminal-command-center`)

### 6.1 Session model

`crates/vexelyn-api/src/terminal.rs` now owns `TerminalManager` and
`TerminalSession`:

- one PTY per session, kept alive when every viewer detaches;
- bounded replay ring (256 KiB default, `terminal.replay_kib`), sequence-numbered
  broadcast so a reconnecting viewer receives the ring and then exactly the
  frames it has not seen (no gaps, no duplicates);
- persisted metadata (`terminal_sessions`), typed commands
  (`terminal_commands`, secrets masked) and the final buffer
  (`terminal_recordings`) in additive migration
  `0014_terminal_command_center.sql`;
- hard session limit, shell allowlist (known shells, or exactly the configured
  `terminal.shell`), canonicalized cwd confined to `allowed_file_roots`;
- process-tree kill on close (existing traversal reused), `Drop` guard and
  server-shutdown cleanup that never kills a recycled pid.

Routes: `GET/POST /terminal/sessions`, `PATCH/DELETE
/terminal/sessions/{id}`, `GET /terminal/sessions/{id}/replay`,
`GET /terminal/history`, `GET /terminal/history/commands`,
`DELETE /terminal/history/{id}`, and `WS /terminal/ws?session=…` (without
`session` it still creates one, so older clients keep working).

### 6.2 Display

Measured in headless Chromium at 1500×950 (font 13 px):

| Check | Before | After |
|---|---|---|
| Screen vs host width | 1168 vs 1160 (overflow) | 776 vs 792 (inside) |
| Screen vs host height | 648 vs 638 (overflow) | 702 vs 707 (inside) |
| Reported dimensions | `—` | `97 × 39` |
| PTY agreement | shell sized 80×24 in some paths | `tput cols/lines` = `97`/`39` |
| Workspace bottom vs viewport | 3+ px below the fold, page scrolled | inside the viewport |

The shell now fills the available height, panes keep their xterm instance when
hidden, and every layout change (tab, split, dock, font, window, zoom) refits
and pushes the new size to the PTY.

### 6.3 Agent console and missions

The Agents dock shows the real SSE tool stream (agent, mission, task, command,
output, exit code, duration) and the persisted execution ledger with the actual
stdout/stderr. A mission selector follows a mission's tasks, executions and
errors, and offers cancel/resume through the existing mission routes. The
assistant can explain a mission's activity; it receives the mission snapshot as
context and still cannot act.

### 6.4 System monitor

`SystemProbe` reads `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
`/proc/mounts` + `statvfs`, `/proc/net/dev`, `/sys/class/thermal` and
`/sys/class/hwmon`, plus `nvidia-smi` when present. Rates use cached deltas.
Every optional surface degrades explicitly (`available: false` + `reason`,
`rates_reason`, `disks_reason`). Process `cmdline` is capped and masked; the
signal endpoint only accepts the caller's own processes, refuses pid 1 and the
server pid, requires `confirm: true` and writes an audit row.

Observed on this machine: AMD Ryzen 7 4800H (16 threads, real per-core and
load), 15.0 GiB RAM, GTX 1660 Ti via `nvidia-smi` (utilisation, VRAM,
temperature), `Tctl` 78 °C, ext4 root.

### 6.5 Developer integration

Git: status (porcelain v2), diff (capped), log, branches, remotes, stash count;
mutations limited to stage/unstage/stash/stash-pop/checkout/commit, with
confirmation for checkout, stash-pop and commit, and no push/reset/clean path
in the code. Cargo: fixed task map, real streamed output, exit code and
`file:line:column` diagnostics, cancellable jobs.

### 6.6 Assistant and risk analysis

`POST /terminal/assistant` runs through a dedicated `Terminal Assistant` agent
(`tools = []`, `permissions = []`) so the model can only produce text. Without
a configured provider it returns 503 with the provider error and a hint — it
never fabricates an answer.

`POST /terminal/analyze` is deterministic: it tokenizes quoting-aware segments,
resolves paths relative to the shell cwd, inspects the arguments and reports
findings (delete, overwrite, permissions, privilege, system, network, secrets,
publish, remote-code, fork bomb) with `requires_confirmation` and
`reversible`. It states explicitly that it is a heuristic and does not prove a
command safe.

### 6.7 Verification

- `crates/vexelyn-api/tests/terminal_command_center.rs`: 5 integration tests +
  1 Chromium CDP test (`web/test/terminal_command_center_cdp.mjs`).
- `web/test/terminal_cdp.mjs` and `web/test/terminal_activity_cdp.mjs` updated
  to the new surface; both existing CDP tests pass again, including the proof
  that an agent command never appears in the user PTY.

### 6.8 Artifacts and command workflows

Artifacts are derived, never invented: an entry exists only when an execution
in the ledger contains a **completed** `fs.write` tool call whose path still
canonicalizes inside `allowed_file_roots`. The API reports name, media type,
size, SHA-256 (≤4 MiB), provenance (execution/mission/task/agent) and a bounded
text preview; downloads are capped at 8 MiB. `tests/artifacts.rs` covers the
happy path, out-of-root exclusion, mission filtering and vanished files.

The reverse direction reuses the workflow engine: `POST /terminal/workflows`
turns typed commands into a draft workflow whose trigger is manual and whose
steps are the new `shell_command` node kind. Each step calls `shell.exec`
through `ToolExecutor`, so PolicyEngine, approvals, audit and the sandboxed
environment (cleared env, `HOME=cwd`) apply unchanged. Shell operators are
refused, so a pipeline must be expressed as explicit steps. The E2E test runs
the generated workflow, approves each paused step, and asserts real output.

The mission launcher in the Agents dock posts the objective to the real
planner with agent, mode and budget, refuses with an explicit message when no
agent exists, and surfaces the planner or provider error otherwise — it never
fakes a plan.

`tests/terminal_phase_s_e2e.rs` is the central scenario: a real Rust project
in a temporary workspace (Git repository with an intentionally failing test),
a real planner, three tasks (`git.status`, `cargo test`, `fs.write`), one
approval per sensitive step, a report artifact with provenance, the mission
report and verification, and the proof that none of the agent commands appear
in the user PTY.

`tests/terminal_assistant_e2e.rs` proves the assistant path with a model
boundary: a local mock answers the question through the provider registry and
`AgentRuntime`, the answer is returned with its execution id, and that
execution is readable through the API.

`tests/agent_artifact_e2e.rs` closes the loop at the other end: a local
OpenAI-compatible mock emits one `fs.write`; the test proves the file does not
exist before the approval, exists after it, is present in the execution ledger,
and is then listed by `/artifacts` with its hash and preview.

### 6.9 Not delivered in this branch

- tmux-style survival of PTY sessions across a **server restart** (buffers
  survive and can be replayed read-only; the process does not).
- Semantic (embedding) history search; current search is textual.
- Visual artifact comparison (diff between two artifacts) and deletion policy.
- The Phase S scenario is verified at the API and engine level; the dock's
  rendering of that specific mission is not driven by CDP.
- GPU monitoring for non-NVIDIA hardware.

These are listed in `PROJECT_STATUS.md` rather than presented as working.
