# Xi Trader identity and compatibility boundaries

Status: implementation in progress; executable validation pending.

Xi Trader is an independent derivative. Original copyright, license and provenance
remain intact. No existing Xi Trader release or production catalog is assumed.

## New Xi-owned formats

- Canonical backtest result schema: `xi-backtest-result/v1`. Its digest covers
  the serialized bytes and therefore changes with the schema identifier.
- Catalog bookkeeping columns use the `_xi_` prefix.
- Feather staging metadata uses `xi_metadata_id` and `xi_metadata_json`.
- Stream run manifest: `_xi_run_manifest.json`.
- Promotion manifest and markers: `_xi_promotions.json` and `_xi_promotions/`.
- Promotion row index: `xi_promotion_row_index`.
- Feather refusal lock: `_xi_feather_refusal.lock`.
- Feather identity prefix: `xi-feather:`.
- Consolidation state prefix: `xi-consolidation/`.
- Built-in analysis themes: `xi` and `xi_dark`.

Use fresh Xi-owned catalogs and streaming destinations. Do not resume an
in-flight promotion or consolidation created under the upstream format.
Older persisted backtest results and catalog bookkeeping are not guaranteed
to be readable by the new format. No in-place data migration is implemented.

## Retained compatibility

Historical fixture paths, immutable fixture bytes, and the pinned historical
fixture generator remain upstream evidence. Legacy Arrow recognition APIs may
refer explicitly to the upstream format they recognize. The Architect AX
trade-ID hash domain remains unchanged to preserve deterministic identities.
Venue-specific protocol identifiers and registered partner tags must not be
renamed without evidence that the venue supports the new value.

## Acceptance before M0 completion

Check all readers, writers, Python bindings, tests, examples and documentation
for consistent names. Validate catalog write/read, stream recovery, promotion,
consolidation, historical fixture import and deterministic backtest results.
Do not treat edited expected values as passing tests. The full namespace audit,
native tests and Python tests are still required.
