# AUTONOMOUS INTELLIGENCE — ARCHITECTURE

**Branch:** `feat/autonomous-intelligence-engine` (from 0.42.0)
**Scope:** the cognitive layer added on top of the existing engines. It does not
replace them: `MissionExecutor` stays the only orchestrator, `AgentRuntime` the
only tool loop, `PolicyEngine` the only authority for risky actions.

## Pipeline

```text
objective (free text)
  -> cognitive::analyze_objective()        GoalSpec (intent, complexity, criteria,
                                           constraints, capabilities, risks, missing info)
  -> cognitive::rank_agents()              explainable agent scores
  -> cognitive::capability_coverage()      coverage + gap event
  -> cognitive::route_hints()              planner route requirements
  -> MissionExecutor.generate_plan()       DAG (existing planner, enriched prompt)
  -> mission_plans v1                      goal + selection + coverage + route persisted
  -> MissionExecutor.start()               ready batches capped by real resources
         -> AgentRuntime -> CapabilityResolver -> PolicyEngine -> ToolExecutor
  -> failure?                              bounded repair for idempotent tasks
  -> build_report()                        ledger + side-effect evidence verification
  -> mission_verifications                 per task and per mission
  -> timeline API                          events + plans + repairs + verifications
```

## Goal specification

`GoalSpec` is deterministic for a given objective (no model call), so a plan can
be re-derived and audited. Fields: `intent`, `complexity`, `estimated_steps`,
`constraints`, `success_criteria`, `deliverables`, `required_capabilities`,
`risks`, `missing_information`, `assumptions`, `autonomy`.

The spec is persisted in `mission_goals` at plan time and injected in the
planner prompt as *data*, never instructions.

## Selection

- `rank_agents` scores role affinity (intent), capability coverage, configured
  model, availability and step limits; reasons are stored with the plan.
- `capability_coverage` reports which required capabilities no selected agent
  declares; a gap emits `mission.capability_gap` (warning) and is recorded.
- `route_hints` derives `needs_tools`, `needs_structured_output`, `min_context`
  and `prefer_local` from the goal; the planner route uses them.

## Model routing

Pinned agents keep their configured provider/model (`start_with_context` gets no
override). An agent with no provider and no model is routed at execution time
with `RouteRequirements { needs_tools: agent.tools non-empty, min_context: 4096 }`;
the chosen route is applied as an explicit override and persisted on the task
(`inputs.model_decision`) and as `mission.model_selected`. The planner already
routes with `route_hints`.

## Execution and repair

`ready_batch` is capped by `cognitive::parallel_limit`, which reads
`/proc/meminfo` and `/proc/loadavg` and returns an explicit reason. When the cap
is lower than the mission's `max_parallel`, `mission.resource_limit` is emitted
once.

On task failure, a task is retried only when it is **idempotent** and below
`max_attempts`. The retry appends the real error to the task description
(`[repair] ...`), records `mission_repairs` (`strategy`, `error`, `outcome`) and
emits `task_status` with `status=repairing`. Non-idempotent failures remain
fail-closed.

## Replanning

`POST /missions/{id}/replan` (failed or paused missions only): completed tasks
are kept, the planner receives the failure context (task title/status/error) as
data, new tasks depend on the completed ones so they can use their outputs, the
merged graph is validated, and a new plan version (`source=replan`) is written.
The mission returns to `ready` with its previous report cleared; the old failure
remains visible in the timeline.

## Budgets and stop conditions

`MissionExecutor::run_ready_tasks` sums `task.budget_used_usd` before every
batch. If the mission budget is exhausted, no new task starts: the mission is
failed with an explicit error, `mission.budget_exceeded` is emitted and
`metadata.budget` records spent/budget. `GET /missions/{id}/budget` exposes the
same figures. `POST /missions/{id}/replan` refuses an exhausted mission (409).

Limits: cost is charged when a task completes (failed attempts are not billed),
and no per-task pre-estimation exists yet.

## Verification

`cognitive::verify_execution` checks the persisted execution rather than the
model's prose:

- ledger status and final-content equality;
- every tool call outcome (`error`/`ok`);
- `shell.exec`: real exit code must be 0;
- `fs.write`: file must exist under an allowed root, with size and SHA-256;
- `web.search`/`research.deep`: at least one persisted source;
- `git.*`: command completed.

Results are stored in `mission_verifications` (task rows + mission summary) with
the evidence array. States: `verified`, `unverified`, `failed`.

## Context assembly

`MissionExecutor::execute_task` builds each task prompt through
`context::assemble_task_prompt`: budgeted sections (objective, task,
dependencies, working memory from repairs/completed tasks, workspace-scoped
memories) with head/tail compression. See `MEMORY_INTELLIGENCE.md`.

## Independent review

`POST /missions/{id}/review` appends a review task with an evidence digest (see
`MULTI_AGENT_ORCHESTRATION.md`) and records it as a plan version. This is the
only reviewer automation: it is explicit, bounded to one task, and honest about
self-review when no second agent exists.

## Disagreement arbitration

`POST /missions/{id}/arbitrate {task_a, task_b}` compares the two persisted
executions with `cognitive::verify_execution` and `cognitive::arbitrate_evidence`.
Scores weight the verification state and the proof strength (shell exit code,
written file + SHA-256, sources); a margin below 5 points, two failed
executions, or two ledger-only successes produce `manual_review` — the system
refuses to choose arbitrarily. Decisions are stored in `mission_arbitrations`,
emitted as `mission.arbitrated` and appended to the timeline.

## Studio

The mission modal exposes an **Intelligence** view wired to the API: goal
specification, plan versions with agent selection/coverage/route, verification
rows with their evidence and the ordered timeline. It renders the persisted
rows (or an explicit empty state), nothing is recomputed for display.

## Explainability

`GET /missions/{id}/timeline` returns an ordered list composed of persisted
events, plan versions, repairs and verifications. `GET /missions/{id}/spec`,
`/plans`, `/verifications`, `/repairs` expose the rest. No private model
reasoning is displayed: only decisions, evidence and errors that were recorded.

## Data (additive migration `0015`)

`mission_goals`, `mission_plans` (versioned), `mission_verifications`,
`mission_repairs`. Existing missions/tasks/executions are untouched.

## Limits

- One repair strategy: idempotent retry with error context. No automatic
  replanning yet (a replan would append a new plan version).
- Agent selection orders the caller-provided agents; it does not create agents.
- Context assembly and memory retrieval for missions are not yet wired (see
  `MEMORY_INTELLIGENCE.md` and the acceptance matrix).
