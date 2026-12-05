# Testing Strategy

## Tiers

1. **Unit & Rule Fixture Tests (`tests/api.rs`)**:
   - Every rule (`SK028-R01` through `SK028-R07`) has positive and negative fixtures under `tests/fixtures/`.
   - Covers all 7 minimum test cases from the specification: clean trace (exit 0), forbidden tool (`SK028-R01`), 3 identical consecutive calls (`SK028-R02`), `A-B-A-B-A-B` loop (`SK028-R03`), malformed JSON line (exit 2 with line number), empty transcript (exit 0), and `diff` between two runs.
   - Verifies byte-identical output across multiple runs and bounded-memory processing of a 100,000-event transcript.

2. **Property Tests (`proptest` in `tests/api.rs`)**:
   - Verifies determinism across arbitrary step sequences and ensures the parser never panics on arbitrary strings.
