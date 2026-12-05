# Measuring performance

Run the stable-Rust benchmark harness in release mode:

```sh
cargo bench --bench screening
OFAC_BENCH_ENTRIES=50000 cargo bench --bench screening
```

The default dataset contains 10,000 synthetic entities, each with a primary name,
two aliases, and one identifier. The harness reports input bytes and median,
minimum, and maximum time per operation across five samples. It separates XML
parsing, index construction, exact-name lookup, identifier lookup, a batch of up
to 256 exact queries, and fuzzy-name lookup. Query strings are prepared before
timing. Fuzzy matching uses threshold 0.92, token-order comparison, and a limit of
ten returned entities; it still evaluates every name and reports the full count.

The synthetic dataset is deliberately reproducible. It does not approximate the
distribution of real names or establish real-world recall, precision, or latency.
Use representative permitted data and a labeled query set before choosing a
threshold or introducing a candidate-selection optimization.

Exact lookups use hash indexes over normalized names or original identifiers.
Their work scales with query length and the number of matching records. Fuzzy
search scans every primary name and included alias; no heuristic candidate
filter can silently remove a qualifying match. Its cost scales with the number
and length of names. Snapshot parsing and index construction happen outside the
screening path. A `Screener` can be shared between threads without locks.

For a benchmark report, record compiler version, target, CPU, enabled features,
entity/name counts, input bytes, and query policy. Measure resident memory
separately with an OS profiler; retained XML, parsed records, and indexes all
contribute. On Linux, an installed GNU `time` can report peak RSS for the built
benchmark executable. Do not include Cargo's compilation memory in that number.

## Initial measurement

Measured on Linux x86-64, AMD Ryzen 7 9800X3D, Rust 1.89.0, release profile,
with no optional features. Dataset: 10,000 entries, 30,000 names, 3,188,982 XML
bytes. Medians of five samples on 2026-11-23:

| Operation | Median |
| --- | ---: |
| Parse XML and compute digest | 44.29 ms |
| Build indexes from a parsed snapshot | 23.48 ms |
| Exact name lookup | 625 ns |
| Exact identifier lookup | 81 ns |
| Batch of 256 exact names | 169.00 µs |
| Fuzzy name lookup | 10.31 ms |

Whole-process peak RSS was 78,700 KiB (76.9 MiB), measured by launching the built
benchmark directly and reading `getrusage(RUSAGE_CHILDREN)`. This includes the
retained dataset, an existing screener, and temporary parse/index allocations;
it is not a steady-state per-screener memory estimate.

The measurement used local source overrides for roxmltree 0.20.0,
unicode-normalization 0.1.26, and tinyvec 1.13.3 because registry access was
unavailable. Matching used strsim 0.11.1. No HTTP or TLS code participates in
these workloads. Reproduce the measurements with the resolved dependency graph
before using them for capacity planning. Record before/after results with a
change when performance is its motivation.

## Refreshing a running screener

Measured on the same CPU and target with Rust 1.89.0, release profile,
roxmltree 0.20.0, and no optional features. The 10,000-entry dataset
contains 30,000 names in 3,188,982 XML bytes. The 50,000-entry dataset contains
150,000 names in 15,988,982 bytes. Times are medians of five samples.

| Operation | 10k entries before | 10k with live refresh support | 50k with live refresh support |
| --- | ---: | ---: | ---: |
| Parse XML and compute digest | 46.25 ms | 46.78 ms | 247.50 ms |
| Build indexes from a parsed snapshot | 23.40 ms | 23.92 ms | 128.27 ms |
| Batch of 256 exact names | 171.68 µs | 172.06 µs | 166.72 µs |
| Fuzzy name lookup | 10.40 ms | 10.28 ms | 53.74 ms |
| Pin the current screener | — | 16 ns | 16 ns |
| Publish an unchanged snapshot with shared indexes | — | 120 ns | 120 ns |

The last two workloads are single-threaded. The refresh loader clones the
existing validated snapshot to isolate the cost of publication. An HTTP 304
refresh also incurs network time. A content change incurs index construction,
and readers that hold older handles can extend the lifetime of previous indexes.
Whole-process peak RSS at 10k entries was 75.7 MiB before and 74.9 MiB after.
At 50k entries it was 360.4 MiB. Peak memory during a refresh depends on how
many older snapshots readers still hold.

## Fuzzy matching quality

Run the labeled evaluation offline from a checkout with dependencies installed.

```sh
cargo test --offline --test matching_quality -- --nocapture
```

The evaluation uses the two synthetic XML fixtures and 23 labeled queries. Eighteen
queries represent fixture entities, including aliases, misspellings, partial names,
reordered tokens, and multiple scripts. Five represent unrelated subjects, including
lookalikes. Each label identifies a record by publication and entity ID. A name shared
by three records can therefore contribute three expected candidates to one query.
There are 26 expected query/entity pairs across five distinct source records.

The table uses Jaro–Winkler with token-order comparison and weak aliases enabled,
and includes every qualifying entity. **Missed** counts expected pairs absent from the
results. **Extra** counts returned pairs absent from the labels. Recall is the share of
expected pairs found, and precision is the share of returned pairs expected.

| Threshold | Found | Missed | Extra | Recall | Precision | Extra candidates per query |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.80 | 25 | 1 | 17 | 96.2% | 59.5% | 0.74 |
| 0.85 | 21 | 5 | 11 | 80.8% | 65.6% | 0.48 |
| 0.90 | 21 | 5 | 7 | 80.8% | 75.0% | 0.30 |
| 0.95 | 21 | 5 | 4 | 80.8% | 84.0% | 0.17 |
| 0.99 | 14 | 12 | 0 | 53.8% | 100.0% | 0.00 |
| 1.00 | 14 | 12 | 0 | 53.8% | 100.0% | 0.00 |

These counts track regressions on a small, fixed corpus. For a production threshold,
repeat the evaluation with representative, independently labeled queries and list data.
