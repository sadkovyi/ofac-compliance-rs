//! Offline threshold evaluation against labeled synthetic query/entity pairs.
use std::{
    collections::BTreeSet,
    time::{Duration, UNIX_EPOCH},
};

use ofac_compliance::{FreshnessPolicy, List, NameOptions, Result, Screener, Snapshot};

type SourceId = (List, &'static str);
const JOSE: SourceId = (List::Sdn, "100");
const COMMODITIES: SourceId = (List::Sdn, "200");
const AMINA: SourceId = (List::Sdn, "400");
// Two primary names and one alias share this spelling across the publications.
const TRADING: &[SourceId] = &[COMMODITIES, (List::Sdn, "300"), (List::Consolidated, "100")];

// Each expected set is exhaustive for this fixture. Empty sets identify
// deliberately unrelated subjects, including some with very similar names.
const CASES: &[(&str, &[SourceId])] = &[
    ("José Example", &[JOSE]),
    ("Jose Example", &[JOSE]),
    ("Example José", &[JOSE]),
    ("Jsoe Example", &[JOSE]),
    ("Хосе Пример", &[JOSE]),
    ("Khose Primer", &[JOSE]),
    ("El Ejemplo", &[JOSE]),
    ("Amina Example", &[AMINA]),
    ("A. Example", &[AMINA]),
    ("أمينة مثال", &[AMINA]),
    ("أمينة مِثال", &[AMINA]),
    ("Aminah Exampel", &[AMINA]),
    ("示例贸易", &[(List::Sdn, "300")]),
    ("Example Commodities", &[COMMODITIES]),
    ("EXAMPLE TRADING, LTD.", TRADING),
    ("Exampel Trading Ltd", TRADING),
    ("Ex Trading", TRADING),
    ("Ltd Example Trading", TRADING),
    ("Example Trading LLC", &[]),
    ("Josie Example", &[]),
    ("Amina Sample", &[]),
    ("Example Comedies", &[]),
    ("Marigold River Studio", &[]),
];

#[test]
fn fuzzy_threshold_sweep() -> Result<()> {
    let snapshots = [
        Snapshot::from_xml(List::Sdn, include_bytes!("fixtures/sdn.xml"), UNIX_EPOCH)?,
        Snapshot::from_xml(
            List::Consolidated,
            include_bytes!("fixtures/consolidated.xml"),
            UNIX_EPOCH,
        )?,
    ];
    let screener = Screener::new(
        snapshots,
        &[List::Sdn, List::Consolidated],
        FreshnessPolicy::RequireFresh(Duration::ZERO),
    )?;
    let source_ids: BTreeSet<_> = screener
        .snapshots()
        .iter()
        .flat_map(|snapshot| {
            snapshot
                .entries()
                .iter()
                .map(|entry| (snapshot.metadata().list, entry.uid.as_str()))
        })
        .collect();
    for &(query, expected) in CASES {
        for id in expected {
            assert!(
                source_ids.contains(id),
                "unknown source ID {id:?} for {query}"
            );
        }
    }

    let expected_count: usize = CASES.iter().map(|(_, expected)| expected.len()).sum();
    println!(
        "{} queries, {expected_count} expected query/entity pairs",
        CASES.len()
    );
    println!("threshold   found   missed   extra   recall   precision   extra/query");
    // Integer baselines make changes to candidate recall and review volume
    // visible in ordinary offline CI, independent of percentage rounding.
    for (threshold, expected_missed, expected_extra) in [
        (0.80, 1, 17),
        (0.85, 5, 11),
        (0.90, 5, 7),
        (0.95, 5, 4),
        (0.99, 12, 0),
        (1.00, 12, 0),
    ] {
        let options = NameOptions::fuzzy(threshold)?;
        let mut found = 0;
        let mut returned = 0;
        for &(query, expected) in CASES {
            let report = screener.screen_name_at(query, options, UNIX_EPOCH)?;
            found += report
                .candidates
                .iter()
                .filter(|candidate| {
                    expected.contains(&(candidate.list, candidate.entry.uid.as_str()))
                })
                .count();
            returned += report.candidates.len();
        }
        let missed = expected_count - found;
        let extra = returned - found;
        let recall = 100.0 * found as f64 / expected_count as f64;
        let precision = 100.0 * found as f64 / returned as f64;
        let extra_per_query = extra as f64 / CASES.len() as f64;
        println!(
            "{threshold:>9.2} {found:>7} {missed:>8} {extra:>7} {recall:>7.1}% {precision:>10.1}% {extra_per_query:>13.2}"
        );
        assert_eq!(
            (missed, extra),
            (expected_missed, expected_extra),
            "threshold {threshold}"
        );
    }
    Ok(())
}
