# Profiling and optimisation

Performance work must justify its maintenance cost. A roughly 5% slowdown can be acceptable for a
substantial simplification; compare the workloads affected by the change and preserve semantics. The
paired LSP and workflow gates have blocking regression budgets; other local measurements are
investigation evidence until [#109](https://github.com/plethu/recite/issues/109) establishes release
baselines.

## Choose the measurement

Use `mise exec -- just perf …` without shell activation. Build before collecting timings and keep
other builds and tests out of the sampling window.

| Question                                       | Command                                                                   |
| ---------------------------------------------- | ------------------------------------------------------------------------- |
| Compiler phase, validation or encoding         | `just perf bench compiler tiny,small FILTER`                              |
| Direct runtime traversal or localisation       | `just perf bench runtime tiny,small FILTER`                               |
| Preview traversal, snapshots or retained trace | `just perf bench preview tiny,small FILTER`                               |
| In-process LSP analysis                        | `just perf bench lsp large,realistic:v1-pack FILTER`                      |
| Running LSP, protocol and scheduling           | `just perf compare BASE_COMMIT`                                           |
| Growing adapter history and preview replay     | `just perf bench sessions tiny FILTER`                                    |
| Adapter choices across source-file counts      | `just perf bench sessions tiny sessions/adapter_source_files/400`         |
| Real C ABI traversal, callbacks and encoding   | `just perf ffi FILTER`                                                    |
| Warm adapter and preview allocations           | `just perf allocations`                                                   |
| Warm C ABI allocations                         | `just perf allocations ffi`                                               |
| Full compiler allocation churn                 | `cargo run --release -p recite-benchmarks --example compiler_allocations` |
| Build/watch refresh under fixture pressure     | `just stress watch`                                                       |
| Execution smoke, without performance claims    | `just perf smoke`                                                         |
| Paired Linux instruction and heap regressions  | `just perf regression BASE_COMMIT pr target/workflow-performance`         |

Criterion filters match group names; `cargo bench -- --list` lists a target's cases. Each benchmark
target owns its workload shape and what its timing excludes; read it before interpreting a result.

Writer workloads run through the [Writer recipes](../apps/writer/justfile):

```sh
mise exec -- just writer bench project --passages 100000 --linked --output target/writer-linked.json
mise exec -- just writer bench project --passages 10000 --per-document 10000 --output target/writer-single-scene.json
mise exec -- just writer bench sessions 200000 100
mise exec -- just writer bench map
mise exec -- just writer bench catalogue 100000 20
mise exec -- just writer profile heap 10000 target/writer-heap
```

`just writer probe target/writer-native/frame-timing.json frame-timing` and `just writer probe
target/writer-native/large-project.json large-project` reproduce the Writer lane's native timing
gates on an owned compositor. The probes present through softbuffer, rasterising with Vello CPU, as
Writer does on CI runners without a GPU; pass `wgpu` as a third argument to present through wgpu
instead.

## Bounded regression checks

Install Valgrind and run `just perf setup --regression`, then `just perf regression BASE pr OUTPUT`
with a fresh output directory (`full`, `writer` or `authoring` select other case sets). The base and
candidate are measured with the same current harness; limits live in
[`budget.rs`](../tools/recite-perf/benches/support/budget.rs). Missing paired measurements fail. A
change that costs more on purpose raises its limit in the same pull request.

## Investigation and acceptance

Reproduce the symptom, name the suspected cause, measure it, change the owning code, and repeat the
same measurement. Measure a realistic authored fixture and a stress fixture, and collect timings,
CPU stacks and allocation evidence before choosing a fix. Fix the simplest attributed cause first;
any new cache or representation needs a measured benefit. Verify output parity, IDs, ordering,
snapshots and failure recovery, then remeasure the final implementation. Record conclusions and
reopening triggers in the PR or the existing decision record.

Criterion smoke (`--test`) only checks that the benchmarks run. Compare identical toolchains,
features and profiles, and record machine and load conditions. Local results do not establish
release trends.

## Attribute CPU and heap costs

Build a focused executable first:

```sh
cargo bench --locked -p recite-benchmarks --bench sessions --no-run
```

Use the executable path Cargo prints, including its hash:

```sh
perf record --call-graph dwarf -- BENCH_BINARY --bench FILTER --profile-time 15
perf report
heaptrack BENCH_BINARY --bench FILTER --profile-time 15
valgrind --tool=massif BENCH_BINARY --bench FILTER --profile-time 15
```

Save captures under `target/`. Profile mode still runs fixture setup: inspect stacks to separate
preparation from the measured operation.
