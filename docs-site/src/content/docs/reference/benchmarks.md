---
title: Benchmarks
description: Project sizes, benchmarks, instruction and heap comparisons, and Writer's large-project probe.
---

Recite measures performance three ways: Criterion benchmarks in `crates/recite-benchmarks`,
instruction and heap counts compared with each change's base, and probes that drive Writer's real
window on a large generated project.

## Project sizes

`recite-fixturegen` generates the scale profiles from `fixtures/synthetic/profiles.toml`. Authored
fixture packs such as `realistic:v1-pack` sit beside them.

| Profile  | Blocks | Lines  | Choices | Words     | Files |
| -------- | ------ | ------ | ------- | --------- | ----- |
| `tiny`   | 10     | 100    | 20      | 1,000     | 2     |
| `small`  | 100    | 1,000  | 200     | 10,000    | 4     |
| `medium` | 1,000  | 10,000 | 2,000   | 100,000   | 10    |
| `large`  | 5,000  | 50,000 | 10,000  | 500,000   | 20    |
| `epic`   | 10,000 | 80,000 | 20,000  | 1,000,000 | 40    |

## Targets and scales

| Target (`--bench`) | Default `RECITE_BENCH_SCALES` | What it measures                                     | CI gate                                              |
| ------------------ | ----------------------------- | ---------------------------------------------------- | ---------------------------------------------------- |
| `compiler`         | `tiny,small`                  | Parsing, validation, and `.recitec` compilation      | Smoke build/run (`just perf smoke`)                  |
| `runtime`          | `tiny,small`                  | Headless deterministic traversal and restore         | Smoke build/run (`just perf smoke`)                  |
| `preview`          | `tiny,realistic:v1-pack`      | Preview traversal on generated and authored projects | Smoke build/run (`just perf smoke`)                  |
| `lsp`              | `tiny,small`                  | Interactive editing, diagnostics, and completions    | Paired before/after comparison (`just perf compare`) |

## Smoke and paired LSP comparison

Verify all benchmark targets compile and run quickly on the `tiny` fixture without recording
baselines:

```bash
just perf smoke
```

Run the paired LSP comparison against a base commit on the same machine (outputs and raw samples are
written under `target/lsp-performance/`):

```bash
just perf setup
just perf compare BASE_COMMIT
```

## Full Criterion suites

Run every target at its default scale, or choose larger profiles and realistic packs explicitly via
`RECITE_BENCH_SCALES`:

```bash
cargo bench -p recite-benchmarks
RECITE_BENCH_SCALES=medium cargo bench -p recite-benchmarks
RECITE_BENCH_SCALES=large,epic cargo bench -p recite-benchmarks -- --sample-size 10
RECITE_BENCH_SCALES=tiny,realistic:v1-pack cargo bench -p recite-benchmarks
```

Pass `--bench compiler`, `--bench runtime`, `--bench preview`, or `--bench lsp` to isolate one
target.

## Instruction and heap comparison

Pull requests that change Rust code run fixed workloads under Valgrind and compare instructions and
heap use with their base, so the result doesn't depend on the runner. The workloads cover compiling,
the language server, imports, rendering bound text, adapter sessions and Writer's script view, on
the `small` profile and `realistic:v1-pack`. Scheduled and release runs add `medium`. To run the
comparison locally:

```bash
just perf setup --regression
just perf regression BASE_COMMIT
```

## Writer on a large project

`just writer probe OUTPUT large-project` builds an optimised Writer, generates the `large` profile
and drives Writer's real window. It times opening the project, switching scenes, searching and
typing, and records memory after opening and across repeated edits. Each timer stops when the result
reaches the accessibility tree, so it includes what a screen reader user waits for.

The probe runs on every release candidate and on scheduled CI, and fails if a measurement exceeds
its budget in `tests/writer-native/large_budgets.py`. The `frame-timing` probe times typing and
moving between beats on pull requests that change Writer, where a miss is a warning; on main and
release runs it fails the check.

## Regression review

Outside the paired LSP gate, compare timings and allocations on the same hardware and profile before
treating a shift as a regression. Watch for superlinear scaling and unexplained allocation growth on
representative fixtures, not just raw wall time.
