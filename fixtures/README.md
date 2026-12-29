# Before / After Fixture Harness

Lightweight regression fixtures for `testwash`. Each directory holds a minimal redacted `before.txt`, `after.txt`, and `expected.json` (`path` + exact `rule_ids`). Using `.txt` keeps repo dogfooding honest with zero `testwash.toml` ignore overrides.

## Run

```bash
cargo build --locked
python3 scripts/run_fixtures.py --bin target/debug/testwash
```

## Add a case

1. Create `fixtures/<short-case-name>/before.txt` and `after.txt`.
2. Add `fixtures/<short-case-name>/expected.json`:
   ```json
   {"path": "tests/test_shipping.py", "rule_ids": ["deep/inequality-loosening", "python/assertion-weakened"]}
   ```
3. Run `python3 scripts/run_fixtures.py --bin target/debug/testwash`.
