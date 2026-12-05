# Changelog

## 0.2.0 — 2026-12-05

- Add `LiveScreener` for atomic in-process refresh of all active lists. Readers
  can pin a snapshot across a batch, and revalidation can reuse its indexes.
- Update the HTTP client to ureq 3 and the XML parser to roxmltree 0.21.
  Callers that name the parser error carried by `ofac_compliance::Error::Xml`
  should use `roxmltree::Error` from 0.21.
- Reject deeply nested XML without overflowing the parser stack.
- Add a labeled fuzzy matching evaluation with candidate counts at six thresholds.

## 0.1.0 — 2026-11-24

- Parse standard SDN and consolidated non-SDN XML with bounded resource use.
- Preserve entity IDs, aliases, identifying fields, program tags, and source bytes.
- Screen primary names and aliases with exact or explicit-threshold fuzzy matching.
- Look up identifiers without changing case or punctuation.
- Report matching evidence, coverage, content identity, freshness, and truncation.
- Add optional conditional HTTPS acquisition, disk caching, and Serde support.

The published crate was built from commit `398a323`. The later GitHub tag
`v1.0.0` identifies a source snapshot with dependency updates.
[Published crate](https://docs.rs/crate/ofac-compliance/0.1.0) · [Historical tag notes](https://github.com/sadkovyi/ofac-compliance-rs/releases/tag/v1.0.0)
