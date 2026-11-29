# MEMORY INTELLIGENCE

## Current state (reality)

- `Memory` rows with 8 kinds (working, episodic, semantic, procedural, project,
  user, agent, shared), trust levels, provenance, FTS5 search, workspace
  isolation enforced in queries and tests.
- Mission and conversation history are the execution ledger, not memory rows.
- Context passed to a task is: mission title/objective, task description,
  expected output and dependency outputs (wrapped as untrusted data, capped).

## Gaps (tracked in the acceptance matrix)

| Gap | Impact | Planned exit |
|---|---|---|
| No working-memory rows per mission | long missions repeat context | derive working memory from plan + task outputs, capped |
| No context budget/compression | context can grow unbounded | assemble context with a token budget and summarise old steps |
| No automatic memory write from missions | lessons are lost | explicit, permissioned write at mission end (never secrets) |
| No semantic retrieval for mission context | only FTS/text | reuse provider embeddings when advertised |

## Rules already enforced

- A memory row is never created from secrets; the terminal command recorder
  masks credentials before persistence.
- Search filters by workspace; cross-workspace leakage is tested.
