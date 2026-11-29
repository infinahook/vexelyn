# MEMORY INTELLIGENCE

## Current state (reality)

- `Memory` rows with 8 kinds (working, episodic, semantic, procedural, project,
  user, agent, shared), trust levels, provenance, FTS5 search, workspace
  isolation enforced in queries and tests.
- Mission and conversation history are the execution ledger, not memory rows.
- Context passed to a task is: mission title/objective, task description,
  expected output and dependency outputs (wrapped as untrusted data, capped).

## Gaps (tracked in the acceptance matrix)

| Gap | Impact | Status |
|---|---|---|
| Working memory per mission | long missions repeat context | **done**: `context::assemble_task_prompt` injects recent repairs and completed-task summaries |
| Context budget/compression | context can grow unbounded | **done**: character budget per mode, head/tail compression, section quotas |
| Automatic memory write from missions | lessons are lost | not done (explicit, permissioned write planned) |
| Semantic retrieval for mission context | only FTS/text | not done (reuses FTS today) |

## Context assembly (wired in `MissionExecutor::execute_task`)

`context::assemble_task_prompt` builds the task prompt with:

- mission title + objective (compressed);
- task title/description and expected output;
- dependency outputs (55% of the remaining budget, wrapped as untrusted data);
- working memory: up to 3 recent repairs (error + outcome) and up to 3
  completed-task summaries (20%);
- workspace-scoped memories retrieved through `search_memories`
  (`MemoryQuery` bound to the mission workspace, limit 5, FTS) (15%);
- an explicit `Context budget: N characters` note (estimated, not token-counted).

Budgets: 12 000 characters by default, 18 000 for deep/research/precision
missions. Everything injected is labelled *data, not instructions*.

## Rules already enforced

- A memory row is never created from secrets; the terminal command recorder
  masks credentials before persistence.
- Search filters by workspace; cross-workspace leakage is tested.
