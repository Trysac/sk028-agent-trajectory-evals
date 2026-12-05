# Architecture

## Overview

`agent-trajectory-evals` (`sk028`) is structured as a zero-dependency Rust library (`src/lib.rs`) with a thin CLI entry point (`src/main.rs`), accompanied by a POSIX-portable Lite skill (`skill/agent-trajectory-evals/`) and a complete Pro pack (`pro/agent-trajectory-evals/`).

## Core Components

1. **Parser & Normalizer (`parse_trace_line`, `normalize_reader`)**:
   - Accepts Generic JSONL, Anthropic `tool_use` JSONL, OpenAI `tool_calls` JSONL, or normalized CSV (`step,tool,args_hash,status`).
   - Enforces `MAX_LINE_BYTES` (1 MiB) and maximum JSON nesting depth (64) to protect against malformed or adversarial inputs.
   - Computes deterministic 32-bit FNV-1a hex hashes (`short_hash`) when raw argument objects are provided instead of pre-hashed `args_hash`.

2. **Streaming Rule Engine (`check_reader`)**:
   - Processes transcripts line-by-line using `BufRead`.
   - Maintains a bounded sliding window of `WINDOW_SIZE` (64 steps) for `SK028-R03` cycle detection, enabling 100,000+ event transcripts to be evaluated in constant memory.
   - Evaluates all 7 rules (`SK028-R01` through `SK028-R07`) in a single pass and sorts findings deterministically by `(step, rule)`.

3. **Trajectory Diff (`diff_str`)**:
   - Compares step signatures (`tool:args_hash:status`) between two runs and outputs added and removed steps in JSON or Markdown.
