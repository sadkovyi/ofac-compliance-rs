//! Publication guarantees for an in-process live screener.
use std::{
    sync::{Arc, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ofac_compliance::{
    Error, FreshnessPolicy, List, LiveScreener, NameOptions, Screener, Snapshot,
};

const LISTS: [List; 2] = [List::Sdn, List::Consolidated];
const SDN: &[u8] = include_bytes!("fixtures/sdn.xml");
const CONSOLIDATED: &[u8] = include_bytes!("fixtures/consolidated.xml");
const UPDATED: &[u8] = b"<sdnList><sdnEntry><uid>1</uid><lastName>Revised Company</lastName><sdnType>Entity</sdnType></sdnEntry></sdnList>";
const DAY: Duration = Duration::from_secs(86_400);

fn initial(policy: FreshnessPolicy) -> Screener {
    let snapshots = [
        Snapshot::from_xml(List::Sdn, SDN, UNIX_EPOCH + DAY).unwrap(),
        Snapshot::from_xml(List::Consolidated, CONSOLIDATED, UNIX_EPOCH + DAY).unwrap(),
    ];
    Screener::new(snapshots, &LISTS, policy).unwrap()
}

#[test]
fn readers_pin_complete_generations_while_lists_are_being_replaced() {
    let live = LiveScreener::new(initial(FreshnessPolicy::RequireFresh(Duration::MAX))).unwrap();
    let (ready, loading) = mpsc::channel();
    let (resume, waiting) = mpsc::channel();
    std::thread::scope(|scope| {
        let live_ref = &live;
        let writer = scope.spawn(move || {
            live_ref.refresh(|old| {
                if old.metadata().list == List::Consolidated {
                    ready.send(()).unwrap();
                    waiting.recv_timeout(Duration::from_secs(10)).unwrap();
                }
                Snapshot::from_xml(old.metadata().list, UPDATED, UNIX_EPOCH + DAY * 2)
            })
        });
        loading.recv_timeout(Duration::from_secs(10)).unwrap();
        let pinned = live.current();
        let old_report = pinned
            .screen_name("Example Trading Ltd", NameOptions::exact())
            .unwrap();
        assert_eq!(old_report.total_candidates, 3);
        assert!(matches!(
            live.refresh(|_| panic!("overlapping refresh reached the loader")),
            Err(Error::RefreshInProgress)
        ));
        resume.send(()).unwrap();
        let next = writer.join().unwrap().unwrap();
        assert!(Arc::ptr_eq(&next, &live.current()));
        let new_report = next
            .screen_name("Revised Company", NameOptions::exact())
            .unwrap();
        assert_ne!(old_report.snapshot_id, new_report.snapshot_id);
        assert_eq!(new_report.total_candidates, 2);
        assert_eq!(
            new_report
                .candidates
                .iter()
                .map(|c| c.list)
                .collect::<Vec<_>>(),
            LISTS
        );
        assert_eq!(
            pinned
                .screen_name("Revised Company", NameOptions::exact())
                .unwrap()
                .total_candidates,
            0
        );
        assert_eq!(
            next.lookup_identifier("AB-001", None)
                .unwrap()
                .total_candidates,
            0
        );
    });
}

#[test]
fn failed_second_list_preserves_every_list_and_its_age() {
    let live = LiveScreener::new(initial(FreshnessPolicy::AllowStale(DAY))).unwrap();
    let pinned = live.current();
    let at = UNIX_EPOCH + DAY * 3;
    let result = live.refresh(|old| {
        let bytes = if old.metadata().list == List::Sdn {
            UPDATED
        } else {
            b"<broken"
        };
        Snapshot::from_xml(old.metadata().list, bytes, at)
    });
    assert!(result.is_err());
    assert!(Arc::ptr_eq(&pinned, &live.current()));
    let report = pinned
        .screen_name_at("missing", NameOptions::exact(), at)
        .unwrap();
    assert!(
        report
            .sources
            .iter()
            .all(|s| s.freshness.stale && s.freshness.age == DAY * 2)
    );

    let next = live
        .refresh(|old| Snapshot::from_xml(old.metadata().list, old.source_bytes(), at))
        .unwrap();
    assert_eq!(next.snapshot_id(), pinned.snapshot_id());
    let refreshed = next
        .screen_name_at("missing", NameOptions::exact(), at)
        .unwrap();
    assert!(refreshed.sources.iter().all(|s| s.freshness.age.is_zero()));
}

#[test]
fn changing_only_the_first_list_updates_name_and_identifier_indexes() {
    let live = LiveScreener::new(initial(FreshnessPolicy::RequireFresh(Duration::MAX))).unwrap();
    let next = live
        .refresh(|old| match old.metadata().list {
            List::Sdn => Snapshot::from_xml(List::Sdn, UPDATED, UNIX_EPOCH + DAY * 2),
            _ => Ok(old.clone()),
        })
        .unwrap();
    let revised = next
        .screen_name("Revised Company", NameOptions::exact())
        .unwrap();
    assert_eq!(revised.total_candidates, 1);
    assert_eq!(revised.candidates[0].list, List::Sdn);
    let retained = next.lookup_identifier("AB-001", None).unwrap();
    assert_eq!(retained.total_candidates, 1);
    assert_eq!(retained.candidates[0].list, List::Consolidated);
}

#[test]
fn rejects_ineligible_initial_or_replacement_sources() {
    assert!(matches!(
        LiveScreener::new(initial(FreshnessPolicy::RequireFresh(DAY))),
        Err(Error::StaleSnapshot { .. })
    ));
    let live = LiveScreener::new(initial(FreshnessPolicy::RequireFresh(Duration::MAX))).unwrap();
    let pinned = live.current();
    assert!(matches!(
        live.refresh(|_| Snapshot::from_xml(List::Consolidated, CONSOLIDATED, UNIX_EPOCH + DAY)),
        Err(Error::UnexpectedList {
            expected: List::Sdn,
            received: List::Consolidated
        })
    ));
    assert!(matches!(
        live.refresh(|old| Snapshot::from_xml(old.metadata().list, UPDATED, UNIX_EPOCH)),
        Err(Error::OlderValidation(List::Sdn))
    ));
    assert!(matches!(
        live.refresh(|old| Snapshot::from_xml(
            old.metadata().list,
            UPDATED,
            SystemTime::now() + DAY
        )),
        Err(Error::ClockSkew(List::Sdn))
    ));
    assert!(Arc::ptr_eq(&pinned, &live.current()));
}
