# CLI Usage

`agent-trajectory-evals` analyzes exported agent tool-call transcripts deterministically without network calls, environment reads, or executing untrusted code.

## Commands

### 1. `normalize`

Normalizes exported transcripts from `generic`, `anthropic`, or `openai` JSONL into canonical `step,tool,args_hash,status` lines.

```bash
agent-trajectory-evals normalize --in raw_trace.jsonl --format generic
agent-trajectory-evals normalize --in anthropic_messages.jsonl --format anthropic
agent-trajectory-evals normalize --in openai_calls.jsonl --format openai
```

Flags:
- `--in <FILE>`: Path to the exported transcript file.
- `--format generic|anthropic|openai`: Input transcript schema (default: `generic`).

### 2. `check`

Evaluates a transcript (`.jsonl` or normalized `.csv`) against a `policy.yaml` file.

```bash
agent-trajectory-evals check --trace trace.jsonl --policy policy.yaml --format json
agent-trajectory-evals check --trace trace.jsonl --policy policy.yaml --format md
```

Flags:
- `--trace <FILE>`: Path to the transcript file.
- `--policy <FILE>`: Path to the YAML policy file.
- `--format json|md`: Output report format (default: `json`).

### 3. `diff`

Compares two transcripts and reports added and removed step signatures (`tool:args_hash:status`).

```bash
agent-trajectory-evals diff --a run_before.jsonl --b run_after.jsonl --format json
agent-trajectory-evals diff --a run_before.jsonl --b run_after.jsonl --format md
```

Flags:
- `--a <FILE>`: Baseline transcript.
- `--b <FILE>`: Candidate transcript.
- `--format json|md`: Output format (`json` or `md`, default: `json`).

## Exit codes

- `0`: Successful execution with zero `error`-severity findings.
- `1`: One or more `error`-severity findings were reported by `check`.
- `2`: Invalid CLI flags, missing files, or malformed JSONL/YAML input.
