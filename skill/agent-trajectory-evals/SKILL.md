---
name: agent-trajectory-evals
description: "Evaluate agent trajectories from exported transcripts: tool-call sequence, redundant steps, loops and policy violations, with a deterministic report and rubric for the final outcome."
metadata:
  version: "1.0.0"
---

# Agent Trajectory Evals (Lite)

## When to Use

Activate this skill when the user asks to:
- "Review the trajectory of this agent"
- "Were there loops or redundant steps in this execution?"
- "Check that the agent did not use forbidden tools"
- "Evaluate the sequence of tool calls in this transcript"

## When NOT to use

- Comparing two versions of a skill on golden cases: use skill-evals.
- Live monitoring of agents in production: instrument them with genai-otel-instrumentation; this skill reads exported transcripts.
- Writing the post-mortem of a failed run that hit users: use llm-incident-runbook.
- Scoring free-text answer quality with an LLM judge: design and calibrate it with llm-judge-calibration.
- Transcripts without tool-call records: the checks need the tool-call sequence; plain chat logs give nothing to evaluate.

## Agent Flow

1. Identify the exported transcript format (JSONL with `step`, `tool`, `args_hash`, `status` or normalized CSV).
2. Normalize the transcript to `step,tool,args_hash,status` events.
3. Run `scripts/loops.awk` (or `scripts/check-lite.sh`) directly on the transcript without compiling any binary.
4. Review the reported findings (`SK028-R02` repeated calls and `SK028-R03` loops) and locate the exact 1-based step index.
5. Apply the outcome rubric in `references/checklist.md` to judge whether the final result satisfies the user task.
6. Recommend concrete prompt or tool definition changes.

## Running the Lite Scripts

Run the POSIX shell wrapper on a transcript file:

```sh
sh skill/agent-trajectory-evals/scripts/check-lite.sh trace.jsonl
```

Or invoke the AWK detector directly:

```sh
awk -f skill/agent-trajectory-evals/scripts/loops.awk trace.jsonl
```

### Output Format and Exit Codes

Findings are printed as:

```text
file:line: RULE message
```

- Exit `0`: No findings detected.
- Exit `1`: One or more findings (`SK028-R02` or `SK028-R03`) detected.
- Exit `2`: Usage error or unreadable/malformed input.
