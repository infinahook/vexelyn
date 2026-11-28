# VEXELYN integration audit

- Branch: `feat/v0.40-autonomous-orchestration`
- Base: `main` at `13fff8a`
- Audit scope: real execution paths, not endpoint presence.
- The installed `vexelyn.service` and its data were not touched.

## Observed architecture

```text
Studio / CLI / API
        |
   Conversation or Mission
        |
   MissionExecutor (planner, task DAG, report)
   AgentRuntime (tool loop, approvals, resume)
        |
 CapabilityResolver -> PolicyEngine -> ToolExecutor
        |
 ModelRouter -> providers
 Native tools / MCP / connectors / plugins / browser / research
        |
 SQLite: missions, tasks, executions, messages, audit, events
```

Reused foundations:

- `vexelyn-domain` contracts and migration-compatible SQLite models;
- `vexelyn-runtime::AgentRuntime` as the only agent/tool execution loop;
- `MissionExecutor` for planning, dependencies and task reports;
- `ModelRouter` for capability-filtered provider/model selection;
- `ToolExecutor`, approvals, audit and workspace isolation;
- Chat/Research, document extraction/RAG, data, media and delegation tools;
- Studio SPA and SSE event stream.

## Capability matrix

| Capability | Status | Evidence / gap |
|---|---|---|
| AgentRuntime tool loop | OPERATIONAL | Existing tests and Chat E2E |
| CapabilityResolver / Policy / approvals | OPERATIONAL | Existing security and approval tests |
| ModelRouter capability filtering | OPERATIONAL | Runtime router tests |
| Chat web search + citations | OPERATIONAL | `chat_web_search_end_to_end_persists_sources` |
| Deep Research | OPERATIONAL | `deep_research_end_to_end_persists_report_and_plan` |
| Document extraction / chunk RAG | OPERATIONAL | Extraction and Office tests |
| Folder RAG + `path:line` citations | OPERATIONAL | `documents.search` tests |
| Data tools / Python sandbox | OPERATIONAL | Math, CSV, sandbox tests |
| Media adapters | PARTIAL | Real adapters exist; external provider required |
| Agent delegation | OPERATIONAL (new proof) | `chat_agent_delegates_to_another_agent`; concurrency bounded |
| Mission planner + task DAG | OPERATIONAL (new proof) | `mission_planner_executes_dependency_graph_end_to_end` |
| Mission report persistence | OPERATIONAL (new proof) | Same E2E checks tasks, executions, report |
| Task budget accounting | OPERATIONAL (new) | Completed task usage is persisted and summed into the report |
| Mission approval + resume | OPERATIONAL (new proof) | `mission_waits_for_approval_and_resumes_after_approval` |
| Mission restart after process crash | OPERATIONAL fail-closed | `mission_recovery_refuses_to_replay_interrupted_task`; no automatic replay |
| Task explicit capability/model fields | OPERATIONAL (new proof) | Task now persists required capabilities, model and permissions |
| Studio mission graph | OPERATIONAL (new proof) | `studio_mission_graph_renders_via_chromium_cdp` |
| Studio live approval | OPERATIONAL (new proof) | `studio_approval_button_decides_pending_action` |
| Workflows / scheduler | OPERATIONAL (new proof) | `workflow_runs_an_agent_node_end_to_end`; `workflow_waits_for_approval_and_resumes_after_approval` |
| Scheduler in central scenario | PARTIAL | Scheduler engine exists; not exercised here |
| Memory / workspace isolation | OPERATIONAL (new fix) | Search now filters by workspace; isolation test added |
| Result verification | OPERATIONAL (ledger-based) | Report compares task output with persisted execution status/final content |
| Contradiction/cross-check verification | PARTIAL | Mission modes request cross-check; no deterministic verifier |
| E2E multi-component mission | OPERATIONAL (new proof) | `mission_uses_web_and_documents_then_reports` |
| Fully unified central scenario incl. approval | OPERATIONAL (new proof) | `central_scenario_web_change_approval_and_verification` |
| Chat -> Mission handoff | OPERATIONAL (new UI path) | Chat mode "Mission" creates and plans a mission |

## Breakages corrected in this phase

1. The mission planner/task graph had no integration proof. Added a deterministic
   provider test that creates a two-task DAG, plans it through MissionExecutor,
   starts it, verifies dependency order/persistence and two execution records.
2. Agent delegation had no concurrency ceiling. Added a four-active-delegation
   guard to prevent runaway fan-out.
3. Mission approval/resume was not proven. Added a policy-gated `shell.exec`
   mission test: the mission waits, no side effect happens, approval resumes it,
   the file is created and the mission completes.

## Remaining risks

- Crash recovery preserves completed tasks and marks an in-flight execution
  `uncertain`, refusing to replay it; this is safe but requires manual review.
- Tasks now persist required capabilities, model and permission lists; runtime
  enforcement still uses the assigned agent, so audit visibility is improved
  without weakening the authorization source of truth.
- Studio mission views are not asserted through Chromium in this phase.
- Cross-agent contradiction detection is prompt-driven, not a deterministic
  verifier.
- External providers, audio and image generation still require configuration.

## Next priorities

1. Extend the central scenario with Chat input and Studio presentation; the
   backend mission path now covers research, change, approval, verification and
   report.
2. Crash/restart mission resume test with idempotency assertions.
3. Studio mission/task graph browser test.
4. Explicit task capability/model provenance fields.
