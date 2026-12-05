# Project record

## Objective

Evaluate agent trajectories from exported transcripts: tool-call sequence, redundant steps, loops and policy violations, with a deterministic report and rubric for the final outcome

## Scope

- In scope: the public API documented in [README.md](../README.md), documented and tested.
- Out of scope: anything that needs dependencies or I/O without an accepted ADR.

## Timeline

| Date | Event |
|---|---|
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric | Value |
|---|---|
| Tokens (input / output) | 2294149 / 50486 |
| Hours (human) | pending measurement |
| Cost (USD) | 1.2882 |

## Factory run sk028 (measured from API usage)

| Date (UTC) | Phase | Model | Batch | Input | Output | Cache write | Cache read | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| 2026-12-03 | generation | google/gemini-4-argon | yes | 7198 | 34310 | 0 | 0 | 0.7150 |
| 2026-12-03 | fix-1 | google/gemini-3.8-flash | no | 149573 | 7516 | 0 | 742859 | 0.1961 |
| 2026-12-03 | fix-2 | google/gemini-3.8-flash | no | 73097 | 4279 | 0 | 234614 | 0.0885 |
| 2026-12-03 | fix-3 | google/gemini-3.8-flash | no | 118900 | 2231 | 0 | 167716 | 0.1101 |
| 2026-12-03 | audit | google/gemini-3.8-flash | no | 161859 | 773 | 0 | 613507 | 0.1703 |
| 2026-12-03 | docs | google/gemini-3.1-flash-lite | no | 24826 | 1377 | 0 | 0 | 0.0083 |

Total: $1.2882. Prices: vertex line, as measured by its adapter. Providers serve the current version of each model id, so the date tells which version answered; versions, launch stages and price sources per line are in the factory's model register (docs/MODELS.md).
