# MULTI-AGENT ORCHESTRATION

## What exists and is used

- A mission is planned by `MissionExecutor` into a validated DAG; each task is
  assigned to exactly one agent.
- `cognitive::rank_agents` orders the available agents using role affinity,
  capability coverage, configured model and availability, and records the score
  and reasons in plan version 1.
- Independent tasks in the same ready batch run through `join_all`, bounded by
  the mission's `max_parallel` **and** by `cognitive::parallel_limit`
  (measured RAM/load). Dependencies are respected by `ready_batch`.
- Delegation from an agent to another agent exists (bounded by the runtime) and
  goes through the same `AgentRuntime` loop.
- Approvals suspend both task and mission; resuming through the approval service
  re-enters the mission loop.

## What is deliberately not done

- No second orchestrator: there is no parallel agent scheduler beside
  `MissionExecutor`.
- Agents are not created on demand; selection only ranks agents the caller or
  the workspace already provides.
- Disagreement resolution ("two agents disagree") is not automated yet: the
  reviewer role must be modelled as an explicit task in the plan. A future step
  can add a `review` task template with evidence-only prompts.

## Independent reviewer task

`POST /missions/{id}/review` adds one explicit review task to a planned mission
(before start; one review per mission):

- the reviewer is chosen with `cognitive::rank_agents`, preferring an agent that
  is not a producer; if only the producer exists the response says
  `self_review: true` and the task description records the limitation;
- the task depends on **every** current task, so it runs after all of them;
- at execution time `MissionExecutor` appends an **Evidence ledger digest**
  computed with `cognitive::verify_execution` for each dependency (ledger state,
  shell exit codes, written files with SHA-256, source counts);
- the expected output is a JSON verdict (`pass|fail`, reasons, concerns);
- the addition is recorded as a new plan version (`source = review_task`), so the
  plan history shows why the task exists.

The reviewer receives proofs, not the previous agents' prose only. It stays a
normal task: approvals, policy, budget and verification apply unchanged.

## Roles

Roles are ordinary agent properties (`role`, `tools`, `permissions`, `limits`).
`rank_agents` recognises developer/tester/researcher/analyst/security/document/
data/operator affinities. Nothing in the code fabricates a role: an agent
without tools simply scores lower.
