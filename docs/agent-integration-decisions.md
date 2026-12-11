# Coding agent decisions

Coding agents like Claude Code, Codex, Cursor, and Zed's agent run Recite's tools on someone's
behalf. This note documents how Recite works with them, what it leaves out, and when to revisit
those decisions.

## Boundary

Agents help people author and integrate by checking a project, rebuilding, assigning IDs, wiring
scenes into an engine, and fixing what the tools report. Recite is not a tool for generating
dialogue, and nothing here invites an agent to write a script for a writer who hasn't asked. The
script belongs to the writer. Tools assign IDs and check the project, while the words come from
people.

## Evidence

In a trial on 7 December 2026, a Sonnet 5.5 agent was given a starter project from `recite new` and
no Recite documentation, only the project itself and the CLI's help text. A writer gave it four
requests: add a line, add a reply leading to a new beat, make the project valid with its test
passing, and rename a beat. It finished all four.

- It never invented a stable ID. Following the starter's header comment ("keep each @id") and
  `recite id --help`, it wrote new lines without IDs and ran `recite id assign`, leaving existing
  IDs untouched.
- The first thing it looked for was a README, and there wasn't one.
- `recite compile` required `--output` even though the manifest already names the asset, and the
  freshness error's advice ("run `recite compile` again") fails as written.
- `recite coverage` similarly asked for an asset path the manifest already holds.
- With no beat-rename command in the CLI, it used `sed` instead. That was safe in a one-file
  starter, though it wouldn't be in a real project.

One trial with one model is a smoke test, not a study. Still, it showed where the toolchain's own
help gives out, which is what the follow-up issues address.

In December 2026, a researcher also gathered dated sources on current practice. Because those notes
came from search summaries rather than the primary pages, the figures below are secondhand:

- Measurements comparing CLIs against MCP for local developer tools come from single-case vendor and
  individual tests, such as [OpenRouter](https://openrouter.ai/blog/insights/mcp-vs-cli-vs-skills)
  and [Checkly](https://www.checklyhq.com/blog/mcp-vs-cli-token-efficiency/), and they mostly favour
  the CLI on token cost. The case made for MCP rests on authentication and access scoping in hosted
  or multi-user services, which a local compiler doesn't have.
- Comparable local tools like Ruff, Biome, and Cargo have community wrappers, but no official MCP
  server turned up for them. That is absence of evidence, not a stated decision by those projects.
- About twenty agents read `AGENTS.md`. A February 2026 study
  ([arXiv 2602.11988](https://arxiv.org/abs/2602.11988)) found that generated context files lowered
  task success and raised cost, while human-written ones helped only marginally. Short files stating
  commands and hard constraints did better than long ones.
- [Ahrefs' May 2026 study](https://ahrefs.com/blog/llmstxt-study/) found that 97% of `llms.txt`
  files got no AI requests at all. Most of the traffic that did arrive came from coding tools, which
  is the one signal relevant to developer documentation.
- Guidance for agent-friendly CLIs converges on structured output, stable error codes, actionable
  errors, non-interactive defaults, and dry runs. Recite already has all of these.

## Decisions

| Question                             | Decision                                      | Reason and reopening condition                                                                                                                                                                                                                                                                                                                               |
| ------------------------------------ | --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| CLI as the agent interface           | Adopt; it already is                          | All of these agents run commands. `--format structured` NDJSON, stable diagnostic codes with `recite explain`, deterministic `run` and `trace`, and `recite id assign` carried the trial without outside help. The remaining work is fixing where the CLI's own advice ran out (#476, #477, #478).                                                           |
| MCP server                           | Skip                                          | Duplicating the CLI behind a second protocol adds maintenance for a local tool with no authentication to scope. Revisit if a widely used harness can call MCP tools but cannot run commands, or if Recite gains a hosted service.                                                                                                                            |
| Starter guidance                     | Adopt a short README from `recite new`        | A README was the first thing the trial agent looked for. Shipping one short file for the project owner, which agents also read, covers the check loop and says whose words the script holds (#479). Don't write an `AGENTS.md` into writers' projects; agent instructions are for the project owner to write.                                                |
| `llms.txt` on the documentation site | Defer                                         | Evidence of use is thin. Cost no longer argues against it: the site now builds with Eleventy, whose output step already writes the sitemaps from the page list and could write `llms.txt` beside them (reason revised 11 December 2026, after the move off Astro and Starlight). Revisit if site logs show coding agents fetching it.                        |
| Language server for agents           | No Recite work now                            | Harnesses that show agents LSP diagnostics, such as Claude Code's code-intelligence plugins, register each language through a plugin of their own, leaving Recite to maintain one per harness. Revisit when a harness offers a standard way to register a language server that Recite can ship.                                                              |
| Guarding stable IDs                  | Rely on `recite id`; no agent-specific checks | The trial agent used `id assign` and changed no existing ID. For anyone editing a project, `recite id check` reports ID problems and `recite catalog status` shows the entries a changed ID leaves missing. Revisit if agents start hand-writing or rewriting IDs; checking IDs against a base revision would help people too, so it wouldn't be agent-only. |

## Revisit

Run the trial again once the CLI's project defaults land (#476, #477, #479), using more than one
agent and model, and record where they stumble. Revisit the MCP and `llms.txt` decisions when the
conditions above are met, not on a schedule.
