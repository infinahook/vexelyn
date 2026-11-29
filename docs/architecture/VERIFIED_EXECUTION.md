# VERIFIED EXECUTION

## Principle

An executed task is not a verified result. The mission report distinguishes:

- the task output produced by the agent (text);
- the persisted execution ledger (`executions` table, tool calls, outcomes);
- the side-effect evidence checked from the filesystem/exit codes/sources;
- the verification state written to `mission_verifications`.

## Verification pipeline

`MissionExecutor::build_report` calls `cognitive::verify_execution` for every
completed task with:

1. `status == "completed"` and `final_content == task output`;
2. each tool result: no `error`, no `ok:false`;
3. `shell.exec`: `output.exit_code == 0`;
4. `fs.write`: target file exists inside an allowed root; size and SHA-256 are
   recorded;
5. `web.search`/`research.deep`: source count is recorded (a zero result or a
   search error is visible evidence, but does not by itself fail a text answer);
6. `git.*`: completed without error.

Only proven side effects (shell exit codes, written files including SHA-256)
and the ledger decide the state. A missing file or a non-zero shell exit yields
`failed`; a ledger mismatch yields `unverified`. Read-only auxiliaries
(`documents.search`, `memory.search`, web search) contribute evidence entries
and never fabricate success: their failures remain visible in the evidence
array even when the task is ledger-verified.

A mission-level row summarises counts (`verified`, `failed`, `unverified`).

## What this does not prove

- It does not prove semantic correctness of an answer, only that the claimed
  side effects are real and the ledger agrees.
- The reviewer-as-a-second-agent pattern is not automated; a review task can be
  planned explicitly.
- Crash recovery remains fail-closed: an interrupted non-idempotent execution is
  `uncertain` and is never replayed automatically.
