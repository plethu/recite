# Contributing

Recite is public source, but isn't accepting external code contributions yet while v1 architecture
settles, to minimise churn.

Issues, questions, and design feedback are still welcome on GitHub, especially where they clarify
real authoring, localisation, runtime, or tooling needs. Unsolicited external code pull requests may
be auto-closed for the time being; invited maintainer work follows the repository workflow below.

After the v1 shape is stable, I'll review and publish fuller contribution guidelines covering pull
request scope, tests, review expectations, compatibility policy, and release process.

## Maintainer setup

From a checkout, install the pinned tools and run the complete check:

```sh
mise install
mise exec -- just setup
mise exec -- just check
```

`just check` installs the JavaScript workspace dependencies from the frozen lockfile before using
them. It checks Rust, editor packages, adapters, docs, dependency policy, spelling, and benchmark
smoke. `just verify` and `mise run verify` run that same gate. It is serial and slow: it repeats the
test suite under coverage and mutation and runs every host. While editing, use `just check-fast`
(formatting, lints, tests and docs for the core workspace) and the affected area's own command; CI
runs the rest in parallel. With mise activated in your shell, the `mise exec --` prefix is
unnecessary. Run `just` to list the cross-project commands and modules, or `just web`, `just
writer`, `just editor`, `just engines`, `just stress`, or `just perf` to list one area's commands.
Each module is also callable from its own directory without the area name, for example `cd
apps/writer && just run --project /path/to/project`.

Bun installs the frozen JavaScript workspace and runs its scripts. `bun run js:fmt`, `bun run
js:check` and `bun run js:test` run standalone Oxfmt, Oxlint/TypeScript/Knip and Bun’s native test
runner. Root `oxfmt.config.mts` and `oxlint.config.mts` own the shared defaults; package
configurations import those defaults and own their environments and generated-file exclusions. Run
the commands without `--config` so both tools discover the nearest derived configuration. Select
tests by path, for example `bun run js:test docs-site/tests` or `bun run js:test
editors/vscode/test`. Bun runs unit/contract tests and tsdown builds the extension. Explicit
compatibility probes and installed-editor checks use the host's Node runtime. Playwright owns
browser acceptance. Eleventy renders the site from Markdown and Hono TSX under Bun. Dprint owns the
other maintained languages. Shared strict compiler options live in `tsconfig.base.json`; Node
tooling and the editor inherit `tsconfig.node.json`, while the site checks browser, worker and build
code through its own `tsconfig.json`. TypeScript 7 checks all maintained TypeScript, including site
templates. `bunfig.toml` owns isolated dependency installation and the 24-hour release-age gate;
`trustedDependencies` in the root manifest owns allowed build scripts.

For a focused change:

```sh
just fmt
just clippy
just test -p recite-runtime -E 'test(restore)'
just test-doc -p recite-runtime
just editor zed test
just supply-chain
```

`fmt` deliberately formats maintained sources; `fmt-check` checks them without rewriting. `lint`
runs the configured language linters and Rust Clippy. The quality lane also runs for
documentation-only contributions. Tools are version-pinned in `.config/mise/config.toml` and scoped
mise configurations, with Bun owned by `package.json` and the .NET SDK owned by `global.json`, both
read by mise's native version-file support; `just setup` installs them and locked workspace
dependencies. The normal test recipe uses nextest; doctests have their own recipe and remain part of
the complete gate. The Zed extension is a separate Cargo workspace, covered by the format, lint, and
editor gates. `supply-chain` checks the root, Zed and Writer dependency graphs for advisories,
licenses, bans, and sources; unmaintained advisories fail only for direct dependencies, and `just
release dependency-review` lists transitive ones for release review. `unused-deps` checks the same
workspaces with cargo-machete. The existing Godot bindings and `option-ext` retain their MPL-2.0
licenses; the dependency policy names those packages explicitly. Recite's own source remains MIT OR
Apache-2.0. Distributions must retain dependency notices and the MPL source availability obligations
described in the [Mozilla FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/).

Owned Rust workspaces enable Clippy's `absolute_paths` lint. Import a useful owner instead of
repeating long crate paths in signatures and expressions; keep names such as `navigation::Target`
and `Target::Workspace` qualified. `clippy.toml` permits short paths up to three segments. Rustfmt
orders imports; Clippy checks their use. Macro and attribute paths follow Clippy's upstream
coverage.

The complete check needs network access for dependency installation and the advisory database. Its
isolated fixture builds also need temporary disk space. If `/tmp` is a small RAM-backed filesystem,
use `TMPDIR=/var/tmp just check`; the temporary directory must be outside the checkout so isolation
checks and editor project discovery retain their intended boundaries. Rust and Unity headless tests
require no database or running game. The complete adapter gate also runs a temporary headless Godot
project; its pinned 4.6.3 host is provisioned by the scoped `.config/mise/config.godot.toml`
environment. That host lane currently requires Linux x86_64. Other platform-host and expensive
stress evidence have explicit commands:

```sh
just stress scale --nocapture
just stress watch --nocapture
just engines godot
just editor host neovim
just editor host vscode
just editor host zed
```

Host commands fail when their prerequisites are absent. The VS Code/VSCodium and Zed runners
currently require Linux x86_64, Cage, wtype, and official host downloads; see their `--help` output
and `docs/editor-parity-contract.md` for the evidence boundaries. These runs do not establish
other-platform support or replace the release benchmark baseline.

The required Rust CI lane also runs `just coverage` and `just mutants`; the Writer lane runs `just
writer coverage`. Coverage floors apply separately to each named production owner, and the critical
mutation scope includes downstream consumers and a baseline. These commands use the pinned Cargo
tools and LLVM component installed by mise. Proptest runs with ordinary tests and persists shrunk
failure seeds; CI uses 256 cases per property. See
[testing policy](docs/spec/quality.md#175-enforced-rust-test-assurance) for the enforced targets and
scope. Run the affected assurance command before committing changes to these contracts or tests.

### Local check reuse

During editing, run the affected commands above. `just perf scope --working-tree --explain` plans
coverage from committed, staged, unstaged and untracked source using the CI selector; it ignores
build output and does not execute checks. Use `just check` at a complete integration checkpoint.
Repeat a check when its inputs change or a failure still needs investigation.

Formatting, language linting, spelling, workflow syntax and CI harness tests use Mise's native
artifact cache through their existing Just commands. The scoped `.config/mise/config.checks.toml`
owns caching, the shared conservative source group, bounded environment and native task commands;
referenced Just recipes still own the language-specific checks. Dirty and untracked source,
repository configuration, resolved tool versions, supported environment and tracked file membership
invalidate results. Successful tasks remain reusable when a later task fails, across linked Git
worktrees and independent checkouts. Mise follows directory symlinks when collecting sources.

`bun run js:unused` runs Knip with native configuration in `package.json`. Entry patterns name
external hosts and build entrypoints; other source files remain reachable through imports. The VS
Code host provides `vscode` at runtime and its matrix runner loads `@vscode/test-electron` from the
extension workspace. Eleventy is invoked by its direct CLI path. These uses are declared explicitly
because they are outside Knip's ordinary import graph. Mise owns the non-JavaScript check binaries.

The workflow check runs actionlint and pinned zizmor offline, blocking medium/high security findings
with ordinary failure exit codes. Two narrowly annotated `pull_request_target` triggers run only
base-owned policy/cache retirement. Low/informational advice remains available through `zizmor
--offline .github`; network-dependent advisory scans are fresh work, not cached evidence.

Mise prefers upstream prebuilt Cargo tools and falls back to source builds when no compatible binary
is available. CI installs only each lane's declared tools; nested setup commands must also name
their tools so they do not provision the complete development environment.

The experimental cache requires Mise 2026.11.12 or newer; CI pins the tested release. Cached
commands select the installed pinned tools ahead of ambient PATH additions. Run `just setup` before
the quality lane; cached tasks do not provision unrelated tools. Bun does not implicitly load
ignored dotenv files. For a fresh run, use `MISE_TASK_CACHE=off just fmt-check` or
`MISE_TASK_CACHE=off mise -E checks,quality run --jobs 1 check:quality`; `off` disables both reads
and writes. Use this mode for unpinned tool experiments; it keeps the bounded environment. Run the
underlying commands directly when experimenting with additional environment variables. Normal Mise
version overrides are part of the native key.

Mise keeps task artifacts in its shared user cache, bounded to 512 MB and seven days. CI restores
and saves only task artifacts in its own scoped GitHub Actions cache; it does not upload Mise state
or local developer results. Git policy, advisories, Rust tests, coverage, mutations, native
acceptance and performance measurements still execute fresh. Local results do not establish
protected merge checks. Cache uploads after cancellation are best effort. No hosted cache account is
required.

## Formatting and validation

Versioned configurations own formatter/linter selection and coverage. Use the common commands above;
`just quality` lists the non-Rust lane.

Recite source, Fluent, gettext PO and Tree-sitter queries use their parser, typed-contract and
fixture gates. They are validated, not automatically reformatted: whitespace and deliberately
incomplete inputs can be test data. Generated files and frozen historical evidence are excluded
explicitly in the formatter configurations; their generators or owning tests check them. Do not edit
dependency/theme sources to satisfy our style rules.

Writer control models keep role-specific selection and toggle state in enums. The existing ast-grep
gate rejects multiple `Option<bool>` state fields in one control under `src/design`; independent
configuration overrides remain outside that rule. Complexity and nesting limits alone do not check
the relationships between those fields.

Owned Rust coordination uses distinct value types for numeric identities and freshness markers. The
same ast-grep gate checks production source across the root, Writer and editor/tool workspaces. It
rejects primitive fields, parameters and aliases named for IDs, revisions, generations, sequences,
epochs, tokens, tickets or serials, including optional, atomic and homogeneous collection storage.
Reuse an existing domain type or introduce a newtype; a type alias does not distinguish identities.
Keep numeric wire encodings at serialization boundaries. Counts, indexes and format-version numbers
stay numeric. The rule relies on semantic naming; it cannot infer identities hidden behind arbitrary
names or the role of each value in mixed containers.

Language spellings have one owner in `recite-core`: effect modes, metadata targets, schema type
references, condition return types and metadata context selectors spell and parse themselves through
`as_str`/`Display` and `FromStr`, and `recite_core::lexical` owns the symbol and placeholder name
rules and the `speaker` header field name. The ast-grep gate rejects match arms that write those
spellings out again and hand-built `enum:`/`registry:`/`array:`/`metadata:` prefixes,
`field:speaker`, and header keys compared with `"speaker"`. Author-facing labels with different
wording are presentation and are not matched.

The [site](docs-site/README.md) uses Eleventy with mise-managed Bun for builds and checks. Its
output is static HTML, CSS and browser modules; hosting needs no Node server or UI framework
runtime. Python wheels used to distribute formatters are tools, not new application modules.

Shared formatter and Markdown lint settings live in `.config/`; Cargo-deny uses `.cargo/deny.toml`,
and spelling settings live in `Cargo.toml` workspace metadata. Tools discover these files
automatically. The root `justfile` loads shared command modules from `.config/just/`.

## Performance tooling

Use [profiling and optimisation](docs/profiling-and-optimisation.md) for benchmark selection,
process measurements, CPU sampling and allocation probes. `just perf` lists commands; its harness
checks run in `just check`. The [LSP overview](docs/lsp-cancellation-design.md) owns concurrency,
and [dependency decisions](docs/lsp-dependency-decisions.md#maintainer-tooling-language) own harness
language choices and conditions for replacing or extending that owner.

Keep current ownership, commands, limits and reopening conditions in their existing guides.
Concluded reports belong in Git or PR history. Raw captures, benchmark output and disposable probes
belong under ignored `target/` or a local archive, rather than in the maintained source tree. Keep
shared regression inputs in their fixture owner. Historical milestone counts and prose are not CI
contracts.

## Project Notes

- Recite is hosted on GitHub. Use `gh` with `--repo plethu/recite` for issue and pull-request
  operations.
- Recite is dual-licensed public open source under MIT OR Apache-2.0. Do not submit proprietary
  content, copied private material, or dependency code that is incompatible with that distribution.
- The [production specification](docs/recite-production-spec.md) routes to subsystem contracts in
  `docs/spec/`. Read the affected chapter; GitHub owns implementation task state, and historical
  measurements remain separate.

## Change and review workflow

Start standalone work from `main` on a short-lived `<kind>/<short-kebab-topic>` branch. Supported
kinds are `feat`, `fix`, `refactor`, `perf`, `ci`, `docs`, `test`, `build`, `chore`, `spike`,
`release`, `security` and `integration`. Never prefix a branch with an issue number.

Commit subjects begin with `[REC-N] <type>(optional-scope): <subject>`, with at most one explanatory
body sentence and no agent-attribution trailers. Run `scripts/check-git-policy.sh` locally.
Standalone PR titles use the same issue code as every commit in their range; the body includes
`Closes #N`, `Fixes #N`, `Resolves #N`, `Refs #N` or `References #N` matching that title. Use a
closing reference when the PR completes the issue; use a nonclosing reference when work remains
after merge.

Milestone work uses a coordinator-owned `integration/<short-kebab-topic>` branch from `main`.
Delegated slices use isolated purpose-first branches/worktrees at its stated base SHA, do not open
slice PRs, and are reviewed before mechanical integration. The final PR targets `main`, carries
`workflow/integration`, and uses the milestone tracking issue's code in its title and closing token.
Its commits may address multiple issues; list the included changes in the PR.

Protected `main` requires signed commits, current required CI and resolved review threads. Inspect
the final diff and address review findings before merging. Use native GitHub checks and protection:

```sh
gh pr view PR --repo plethu/recite
gh pr checks PR --repo plethu/recite --required
gh pr merge PR --repo plethu/recite --squash --delete-branch --match-head-commit REVIEWED_SHA
```

Merge only when authorized, against the reviewed head. Optional automated reviews are advisory; they
do not replace maintainer approval or cover later changes. Verify linked issue and milestone state
after merging. Do not bypass protection with direct pushes to `main`.

### Optional Jujutsu workflow

Git remains supported. With jj 0.45.1 or later, start a separate colocated clone with `jj git clone
--colocate https://github.com/plethu/recite.git recite-jj`. Existing linked Git worktrees need no
conversion. Configure jj's user identity and signing backend/key explicitly; Git's `commit.gpgsign`
does not configure jj signing. For example, use `jj config set --repo signing.backend gpg` and `jj
config set --repo signing.key YOUR_KEY` for an existing OpenPGP key.

After `jj new main@origin`, edit and run focused checks, then prepare one delivery revision:

```sh
jj describe -m '[REC-N] ci: describe the change'
jj bookmark set ci/topic -r @
jj new
jj sign -r ci/topic
revision=$(git rev-parse refs/heads/ci/topic)
git verify-commit "$revision"
RECITE_BRANCH_NAME=ci/topic RECITE_HEAD_REF="$revision" scripts/check-git-policy.sh
```

The empty child initially has the delivery tree. Before making further edits, use the same
`RECITE_BRANCH_NAME` and `RECITE_HEAD_REF` overrides for `mise exec -- just check`. Checks read the
current working tree; after subsequent edits, return to the delivery tree before verifying that SHA.
Once publication is authorized, push the verified revision with `git push origin
"$revision:refs/heads/ci/topic"` and follow the protected PR workflow above. Review and merge the
SHA resolved after signing; rewriting or signing again changes it. jj change IDs help track edits,
but check reuse follows source inputs rather than change IDs. jj 0.45.1 does not support `jj
workspace add --colocate`.

## Instructions and skills

`AGENTS.md` routes agents to repository contracts and the four Recite-specific skills under
`.agents/skills/`. Humans can use those procedures directly; no personal skill collection or
machine-local instruction file is required. Contributor requirements belong here or in their owning
contract, and enforceable rules belong in versioned configuration and checks.

Maintainers may keep general skills, agent/model preferences and personal working agreements in
their own agent configuration. Do not reference them as repository prerequisites, import a
maintainer's home-directory instructions, or copy a general skill collection into this checkout.

## CI coverage

[`scripts/ci/ci-scope.py`](scripts/ci/ci-scope.py) and its tests own affected-lane selection.
Inspect it with `just perf scope --explain` to see triggering files, and verify it with `just perf
check`. The unconditional `required-check` rollup rejects missing, failed, cancelled and unexpected
skipped results. Trusted policy executes base-owned code with read-only permissions, separately from
ordinary untrusted CI.

Open work in progress as a draft PR. Drafts run the fast correctness set: policy, formatting,
linting and the affected contract lanes. Marking a PR ready runs the full set without another push,
adding mutations, Writer coverage and timing, Windows and macOS LSP sessions, and the benchmark and
workflow regression comparisons. Non-draft PRs and pushes to `main` always run the full set. A draft
run's `required-check` covers only the fast set, so merge after the ready run's `required-check`
passes.

No CI job installs from the Ubuntu archive. Jobs that need native packages run in
`ghcr.io/plethu/recite-ci`, built from [`scripts/ci/Dockerfile`](scripts/ci/Dockerfile) with the
package sets in [`scripts/ci/apt-install.sh`](scripts/ci/apt-install.sh); Flatpak builds use
Flathub's build image. Workflows pin both by digest, and `tests/ci/test_ci_image.py` keeps every
`recite-ci` pin identical and every container job's steps on Bash. To change a package set, edit the
script, push the branch, run the CI image workflow on it (`gh workflow run ci-image.yml --ref
BRANCH`) and pin the digest from that run's summary in the same PR. Merging republishes the image
from `main`; Renovate's regex manager moves every `recite-ci` pin together after the weekly rebuild.

Workflow definitions own lanes, schedules and manual complete/package runs. Only the weekly schedule
runs every lane, so a failed or cancelled scheduled run opens or updates one issue labelled
`ci-canary`, assigned to the repository owner, and the next passing scheduled run closes it. Run
package previews before release or after platform-dependent changes. Installed package and native
accessibility acceptance require their own evidence.

Ordinary PRs and main pushes run affected source checks and validate package metadata and all
supported Nix build plans without building installers. Full native, Nix, Flatpak and CLI archive
matrices run on scheduled, manual and release verification. Config moves compare settings across
both paths; spelling metadata and formatter changes do not select runtime tests. Dependency checks
have their own lane, and source formatting/linting does not build the site's WASM bridge.

### Automated tool updates

`.github/renovate.json` configures the hosted Renovate GitHub App for tool/runtime and pinned action
updates. One grouped batch may be open at a time, with a Monday maintenance window, seven-day
release age, explicit approval for major updates and no automerge. Normal rebasing keeps strict
branch protection intact. GitHub App commits must be signed and carry the maintenance issue prefix
and PR reference. Rust toolchain bumps remain manual because the trusted policy also pins its parser
toolchain. Keep activation pending until a real generated PR satisfies these rules.

Application dependency updates and lockfile maintenance remain outside this initial rollout; #246
owns the outstanding dependency remediation. Renovate's native Cargo/Bun/npm managers are available
when that policy is settled. The repository configuration is portable to the open-source CLI if the
hosted service becomes unsuitable; no private task runner or hosted build cache is required.

## Preparing and publishing releases

Use [SemVer 2.0](https://semver.org/). Before 1.0, bump the minor version for incompatible public
changes and the patch for compatible fixes. From 1.0, use major/minor/patch for breaking
changes/additions/fixes. The product tag is `vVERSION`; core crates share the root version, while
Writer and the FFI crate retain their own version groups. ABI and persisted-format counters change
only for their respective compatibility rules.

Number previews explicitly: `0.2.0-beta.1`, `0.2.0-beta.2`, `0.2.0-rc.1`, `0.2.0-rc.2`, then
`0.2.0`. Alpha is available for earlier development. Beta invites feedback; RC freezes intended
scope while addressing release blockers. Changing code or an embedded version requires a new
candidate run. Published versions and signed tags are immutable; corrections get a new version. Do
not use build metadata to distinguish releases.

Writer preserves SemVer in application identity. Debian installers map the prerelease separator to
`~` so beta → RC → stable upgrades follow
[Debian's version ordering](https://www.debian.org/doc/debian-policy/ch-controlfields.html#version).

Keep the release's accepted scope, compatibility notes, known limits and candidate run in a GitHub
release issue attached to the relevant milestone. Link unresolved blockers there rather than copying
task state into Markdown. The issue body becomes release notes. Before stable 1.0, assess
[§22–23](docs/spec/release.md#23-acceptance-criteria-for-a-serious-v1), including remaining consumer
evidence; green CI alone does not establish readiness.

1. Create a release branch such as `release/prepare-v0-2-0-beta-1` from current `main`, linked to
   that release issue. Branches follow the usual kebab-case policy; tags retain exact SemVer.
   Provision tools with `just release setup`, inspect `just release prepare VERSION`, then apply
   with `just release set-version VERSION`. This helper updates the core product only; the FFI
   version is deliberately excluded. Writer keeps its own preview version: when a release ships
   Writer changes, use `just release prepare-writer VERSION` and `just release set-writer-version
   VERSION` with Writer's next version in the same PR. Review the manifest, lockfile, installer and
   AppStream changes and update `CHANGELOG.md`. Commit with `[REC-N] release: prepare VERSION` and
   use the usual protected PR workflow with `Refs #N`, keeping the release issue open until
   publication succeeds. No helper commits, tags, pushes or publishes.
2. After the approved merge, resolve the complete commit ID. Dispatch **Release candidate** from
   `main`, supplying that exact `commit`, prepared `version` and `api_baseline`: a prior accepted
   revision recorded in the release issue. `just release api-check BASELINE` also runs locally. It
   resolves the baseline to a full SHA and checks default-feature core/parser/compiler/runtime,
   build/config/import/adapter/UI APIs with an explicit additive-only budget; the
   [Rust API reference](docs-site/src/content/docs/reference/rust-api.md) records this set. This
   avoids permissive version inference across beta/RC numbers. Engine adapters, FFI/ABI, persisted
   formats and feature combinations still require their own consumer evidence. Before the first
   product release only, use `initial` to record that no published baseline exists; this is not a
   compatibility pass. Intentional breaking changes require an accepted new baseline and migration
   notes in the release issue. Candidate artifacts retain this API report and bind it into the
   receipt. It runs complete correctness, performance/session and distribution verification,
   exercises archived CLI/LSP binaries, and collects Writer installers. Wait for success and inspect
   its receipt and artifacts. Branch rehearsals are supported but cannot be published. Candidates
   expire after 30 days; rerun expired candidates rather than rebuilding inside publication.
3. Once release publication is authorized, create and verify one annotated signed product tag: `git
   tag -s vVERSION COMMIT -m 'Recite VERSION'`, `git verify-tag vVERSION`, then `git push origin
   refs/tags/vVERSION`. The signing key must be registered with GitHub so its tag API reports a
   verified signature. Never force-update or recycle a version tag.
4. Dispatch **Publish verified release** from `main` with the successful candidate run, same
   version/commit and release issue. Before the first publication, configure the GitHub `release`
   environment to allow only `main` and require maintainer approval. Its optional
   `CARGO_REGISTRY_TOKEN` is needed only when explicitly selecting Rust `crates` to publish. Leave
   that input blank for artifact-only previews. For first registry publication, use `registry_only`
   with dependency-ordered batches within cargo-release's default five-new-crate limit; each batch
   checks the same candidate and publishes no GitHub release. Once those dependencies are available,
   run final publication with `registry_only` false and any remaining selected crates. Publication
   checks workflow origin, tag identity and all hashes, stages a draft, then publishes those
   artifacts without rebuilding them. Beta/RC versions are GitHub prereleases. Registry publication
   verifies crate packages separately; it does not rebuild the downloadable artifacts.
5. Verify the published assets and notes, close the release issue and reconcile its milestone. If
   publication fails, inspect partial registry uploads and the unpublished draft before retrying;
   delete only an incomplete draft, never overwrite a public release or re-upload different bytes
   under an existing crate version. Stable promotion requires a stable-version preparation PR and
   fresh candidate, even when its code matches the last RC.

### Fixes to a published release

Only the newest published series receives fixes. Land the fix on `main` through the usual PR, then
prepare the next patch version with the steps above.

When `main` already carries changes that cannot ship in a patch, create a `release/vMAJOR-MINOR`
maintenance branch such as `release/v0-2` from the last tag of that series, and give it the same
protection rules as `main` before its first PR. A fix still lands on `main` first. Cherry-pick it
with `git cherry-pick -x` onto a short-lived branch and open a PR against the maintenance branch; CI
and the trusted policy run there as they do for `main`. Prepare the patch version on that branch,
dispatch **Release candidate** from `main` with the maintenance commit, then tag and publish as
above. A tag is accepted only for a commit on `main` or on its own series' maintenance branch.
Delete the branch when the series stops receiving fixes.
