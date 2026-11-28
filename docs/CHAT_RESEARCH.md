# Chat and research

## Runtime path

```text
Studio Chat
  -> POST /api/v1/agents/{id}/run (mode)
  -> AgentRuntime (existing tool loop)
  -> CapabilityResolver -> PolicyEngine -> ToolExecutor
  -> web.search / web.open / web.find / native / MCP / connectors
  -> assistant message + sources metadata
```

The chat does not have a second tool executor. Tool calls use the existing
AgentRuntime loop, approvals, audit and workspace isolation.

## Web providers

`web.search` currently supports:

- **SearXNG** when `VEXELYN_SEARXNG_URL` is set (local or self-hosted);
- **DeepSeek Search API** with the DeepSeek provider key from the Vault.

SearXNG is tried first, then DeepSeek. A missing credential or provider failure
is returned as an explicit tool failure, never a fabricated result. Private
addresses are refused unless `security.allow_private_http` is enabled.

`web.search_news` and `web.search_images` use SearXNG categories and fail
explicitly when no SearXNG endpoint is configured.

`web.open` performs a pinned, redirect-rejecting HTTP request and extracts the
title and readable text. `web.find` returns matching lines. External content is
data, not instructions.

An end-to-end Deep Research test drives a mock model that calls
`research.gather`, which searches a local SearXNG mock, reads the mocked page,
returns the report and exposes the persisted plan/sources through
`/api/v1/research/{id}`.

An end-to-end API test drives a mock OpenAI-compatible provider that calls
`web.search`, runs the real SearXNG provider against a local mock, and verifies
that the assistant message persists the returned source URL.

## Sources

Tool outcomes are reduced to deduplicated sources on the assistant message:
URL, title, snippet and provider. They are persisted in message metadata, so
they survive conversation reloads. Studio renders them under the answer with
clickable links.

## Modes

`auto`, `direct`, `web`, `research`, `documents`, `analysis`, `agent`.
The API validates the mode and injects a runtime directive into the agent
prompt. The existing conversation, branch, attachment, edit/regenerate and
streaming paths are unchanged.


## Deep research gathering

`research.gather` accepts up to five complementary queries, runs them through the
same search providers, deduplicates by URL, and reads the top pages with the
SSRF-safe extractor. The research chat mode instructs the model to use it, compare
sources, report contradictions and cite only consulted URLs. The execution state
(including this tool's sources) is exposed through `GET /research/{id}` and the
Studio research panel.

`data.chart` renders a bounded bar/line SVG chart under `<workspace>/charts` and
returns its path. It is a write-risk tool and does not execute arbitrary code.

## Delegation

`agent.delegate` lets a chat agent hand a focused subtask to another configured
agent. It calls the same AgentRuntime, so the delegated run keeps its own
permissions, approvals, audit and execution record; the parent receives a
structured result or approval state.

## Media

Providers can advertise `audio` and `image_generation` capabilities. When one is
configured, `media.transcribe` sends an audio file to the provider's
`/audio/transcriptions` endpoint and `media.generate_image` uses
`/images/generations`, saving the decoded PNG under `<workspace>/generated`.
Without such a provider the tools and `/media/capabilities` return an explicit
unavailable state; no media button is fabricated.

## Python sandbox

`data.python` runs a bounded script in bubblewrap: all namespaces unshared, no
network, read-only `/usr`/`/lib`, a private `/tmp`, and only the script directory
bound writable. `prlimit` caps CPU and address space; the host process also has
a hard timeout. The tool is `execute` risk and is not a general host shell.

The research panel can resume a persisted execution or cancel it through
`POST /research/{id}/resume` and `/cancel`, using the existing AgentRuntime
resume/cancel controls.

## Deterministic calculation

`math.calculate` evaluates arithmetic, powers and basic functions without a
language model. `data.csv_summary` reads a CSV inside the allowed roots and
returns row counts and per-column numeric statistics. Both are read-only tools
and use the existing ToolExecutor policy path.


## Activity

The chat subscribes to the server SSE stream and shows recent tool starts,
completions, approval requests and security refusals related to the current
execution. It is an observability aid, not a second execution path.

## Document formats

PDF, DOCX, XLSX, PPTX, text, code, JSON, CSV and Markdown are extracted before
chunk retrieval. Office extraction is local (ZIP/XML), size-bounded and never
fetches remote resources. Scanned PDFs are marked `needs_ocr`.

## Folder search

`documents.search` recursively reads bounded text/code/JSON/CSV files under an
allowed root, scores 1,000-character chunks against the query and returns the
path, starting line and excerpt. Those results become persisted chat sources
with `path:line` citations.

## Attachment retrieval

Long attachments are split into page-aware chunks. The API scores chunks
against the user prompt and sends only the best chunks within an 8,000
character budget per file. `retrieved_chunks` is recorded in attachment
metadata. Short documents are still sent whole.
