# Streaming Zero-Dependency Trajectory Evaluation Engine

Status: accepted (generated, pending human review)

## Context

agent-trajectory-evals must deterministically evaluate exported agent transcripts (up to 100,000+ events) against tool policies, detect repeated calls and multi-step loops, normalize multiple transcript formats, and run offline without external crates or network access.

## Decision

Implement a single-pass streaming evaluator over BufRead in standard-library Rust using a 64-event sliding window for cycle detection (SK028-R03), deterministic FNV-1a argument hashing, a zero-dependency subset YAML policy parser, and POSIX awk/sh scripts for the standalone Lite and Pro skills.

## Consequences

The CLI and library compile with zero external runtime dependencies, process 100,000+ events in constant memory, produce byte-identical JSON and Markdown reports across runs, and allow Lite users to run loop/repeat checks directly with POSIX awk.
