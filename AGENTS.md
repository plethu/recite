# Recite Agent Instructions

Recite is a Rust-first deterministic dialogue compiler, runtime, and tooling project for
ECS-oriented games, dual-licensed MIT OR Apache-2.0. Do not introduce incompatible dependencies,
proprietary content or copied private material.

## Workflow

- Follow [CONTRIBUTING.md](CONTRIBUTING.md) for setup, branch and commit conventions, contribution
  policy and protected merges. Use `gh` with explicit `--repo plethu/recite` for forge work.
- Keep changes within the request and preserve unrelated user edits. Commits, pushes, review
  requests and merges must stay within the authorized delivery stages.
- Run `scripts/check-git-policy.sh` locally. The complete gate is `just check` (`mise run verify` is
  an alias; use `mise exec -- just check` without shell activation). Use `just check fast` and
  focused checks for narrow changes and the complete gate for broad or high-risk changes. Plan dirty
  local source with `just perf scope --working-tree --explain`; let supported commands reuse
  matching cached results.
- GitHub owns outstanding tasks and milestone state. Verify linked issue and milestone state after
  an authorized merge.
- Repository guidance must work from a fresh checkout without personal skills or machine-local
  instruction files. Keep general personal workflows in the maintainer's own configuration.

## Product Invariants

- Runtime traversal is deterministic; game-side effects stay outside the runtime.
- Effects are typed, schema-checked requests emitted to the caller.
- Runtime state is serializable without game state.
- Author-visible line and choice IDs remain stable once written.
- Outputs, choices, metadata, effects and diagnostics are structured values.
- Validation catches malformed content without running a game engine.
- Semantic changes include tests unless explicitly exploratory.

## Contracts and Release

Code, tests, fixtures and schemas own behaviour; there is no separate specification. Decisions go in
issues and PRs, not repository files; what the code must keep becomes a type, a test or a short
comment at the site. Recite stays before 1.0 while the maintainer dogfoods it; when it reaches 1.0
is the maintainer's call.

## Comments and Documentation

Comment only what the code cannot say: constrained module docs, non-obvious behaviour and its
reason, and domain explainers. Do not restate the code, cite document sections or write prose
inventories of fields, commands or tests. Nothing that dates: no dates, measurements, issue numbers
or history in code, comments or docs. User-facing documentation lives in `docs-site/` and package
READMEs.

## Task Routing

| Task                                                     | Repository skill                                                              |
| -------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Rust implementation and maintainability                  | [Rust quality](.agents/skills/recite-rust-quality/SKILL.md)                   |
| Parser, compiler, runtime, schema and language semantics | [Core language](.agents/skills/recite-core-language/SKILL.md)                 |
| Tests, fixtures, diagnostics, LSP and benchmarks         | [Testing and diagnostics](.agents/skills/recite-testing-diagnostics/SKILL.md) |
| Writer visual design, UX passes and UI regression review | [Writer design council](.agents/skills/recite-writer-design-council/SKILL.md) |
| GitHub planning, milestone integration and merge checks  | [GitHub workflow](.agents/skills/recite-github-pm/SKILL.md)                   |

Load relevant skills only. For reviews, use the relevant domain skill and inspect the final diff,
callers and verification evidence. Follow session delegation rules; do not spawn reviews by default.
Keep this file to workflow, invariants and task routing, and repo-local skills to Recite-specific
procedures.
