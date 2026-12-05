//! Explicitly opted-in network smoke test; excluded from ordinary test runs.
#![cfg(feature = "http")]

use ofac_compliance::{
    List,
    http::{HttpClient, HttpOptions},
};

#[test]
#[ignore = "downloads live OFAC publications; run explicitly with network access"]
fn refreshes_sdn() {
    check_publication(List::Sdn);
}

#[test]
#[ignore = "downloads live OFAC publications; run explicitly with network access"]
fn refreshes_consolidated() {
    check_publication(List::Consolidated);
}

fn check_publication(list: List) {
    let client = HttpClient::new(HttpOptions::default()).unwrap();
    let snapshot = client.refresh(list, None).unwrap();
    assert!(!snapshot.entries().is_empty());
    assert_eq!(snapshot.metadata().source_url.as_deref(), Some(list.url()));
    let refreshed = client.refresh(list, Some(&snapshot)).unwrap();
    assert!(!refreshed.entries().is_empty());
}
