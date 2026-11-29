# AUTONOMOUS INTELLIGENCE — ACCEPTANCE MATRIX

Legend: `VERIFIED` = exercised by an automated test against real code paths.
`PARTIAL` = implemented but not fully proven/connected. `NOT_STARTED`.

| # | Capability | State | Evidence | Gap |
|---|---|---|---|---|
| 1 | Goal specification (intent, complexity, constraints, criteria, deliverables, capabilities, risks, missing info, assumptions) | VERIFIED | `cognitive::tests::*` (deterministic); `objective_is_specified_planned_repaired_and_verified` asserts persisted spec | heuristics, not an LLM analysis |
| 2 | Agent selection by role/capability/availability with recorded scores and reasons | VERIFIED | same E2E: plan v1 `selection.agents[]` contains score + reasons; unit `ranks_developer_over_researcher_for_code` | ranks the provided agents, does not create/benchmark them |
| 3 | Capability discovery and coverage | PARTIAL | `capability_coverage` + `mission.capability_gap` event; unit test | gap is a warning, not a hard pre-execution gate |
| 4 | Model route requirements and dynamic selection | VERIFIED (unpinned agents) | planner route uses `route_hints`; an agent with no pinned model is routed by ModelRouter at execution time, the decision (`provider_id`, `provider_name`, `model`, reason) is persisted on the task and emitted as `mission.model_selected`; E2E `unpinned_agent_is_routed_and_decision_persisted` | pinned agents keep their configured model; per-task model profiles are not applied yet |
| 5 | Plan versioning | VERIFIED | `mission_plans` v1 written at plan time; `/missions/{id}/plans`; E2E asserts version 1 + selection | automatic replanning not implemented (a replan would append v2) |
| 6 | Evidence-based verification (ledger, exit code, files + SHA-256; source counts recorded) | VERIFIED | `verify_execution` unit tests (verified/failed/unverified); E2E asserts `shell.exit_code`, `file.written` with `sha256=`, mission row `verified` | semantic correctness is not proven |
| 7 | Bounded repair for idempotent tasks; non-idempotent fail-closed | VERIFIED | E2E: provider failure → `mission_repairs.outcome == recovered`; unit `repair_only_for_idempotent_tasks_below_max_attempts` | single strategy (retry with error context); no replan/rollback |
| 8 | Resource-aware concurrency | VERIFIED | `parallel_limit` unit tests (low memory, medium, high load, healthy, saturated VRAM) + wired in `run_ready_tasks`; `mission.resource_limit` event; NVIDIA VRAM read from `nvidia-smi` (60 s cache) and capping at 1 when ≥ 90% used | VRAM is unavailable without `nvidia-smi`; no per-GPU reservation |
| 9 | Mission timeline / explainability API | VERIFIED | `/missions/{id}/timeline` asserted ordered with `plan.version`, `repair`, `verification`, `event:*` | no Studio panel yet |
| 10 | Memory & context intelligence for missions | VERIFIED (textual) | `context` unit tests (budget, compression, sections); executed by `MissionExecutor::execute_task` with workspace-scoped `search_memories` | no embeddings/semantic retrieval; no automatic memory write from missions |
| 11 | Studio intelligence/verification view | VERIFIED | Intelligence modal in the mission view (`openMissionIntelligence`) + CDP assertions on sections and explicit empty states | no timeline filters/paging in the UI |
| 12 | E2E: spec → plan → execution → deliberate failure → repair → verification → report | VERIFIED | `objective_is_specified_planned_repaired_and_verified` (mock provider at the boundary only) | no live provider credential on this machine |
| 13 | No regression | VERIFIED | `cargo test --workspace` (final run) | — |
| 14 | Independent reviewer task with evidence digest and plan version | VERIFIED | `reviewer_task_receives_evidence_and_completes`: plan v2 `review_task`, reviewer depends on all tasks, mock fails without `sha256` evidence, verdict persisted and verified | reviewer is chosen from existing agents; single-agent missions are self-review (reported) |

| 15 | Explicit replanning of a failed/paused mission, versioned, completed kept | VERIFIED | `failed_mission_is_replanned_and_completes`: doomed task fails, `POST /replan` keeps completed work, plan v2 `source=replan`, replacement task completes, `mission.replanned` timeline event | explicit only (no automatic replan trigger); failure context is textual |

| 16 | Evidence arbitration of two task conclusions | VERIFIED | `arbitrate_evidence` unit tests (stronger proof wins, failed rejected, ties → manual_review); `stronger_evidence_wins_and_is_persisted` compares a file-writing task with a text-only task, decision `a` persisted, `mission.arbitrated` in timeline | explicit endpoint (no automatic trigger); human review required on ties |

| 17 | Mission budget enforcement and stop condition | VERIFIED | `exhausted_budget_stops_the_mission_and_blocks_replan`: zero budget → mission failed before any task, no executions, `mission.budget_exceeded` event, budget API exhausted, replan refused (409); funded mission completes | usage of failed attempts is not charged; no per-task pre-estimation |

## Exact test names

- `vexelyn-runtime` unit: `cognitive::tests` (10 tests: classification, ranking,
  coverage, route hints, evidence, resources, repair policy).
- `crates/vexelyn-api/tests/intelligence_e2e.rs`:
  `objective_is_specified_planned_repaired_and_verified`.
- `crates/vexelyn-api/tests/budget_e2e.rs`:
  `exhausted_budget_stops_the_mission_and_blocks_replan`.
- `crates/vexelyn-api/tests/arbitration_e2e.rs`:
  `stronger_evidence_wins_and_is_persisted`.
- `crates/vexelyn-api/tests/replan_e2e.rs`:
  `failed_mission_is_replanned_and_completes`.
- Existing missions: `mission_planner_executes_dependency_graph_end_to_end`,
  `mission_waits_for_approval_and_resumes_after_approval`,
  `mission_uses_web_and_documents_then_reports`.

## Remaining limits (honest)

- The cognitive layer is deterministic heuristics + existing engines; it does
  not pretend to be a new reasoning model.
- No automatic replanning, no rollback, no reviewer agent automation.
- Memory/context assembly and the Studio intelligence panel are the next P1
  items; they are not advertised as done.
