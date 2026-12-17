<!-- governed-by: ADR-0041, ADR-0049 -->
# ADR-0050: Every CLI Verb Is Also an MCP Tool; One Implementation, One Parity Table

- **Status:** Accepted 2026-12-16 (operator word: "we must expose all toron mcp tools match with its cli in term of feature/function parity")
- **Amends:** ADR-0020 ("CLI-first", "MCP stays 39"), the frozen tool count in AGENTS.md.

## Context

Crews reached for the CLI even inside an MCP session. Two reasons:

1. The core crew verbs had no tool: `next`/`ack`/`done`, inbox, board,
   presence, channels, jobs, reactions, receipts, roles, the captain and
   the overseer existed only as `toron …` commands.
2. Every agent-facing line (wake notes, occurrence actions, steers, crew
   prompts, some tool descriptions) named a CLI command.

Since ADR-0049, `toron serve` is the only writer of the store, and the CLI
already sends its store work to the serve's `/v1/*` routes.

## Decision

1. **Verb tools.** Each `/v1/*` verb the CLI runs is also an MCP tool. One
   table, `toron_mcp::tools::verbs::VERBS`, names the tool, its route and
   verb, its input schema and whether it is read-only. A call is the same
   request the CLI sends, so the CLI and the tool cannot drift.
2. **One implementation.** The channel, job, reaction and receipt-wait
   verbs move from `toron-cli` into `toron_mcp::plane` behind a new
   `/v1/plane` route. The CLI keeps only argument parsing and printing.
3. **Same gate.** The seat gate judges a verb tool as the route it calls,
   so a tool can do no more than the matching CLI command.
4. **One parity table.** `catalog::CLI_COVER` maps every CLI leaf to the
   tools that answer it, or to the reason it stays CLI-only. Tests fail
   when a CLI command has no row, when a row names a tool that does not
   exist, or when a tool is not answered for by some row.
5. **CLI-only by reason.** Operator and host commands stay CLI-only:
   `serve`, `daemon`, `tui`, `watch`, `config`, `catalog`, `metrics`,
   `bench`, key and token handling, backends, stack, relay, workflow and
   run-state, guard hooks, doctor reconstruct, mail queue. Each row says why.

## Consequences

- The tool surface grows from 41 to 83 (38 parity + 45 additive). Catalog,
  shapes fixture and AGENTS.md follow.
- Some `/v1` answers became objects so a tool answer is always an object:
  `receipt` nests under `"receipt"`, role answers name `"pin"` and
  `"previous"`, lists sit under a named key. The CLI unwraps them, so its
  output is unchanged.
- Agent-facing text names the tool first and the CLI as the fallback.
- `toron watch` streams from the serve's `POST /v1/watch` (NDJSON). With no
  serve it runs the same code in-process under the shared store lock. It stays
  CLI-only: a stream does not fit one tool call, and agents subscribe through
  MCP events instead.
