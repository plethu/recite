# Coding agent decisions

This note records how Recite meets coding agents (Claude Code, Codex, Cursor, Zed's agent and
others) that run its tools on someone's behalf, what it chose not to build, and when to revisit
that.

## Boundary

Agents help people author and integrate: they check, rebuild, assign IDs, wire scenes into an engine
and fix what the tools report. Recite doesn't become a tool for generating dialogue, and nothing
here invites an agent to write a script for a writer who hasn't asked. The script is the writer's.
Tools assign IDs and check the project; the words come from people.

## Evidence

**Agent trial, 7 December 2026.** A Sonnet 5.5 agent with no Recite documentation, only a project
from `recite new` and the CLI's own help, took four requests from a writer: add a line, add a reply
leading to a new beat, make the project valid and its test pass, and rename a beat. It finished all
four.

- It never invented a stable ID. The starter's header comment ("keep each @id") and `recite id
  --help` led it to write new lines without IDs and run `recite id assign`, and no existing ID
  changed.
- It looked for a README first and found none.
- `recite compile` needed `--output` though the manifest names the asset, and the freshness error's
  advice, "run `recite compile` again", fails as written.
- `recite coverage` needed an asset path the manifest already holds.
- With no beat rename in the CLI, it renamed the beat with `sed`. That was safe in a one-file
  starter and wouldn't be in a real project.

One trial with one model is a smoke test, not a study. It shows where the toolchain's own help runs
out, which is what the follow-up issues address.

**Current practice.** A researcher collected dated sources in December 2026, through search
summaries rather than the primary pages, so the figures below are secondhand:

- Measurements of CLI against MCP for local developer tools come from single-case vendor and
  individual tests, such as [OpenRouter](https://openrouter.ai/blog/insights/mcp-vs-cli-vs-skills)
  and [Checkly](https://www.checklyhq.com/blog/mcp-vs-cli-token-efficiency/). They mostly favour the
  CLI on token cost. The cases for MCP are about authentication and access scoping for hosted or
  multi-user services, which a local compiler doesn't have.
- No official MCP server turned up for comparable local tools such as Ruff, Biome or Cargo; only
  community wrappers exist. That is absence of evidence, not a stated decision by those projects.
- `AGENTS.md` is read by about twenty agents. A February 2026 study
  ([arXiv 2602.11988](https://arxiv.org/abs/2602.11988)) found generated context files lowered task
  success and raised cost, and human-written ones helped only marginally. Short files that state
  commands and hard constraints beat long ones.
- [Ahrefs' May 2026 study](https://ahrefs.com/blog/llmstxt-study/) found 97% of `llms.txt` files got
  no AI requests. The few that did came mostly from coding tools, which is the one signal relevant
  to developer documentation.
- Guidance for agent-friendly CLIs converges on structured output, stable error codes, actionable
  errors, non-interactive defaults and dry runs, all of which Recite already has.

## Decisions

| Question                             | Decision                                      | Reason and reopening condition                                                                                                                                                                                                                                                                                                                                         |
| ------------------------------------ | --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| CLI as the agent interface           | Adopt; it already is                          | The agents above all run commands. `--format structured` NDJSON, stable diagnostic codes with `recite explain`, deterministic `run` and `trace`, and `recite id assign` covered the trial without help. Fix where the CLI's own advice ran out: #476, #477, #478.                                                                                                      |
| MCP server                           | Skip                                          | It would duplicate the CLI's commands behind a second protocol to maintain, for a local tool with no authentication to scope. Revisit if a widely used harness can't run commands but can call MCP tools, or if Recite gains a hosted service.                                                                                                                         |
| Starter guidance                     | Adopt a short README from `recite new`        | The trial agent looked for a README first. One file for the person who owns the project, which agents also read, lists the check loop and says whose words the script holds: #479. Don't write an `AGENTS.md` into writers' projects; a project's agent instructions are its owner's to write.                                                                         |
| `llms.txt` on the documentation site | Defer                                         | Evidence of use is thin, and generating it adds a Starlight plugin pinned to Astro versions. Revisit if coding agents are seen fetching it in the site's logs, or if Starlight generates it itself.                                                                                                                                                                    |
| Language server for agents           | No Recite work now                            | Harnesses that show agents LSP diagnostics, such as Claude Code's code-intelligence plugins, register each language through a plugin of their own, so Recite would need one per harness. Revisit when a harness offers a standard way to register a language server that Recite can ship.                                                                              |
| Guarding stable IDs                  | Rely on `recite id`; no agent-specific checks | The trial agent used `id assign` and changed no existing ID. `recite id check` reports ID problems, and `recite catalog status` shows the entries a changed ID leaves missing, for anyone who edits. Revisit if agents are seen hand-writing or rewriting IDs; a check that compares IDs against a base revision would help people too, so it would not be agent-only. |

## Revisit

Repeat the trial when the CLI's project defaults land (#476, #477, #479), with more than one agent
and model, and record where they stumble. Revisit the MCP and `llms.txt` decisions on the conditions
above, not on a schedule.
