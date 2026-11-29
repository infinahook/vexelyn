# AUTONOMOUS INTELLIGENCE — AUDIT

**Date:** 2026-11-29
**Branch:** `feat/autonomous-intelligence-engine` (from `feat/terminal-command-center` @ `ff2c7ff`, v0.42.0)
**Scope:** the real intelligence loop — intent, planning, agent/model/capability
selection, execution, verification, recovery, memory, resources, observability.

> The mission brief referenced `/home/arbigenix/Documents/vexelyn`, v0.41.2 and
> `be14904`. The actual checkout is `/home/arbigenix/Documents/deepseek-harness/vexelyn-main`,
> the branch base is `ff2c7ff` (0.42.0, Terminal Command Center installed and
> running), working tree clean. This audit describes that code.

## 1. Real execution path today

```text
Chat / API / CLI / Studio / Terminal dock
        |
  MissionExecutor.plan()      -> LLM planner (JSON) -> validated DAG -> SQLite
  MissionExecutor.start()     -> ready_batch(join_all) -> AgentRuntime.start()
        |                                  -> approval pause / resume
  AgentRuntime (only tool loop) -> CapabilityResolver -> PolicyEngine -> ToolExecutor
        |                                  -> ModelRouter -> provider
  ExecutionState ledger + messages/tool outcomes -> build_report()
        |                                  -> ledger-based verification
  Events (SSE) + audit hash chain + SQLite
```

## 2. What is genuinely implemented

| Area | State | Evidence |
|---|---|---|
| AgentRuntime tool loop, approvals, resume | OPERATIONAL | existing suites, activity CDP |
| Mission planner + DAG + bounded parallel batches | OPERATIONAL | `mission_planner_executes_dependency_graph_end_to_end` |
| Per-task capabilities/model/permissions persisted | OPERATIONAL | domain `Task`, mission tests |
| Approval pause/resume of a mission | OPERATIONAL | `mission_waits_for_approval_and_resumes_after_approval` |
| Crash recovery, fail-closed | OPERATIONAL | interrupted execution becomes `uncertain`, no blind replay |
| Ledger-based task verification | OPERATIONAL (basic) | `build_report` compares task output with persisted execution |
| ModelRouter capability filtering + fallback | OPERATIONAL | runtime router tests |
| Capability / policy / approvals / audit | OPERATIONAL | security suite |
| Memory + FTS, workspace isolation | OPERATIONAL | memory tests, isolation fix |
| Agent delegation (bounded) | OPERATIONAL | `chat_agent_delegates_to_another_agent` |
| Workflows, scheduler, terminal command center | OPERATIONAL | v0.41/v0.42 suites |
| Deep research with sources | OPERATIONAL | `deep_research_end_to_end_persists_report_and_plan` |
| Chat → Mission | OPERATIONAL | Studio chat mode |
| Studio mission graph | OPERATIONAL | CDP mission graph test |

## 3. Gaps that block "autonomous intelligence"

| # | Gap | Consequence | Exit condition |
|---|---|---|---|
| G1 | No structured **Goal Specification** (constraints, success criteria, deliverables, missing information, assumptions) | the planner receives only free-text title/objective; impossible to audit WHY a plan was built | spec persisted per mission and exposed by API |
| G2 | **Agent selection** is whatever the caller passes; the planner only sees a flat list | under/over-provisioning; no role/capability/availability reasoning | deterministic selection with recorded scores and reasons |
| G3 | **Capability discovery** is implicit in agent tool grants; nothing lists required capabilities per objective and proves coverage | a plan can be impossible before it starts | required capabilities inferred + coverage report |
| G4 | **Model selection** uses only the orchestrator's configured model; profiles exist but are not applied per task | one slow/expensive model for everything | explicit route requirements per mission/task + recorded decision |
| G5 | **No plan versioning**; replanning would overwrite `mission.plan` | no audit of adaptation | versioned plans table + API |
| G6 | **Verification is ledger-equality only** (status + final content match) | "verified" can be claimed without proving the side effect (file, exit code, sources) | evidence-based verification (files/hash/exit codes/sources) persisted |
| G7 | **No bounded repair**: one failed task fails the mission | no autonomous recovery | idempotent retry with recorded repair, non-idempotent stays fail-closed |
| G8 | **No resource-aware concurrency**: `max_parallel` is mode-defined, ignores RAM/load | oversubscription on small machines | concurrency capped by measured available resources |
| G9 | **No mission timeline/explainability API** | decisions are scattered in events | ordered timeline + selection rationale |
| G10 | **Memory is a flat store**: no working/episodic/procedural context assembly for missions, no context budget | long missions lose decisions; prompt context is ad hoc | context assembly with budget/compression |
| G11 | Studio has no intelligence/verification view | operators cannot inspect decisions | minimal panels wired to real endpoints |
| G12 | Autonomy levels exist as `ApprovalMode` and `AutonomyLevel` but are not surfaced per mission decision | ambiguity about who approved what | mission-level autonomy recorded and enforced |

## 4. Risks observed in the current code

- Planner output is trusted after schema/DAG validation only; capability feasibility is
  not checked before execution.
- `ready_batch` parallelism is fixed by mission mode; no memory/load guard.
- Failed tasks abort the mission even when the failure is transient.
- `TaskVerification` says "verified" on ledger equality without side-effect evidence.
- No stored record of why an agent/model was chosen for a task.

## 5. Delivery plan (this branch)

P0 — cognitive core: goal specification, capability/agent/model selection with
rationale, versioned plans, evidence-based verification, bounded repair,
resource-aware concurrency, timeline API.
P1 — memory/context assembly with budget and workspace isolation, Studio
intelligence panel.
P2 — autonomous repair policies beyond bounded retry (replanning), richer deep
research synthesis.

Migrations stay additive; no engine is duplicated: MissionExecutor remains the
only orchestrator, AgentRuntime the only tool loop, PolicyEngine the only
authority for risky actions.
