# OFAC sanctions screening for Rust

`ofac-compliance` screens names and identifiers against the U.S. Treasury’s Specially Designated
Nationals (SDN) and consolidated non-SDN lists. Load the standard XML exports once and share the
resulting index across requests or batch jobs. Queries run in memory. Each candidate identifies the
OFAC record and the name, alias, or identifier that matched.

[API reference](https://docs.rs/ofac-compliance/latest/ofac_compliance/) · [Data coverage](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/docs/data-sources.md) · [Benchmarks](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/docs/performance.md)

## See a screening result

From a checkout, run `cargo run --example screen`. The example screens the misspelled name
`Exampel Trading Ltd` against a synthetic SDN snapshot and prints these two candidates.

```text
sdn:200  Example Trading Ltd  score=0.9895  JaroWinkler
sdn:300  Example Trading Ltd  score=0.9895  JaroWinkler
```

For `sdn:200`, “Example Trading Ltd” is the primary name. For `sdn:300`, it is an alias. The source
IDs let a reviewer distinguish the two records despite their identical scores. Each report also
identifies the snapshot, its age, and the matching policy.
[Runnable example](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/examples/screen.rs)

## Use the crate

Install with `cargo add ofac-compliance@0.1` (Rust 1.89 or later). Pass your XML bytes and their
acquisition time to `Snapshot::from_xml`, then build a `Screener` for the lists you require. This
example requires both publications and checks their age on every query.

```rust
use ofac_compliance::{FreshnessPolicy, List, NameOptions, Result, Screener, Snapshot};
use std::time::Duration;

fn screen_batch(sdn: Snapshot, consolidated: Snapshot, names: &[&str]) -> Result<()> {
    let policy = FreshnessPolicy::RequireFresh(Duration::from_secs(24 * 60 * 60));
    let screener = Screener::new(
        [sdn, consolidated],
        &[List::Sdn, List::Consolidated],
        policy,
    )?;

    for name in names {
        let report = screener.screen_name(name, NameOptions::exact())?;
        for candidate in &report.candidates {
            println!(
                "{}:{} {:?}",
                candidate.list, candidate.entry.uid, candidate.evidence
            );
        }
    }
    Ok(())
}
```

### Matching behavior

| Lookup | Behavior |
| --- | --- |
| Exact name | Compares normalized primary names and aliases. Uses Unicode NFKC and lowercase, collapses punctuation and whitespace, and preserves diacritics and scripts. |
| Fuzzy name | Scores each eligible name with Jaro–Winkler and compares sorted tokens by default. Choose a threshold in `(0, 1]` using labeled examples. The score measures string similarity. |
| Identifier | Trims outer whitespace and preserves case and punctuation. An optional type filter distinguishes identifiers such as passports and registration numbers. |

Queries must contain searchable characters and fit within 4 KiB. Name searches include weak aliases
by default. Each entity appears once with its best match. Ties within an entity favor the primary
name, then alias order. Results sort by descending score, list, and entity ID. A result limit caps
the returned rows while `total_candidates` retains the full count.

Compare missed matches and extra review candidates at six thresholds in the
[labeled fuzzy matching evaluation](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/docs/performance.md#fuzzy-matching-quality).

A candidate is a lead for review. A search with zero candidates means the supplied query had no
qualifying matches under the recorded policy and list versions. Ownership analysis under OFAC’s 50
Percent Rule and transaction-specific legal decisions are outside the crate’s scope.

## Keeping lists current

`Screener` rejects missing required lists. `RequireFresh` rejects expired snapshots even for queries
with zero candidates. Applications that choose `AllowStale` receive the age and stale status of each
publication.

**Live refresh on `main` (unreleased).** `LiveScreener::current()` pins one set of publications for
a request or batch. A refresh replaces the active set only after every list passes validation. If
one list fails, the previous set keeps its original validation times and freshness policy.
Successful revalidation of identical content reuses the indexes.

The default build runs offline. Cargo features add acquisition, persistence, and serialization
independently of the screening API.

| Cargo feature | Capability |
| --- | --- |
| `http` | Blocking HTTPS downloads with timeouts, bounded retries, and conditional requests. An HTTP 304 updates the validation time and preserves the original retrieval time. |
| `cache` | Atomic, integrity-checked local storage for source XML and metadata. Screening queries and results stay out of the cache. Enables `serde`. |
| `serde` | Serialization of source records, matching policies, and screening reports. |

The [refresh example](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/examples/refresh.rs)
shows conditional acquisition and disk caching for both publications.

## Performance

Exact lookups use hash indexes. Fuzzy lookups scan every eligible name. On a synthetic dataset of
50,000 entities and 150,000 names, a batch of 256 exact-name queries took **167 µs** and one fuzzy
query took **53.7 ms** (medians, Ryzen 7 9800X3D, Rust 1.89, release build).
[Benchmark configuration and reproduction instructions](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/docs/performance.md#refreshing-a-running-screener)

## Project information

Dual-licensed under
[Apache-2.0](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/LICENSE-APACHE) or
[MIT](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/LICENSE-MIT).
[Contributing](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/CONTRIBUTING.md) · [Security policy](https://github.com/sadkovyi/ofac-compliance-rs/blob/main/SECURITY.md)
