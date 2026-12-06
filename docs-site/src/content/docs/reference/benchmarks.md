---
title: Benchmarks
description: Commands and target matrix for Recite compiler, runtime, preview, and LSP benchmarks.
---

Recite benchmarks live in `crates/recite-benchmarks` and use Criterion over generated scale profiles
and realistic fixture packs.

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

## Regression review

Outside the paired LSP gate, compare timings and allocations on the same hardware and profile before
treating a shift as a regression. Watch for superlinear scaling and unexplained allocation growth on
representative fixtures, not just raw wall time.
