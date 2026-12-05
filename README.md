# agent-trajectory-evals

Evaluate agent trajectories from exported transcripts: tool-call sequence, redundant steps, loops and policy violations, with a deterministic report and rubric for the final outcome.

## Install

```bash
cargo build --release
```

## Usage

Evaluate an exported JSONL transcript against a YAML policy in Rust or from the CLI:

```rust
use agent_trajectory_evals::{Policy, check_str};

let policy = Policy::parse_yaml("allowed_tools: [read_file, write_file]\nmax_steps: 5\n")?;
let trace = "{\"step\":1,\"tool\":\"read_file\",\"args_hash\":\"a1\",\"status\":\"ok\"}\n";
let report = check_str(trace, &policy)?;
assert_eq!(report.steps, 1);
assert!(!report.has_errors());
# Ok::<(), agent_trajectory_evals::Error>(())
```

CLI invocation and deterministic JSON output:

```bash
agent-trajectory-evals check --trace trace.jsonl --policy policy.yaml --format json
```

```json
{"steps":2,"repeated":0,"errors":0,"findings":[{"rule":"SK028-R01","step":2,"tool":"exec_shell","severity":"error","message":"tool 'exec_shell' is not allowed by policy"}]}
```

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Clean trajectory (no error findings) |
| `1` | One or more error findings detected (`SK028-R01` .. `SK028-R07`) |
| `2` | Usage error, unreadable file, or malformed transcript/policy |
