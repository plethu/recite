# Contributing

Recite welcomes contributions. One person maintains it, so the process below spends my attention,
and yours, on changes we've agreed on before anyone writes code.

## Start with an issue

Every change starts as an issue, including bug fixes and documentation. Use the
[issue forms](https://github.com/plethu/recite/issues/new/choose): a bug report says what you did,
what you expected and what happened; a proposal describes the problem or need before any solution.
Questions, and notes on how Recite went for you, are welcome too.

When an issue is ready for someone outside the project to take on, I label it
`contribution/welcome`. Say on the issue that you'd like to work on it and I'll assign it to you.

A pull request then:

- links its issue in the description with `Closes #N`, or `Refs #N` if work remains afterwards;
- has a title in the form `[REC-N] <type>: <subject>`, such as `[REC-42] fix: keep line IDs when
  reordering`, because the title becomes the commit on `main`. Branch names and commit subjects in
  your fork are up to you. Commit bodies are kept on `main`, so keep each to one sentence at most,
  without attribution trailers or CI skip directives such as `[skip ci]`; and
- passes the checks below for the area it changes.

An automated check applies this every half hour. A pull request with no linked issue gets one
comment explaining what to do and closes after 14 days. One linked to an issue I haven't triaged yet
waits on me, with no deadline. For a small fix that obviously needs no discussion, I may label the
pull request `contribution/accepted` instead. First-time contributors' CI runs after I approve it.

## AI assistance

You may use AI tools. These rules apply:

- You are the author. Understand every line you submit, be ready to explain it in review, and run
  the checks yourself.
- Describe how you used AI tools in the pull request; the template asks. Honest disclosure is never
  a reason to reject a change.
- A person writes, or reads and edits, every issue, pull request description and comment before it
  is posted. Don't point agents at the tracker to open issues, pull requests or comments unattended.
- Generated output must be yours to license under MIT OR Apache-2.0. Don't submit copied code or
  text.
- If a contribution looks generated and unreviewed, I close it without a detailed review.

I use coding agents heavily on Recite myself. Agent-written pull requests and comments here are
posted from my account, after my review, and say so in a footer. The same accountability applies.

## What to expect

I aim to reply to new issues within a week, but this is a side project and some weeks I won't manage
it. Changes must keep the product invariants in [AGENTS.md](AGENTS.md#product-invariants): runtime
traversal stays deterministic, game state stays outside the runtime, and written line and choice IDs
stay stable. Larger design changes start as a proposal labelled `status/design-needed`.

Contributions are accepted under the project's MIT OR Apache-2.0 licence, as Apache-2.0 section 5
describes. Report security problems privately, as [SECURITY.md](SECURITY.md) explains, not in a
public issue.

## Development setup

From a checkout, install the pinned tools and run the complete check:

```sh
mise install
mise exec -- just setup
mise exec -- just check
```

`just check` installs the JavaScript workspace dependencies from the frozen lockfile before using
them. It checks Rust, editor packages, adapters, docs, dependency policy, spelling, and benchmark
smoke tests. `mise run verify` runs that same gate. It is serial and slow: it repeats the test suite
under coverage and mutation and runs every host. While editing, use `just check fast` (formatting,
lints, tests and docs for the core workspace) and the affected area's own command, such as `just
editor check`, `just engines check` or `just writer check`; CI runs the rest in parallel. Every
command is one word, and variants are options: `just fmt --check`, `just test --doc`, `just check
core`. With mise activated in your shell, the `mise exec --` prefix is unnecessary. Run `just` to
list the cross-project commands and modules, or `just web`, `just writer`, `just editor`, `just
engines`, `just stress`, or `just perf` to list one area's commands. You can also run each module
from its own directory without the area name, for example `cd apps/writer && just run --project
/path/to/project`.

For a focused change:

```sh
just fmt
just clippy
just test -p recite-runtime -E 'test(restore)'
just test --doc -p recite-runtime
just editor zed test
just deps
just play realistic/v1-pack
```

`fmt` rewrites maintained sources; `fmt --check` only checks them. `lint` runs the language linters
and Clippy. mise pins tools in `.config/mise/`, `package.json` pins Bun and `global.json` pins .NET;
`just setup` installs them. `deps` checks advisories, licences, bans and sources for the root, Zed
and Writer graphs and reports unused dependencies. `play` builds a fixture project in memory and
plays it; pass a fixture under `fixtures/`, a project folder or a compiled asset, then any `recite
play` options. The Godot bindings and `option-ext` keep their MPL-2.0 licences; distributions must
retain dependency notices and the MPL source obligations described in the
[Mozilla FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/).

Lint suppressions need the narrowest scope and a literal `reason`; FFI reasons begin `ffi:` and
public-contract reasons begin `compatibility:`. `scripts/quality/check-lint-suppressions.sh`
enforces this against the base branch.

The complete check needs network access for dependency installation and the advisory database. Its
isolated fixture builds also need temporary disk space. If `/tmp` is a small RAM-backed filesystem,
use `TMPDIR=/var/tmp just check`; the temporary directory must be outside the checkout so isolation
checks and editor project discovery keep their boundaries. Rust and Unity headless tests require no
database or running game. The complete adapter gate also runs a temporary headless Godot project;
the scoped `.config/mise/config.godot.toml` environment installs its pinned 4.6.3 host. That host
lane currently requires Linux x86_64. Other platform-host checks and expensive stress tests have
their own commands:

```sh
just stress scale --nocapture
just stress watch --nocapture
just engines godot
just editor host neovim
just editor host vscode
just editor host zed
```

Host commands fail when their prerequisites are missing. The VS Code/VSCodium and Zed runners
currently require Linux x86_64, Cage, wtype, and official host downloads; see their `--help` output.
These runs do not establish other-platform support or replace the release benchmark baseline.

The required Rust CI lane also runs `just coverage` and `just mutants`; the Writer lane runs `just
writer coverage`. The coverage floors live in those recipes and the mutation scope in `Cargo.toml`
workspace metadata. Run the relevant check before changing those contracts or tests, and do not
exclude production paths or suppress mutants to meet a threshold.

### Local check reuse

While editing, run the relevant commands above. `just perf scope --working-tree --explain` plans
which checks to run from committed, staged, unstaged and untracked source using the CI selector; it
ignores build output and does not run them. Use `just check` at an integration checkpoint. Repeat a
check when its inputs change or a failure still needs investigation.

Formatting, linting, spelling and workflow checks reuse mise's task cache. For a fresh run, prefix
the command with `MISE_TASK_CACHE=off`. Git policy, advisories, Rust tests, coverage, mutations and
performance measurements always run fresh.

## Formatting and validation

Recite source, Fluent, gettext PO and Tree-sitter queries are validated by their parser and fixture
gates, not reformatted: whitespace and deliberately incomplete inputs can be test data. Do not edit
dependency or theme sources to satisfy our style rules.

## Performance tooling

[Profiling and optimisation](docs/profiling-and-optimisation.md) lists the benchmark and probe
commands; `just perf` lists them too. Keep raw captures and benchmark output under `target/` or in
PR artifacts, not in the source tree.

## Project Notes

- Recite is hosted on GitHub. Use `gh` with `--repo plethu/recite` for issue and pull-request
  operations.
- Recite is dual-licensed public open source under MIT OR Apache-2.0. Do not submit proprietary
  content, copied private material, or dependency code that is incompatible with that distribution.
- Code, tests, fixtures and schemas own behaviour. GitHub owns task, milestone and release state.

## Change and review workflow

This section covers branches in this repository. Pull requests from forks need only the title and
issue link described in [Start with an issue](#start-with-an-issue).

Start standalone work from `main` on a short-lived `<kind>/<short-kebab-topic>` branch. Supported
kinds are `feat`, `fix`, `refactor`, `perf`, `ci`, `docs`, `test`, `build`, `chore`, `spike`,
`release`, `security` and `integration`. Never prefix a branch with an issue number.

Commit subjects begin with `[REC-N] <type>(optional-scope): <subject>`, with at most one explanatory
body sentence and no agent-attribution trailers. Run `scripts/check-git-policy.sh` locally.
Standalone PR titles use the same issue code as every commit in their range; the body includes
`Closes #N`, `Fixes #N`, `Resolves #N`, `Refs #N` or `References #N` matching that title. Use a
closing reference when the PR completes the issue; use a non-closing reference when work remains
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

Merge only when authorised, against the reviewed head. Optional automated reviews are advisory; they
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
current working tree; if you edit further, return to the delivery tree before verifying that SHA.
Once publication is authorised, push the verified revision with `git push origin
"$revision:refs/heads/ci/topic"` and follow the protected PR workflow above. Review and merge the
SHA resolved after signing; rewriting or signing again changes it. jj change IDs help track edits,
but check reuse follows source inputs rather than change IDs. jj 0.45.1 does not support `jj
workspace add --colocate`.

## Instructions and skills

`AGENTS.md` routes agents to the Recite-specific skills under `.agents/skills/`. Humans can follow
those procedures directly; no personal configuration is required.

## CI coverage

`scripts/ci/ci-scope.py` selects the affected lanes; `just perf scope --explain` shows why. The
`required-check` rollup rejects missing, failed, cancelled and unexpectedly skipped results.

Pull requests run the correctness checks, the core crates' coverage floors and the instruction and
memory comparison; merge once `required-check` passes. Writer's coverage and timing, critical
mutations and the latency comparison run after merge on `main` and in the weekly run, where a
failure opens the `ci-canary` issue. The installed Neovim and VS Code checks run only in weekly,
manual and release runs; Zed's needs a graphics device, so run it locally.

For Rust changes, CI compares the merged source with the target commit and compiles the same host
against both. Maintenance PRs also compare with the latest signed stable tag in their series and
build that release's parser against the proposed core. Keep API changes additive on patch branches.

For a deliberate break on `main`, start a new changelog entry with `- **Breaking in X.Y.0.**` and
describe how to migrate. The trusted policy requires a maintainer signature on the head of an
in-repository branch or maintainer approval of that exact commit. The same review applies to edits
to the API checks. After approving a contributor's changes, rerun the trusted policy. CI still
requires the consumer to compile and rejects tool failures.

Jobs that need native packages run in `ghcr.io/plethu/recite-ci`, built from `scripts/ci/Dockerfile`
and `scripts/ci/apt-install.sh`. To change a package set, edit the script, push the branch, run `gh
workflow run ci-image.yml --ref BRANCH` and pin the digest from that run's summary in the same PR.

Renovate (`.github/renovate.json`) proposes grouped tool and action updates; Rust toolchain bumps
stay manual because the trusted policy pins its parser toolchain.

Only the weekly scheduled run covers every lane. When it or a push to `main` fails, CI opens or
updates one issue labelled `ci-canary`; the next passing scheduled run closes it, or you can close
it by hand once a fix has passed on `main`.

## Preparing and publishing releases

Use [SemVer 2.0](https://semver.org/). Before 1.0, bump the minor version for incompatible public
changes and the patch for compatible fixes. From 1.0, use major for breaking changes, minor for
additions and patch for fixes. The product tag is `vVERSION`; core crates share the root version,
while Writer and the FFI crate keep their own version groups. ABI and persisted-format counters
change only under their own compatibility rules.

Number previews explicitly: `0.2.0-beta.1`, `0.2.0-beta.2`, `0.2.0-rc.1`, `0.2.0-rc.2`, then
`0.2.0`. Alpha is available for earlier development. Beta invites feedback; RC freezes the intended
scope while release blockers are fixed. Changing code or an embedded version requires a new
candidate run. Published versions and signed tags are immutable; corrections get a new version. Do
not use build metadata to distinguish releases.

Beta and RC previews publish only GitHub release artifacts, so they leave no permanent crates.io
versions. Stable versions, from `0.2.0` on, also publish the selected Rust crates to crates.io.

Writer keeps SemVer in its application identity. Debian installers map the prerelease separator to
`~` so beta → RC → stable upgrades follow
[Debian's version ordering](https://www.debian.org/doc/debian-policy/ch-controlfields.html#version).

Keep the release's accepted scope, compatibility notes, known limits and candidate run in a GitHub
release issue attached to the relevant milestone. Link unresolved blockers there rather than copying
task state into Markdown. The issue body becomes the release notes.

1. Create a release branch such as `release/prepare-v0-2-0-beta-1` from current `main`, linked to
   that release issue. Branches follow the usual kebab-case policy; tags keep exact SemVer. Install
   the release tools with `just release setup`, inspect `just release version VERSION`, then apply
   it with `just release version VERSION --apply`. This helper updates the core product only; the
   FFI version is deliberately excluded. Writer keeps its own preview version: when a release ships
   Writer changes, add `--writer` with Writer's next version in the same PR. Review the manifest,
   lockfile, installer and AppStream changes and update `CHANGELOG.md`. Commit with `[REC-N]
   release: prepare VERSION` and use the usual protected PR workflow with `Refs #N`, keeping the
   release issue open until publication succeeds. None of the helpers commit, tag, push or publish.
2. After the approved merge, resolve the full commit SHA. Dispatch **Release candidate** from
   `main`, supplying that exact `commit`, prepared `version` and `api_baseline`. For a patch use the
   latest signed stable tag in its series. For a breaking minor, supply the accepted revision and
   `migration_issue`. In the maintainer's release issue, include a line reading `API baseline for
   VERSION: FULL_SHA` and a `## Migration` section with upgrade instructions. The receipt retains
   comparisons against both the previous release and the approved baseline. Before the first product
   release only, `initial` records the absence of a baseline.

   Run `just release api BASELINE` locally to compare all eight supported libraries on default
   features, config without host support and adapter with TypeScript. Engine adapters, FFI/ABI,
   persisted formats and other feature combinations still need consumer evidence. The workflow runs
   complete correctness, performance/session and distribution checks, exercises the archived CLI/LSP
   binaries, and collects Writer installers. Wait for it to succeed and inspect the receipt and
   artifacts. Branch rehearsals are supported but cannot be published. Candidates expire after 30
   days; if one expires, rerun the candidate workflow rather than rebuilding during publication.
3. Once release publication is authorised, create and verify one annotated signed product tag: `git
   tag -s vVERSION COMMIT -m 'Recite VERSION'`, `git verify-tag vVERSION`, then `git push origin
   refs/tags/vVERSION`. The signing key must be registered with GitHub so its tag API reports a
   verified signature. Never force-update or recycle a version tag.
4. Dispatch **Publish verified release** from `main` with the successful candidate run, the same
   version and commit, and the release issue. The GitHub `release` environment allows only `main`
   and requires maintainer approval; it holds `CARGO_REGISTRY_TOKEN`, `HOMEBREW_TAP_SSH_KEY` (a
   write deploy key for `plethu/homebrew-tap`) and `WINGET_TOKEN` (a `public_repo` token for the
   `plethu/winget-pkgs` fork). Publication checks workflow origin, tag identity and all hashes,
   stages a draft with the verified artifacts, and publishes it without rebuilding anything. Beta
   and RC versions are GitHub prereleases. For the newest stable release, publication updates the
   Homebrew formula in `plethu/homebrew-tap` and deploys the documentation site from the tag. Leave
   **winget** unchecked to skip submission. If selected for a stable release,
   `scripts/release/winget.sh` opens one winget-pkgs pull request per package. The first winget
   submission needs the maintainer to accept Microsoft's CLA on the pull request. Ticking **crates**
   publishes every publishable workspace crate last, in dependency order, waiting out crates.io's
   new-crate rate limit; the workflow refuses to publish crates for a prerelease. A failed run can
   be dispatched again with the same inputs: it reuses its unpublished draft, never touches a
   release that is already public, and skips both package-manager updates that already happened and
   crate versions crates.io already has.
5. Verify the published assets and notes, close the release issue and reconcile its milestone. If
   publication fails, read the failed step before dispatching again. Never delete or edit a public
   release, and never re-upload different bytes under an existing crate version. Promoting an RC to
   stable still requires a stable-version preparation PR and a fresh candidate, even when the code
   matches the last RC.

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
