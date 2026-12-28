# Output Schemas & Stability Contract

`testwash` treats its machine-readable outputs as a versioned contract for CI pipelines and AI agent integrations.

## Checked-In Schemas

- **JSON Report (`--format json`):** [`schemas/report.schema.json`](../schemas/report.schema.json)
- **Verification Receipt (`--receipt <path>`):** [`schemas/receipt.schema.json`](../schemas/receipt.schema.json)
- **SARIF (`--format sarif`):** Standard SARIF `v2.1.0` (`$schema: json.schemastore.org/sarif-2.1.0.json`, `uriBaseId: %SRCROOT%`)
- **Hook Payload (`--format hook`):** See [`docs/HOOKS.md`](HOOKS.md) for per-target stdout/stderr and exit-code contracts.

Both `report.schema.json` and `receipt.schema.json` are verified against real CLI output in `tests/config.rs` (`emitted_report_and_receipt_match_checked_in_schemas`).

## Compatibility & Rule-Deprecation Policy

- **Minor releases (`0.x.y`):** Additive fields or new rules may be introduced; existing required fields keep their types and meanings.
- **Breaking schema changes:** Require bumping `schema_version` (in receipts) or incrementing the major version.
- **Rule IDs:** Deprecated rule IDs remain accepted in `testwash.toml` for at least one minor release before removal.

For the full SemVer, CLI exit-code, deprecation, and integrity contract, see [`docs/STABILITY.md`](STABILITY.md).
