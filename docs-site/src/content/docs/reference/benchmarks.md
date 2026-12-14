---
title: Benchmarks
description: Why Recite stays fast on modest hardware, and what checks that before every release.
---

Everyone deserves to tell and read stories on whatever hardware they have. I'd run Recite on a Nokia
brick if I could, and getting it onto a
[Game Boy Advance](https://github.com/plethu/recite/issues/617) is on the list. A writer shouldn't
need a new computer to open a long script, and a player shouldn't lose frame time to dialogue, so
Recite is measured on every change that could slow it down.

## What gets checked

- **Writer stays quick on long scripts:** every release candidate opens a 50,000-line project and
  fails if opening, searching or typing gets slow, including for someone using a screen reader.
- **Nothing gets slower unnoticed:** a pull request that makes compiling, editing or playing
  dialogue measurably slower or hungrier fails its checks before it can merge.
- **Speed at every size:** the compiler, runtime and language server are benchmarked on generated
  projects from a short scene up to a million-word script.

## Running them yourself

Clone the [repository](https://github.com/plethu/recite) and run `just` in it to list the benchmark
and probe commands. The
[profiling and optimisation guide](https://github.com/plethu/recite/blob/main/docs/profiling-and-optimisation.md)
explains how to investigate a slowdown, and the
[benchmarks](https://github.com/plethu/recite/tree/main/crates/recite-benchmarks) and
[regression workloads](https://github.com/plethu/recite/tree/main/tools/recite-perf) hold the
details.
