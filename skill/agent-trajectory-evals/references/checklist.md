# Trajectory Evaluation Checklist & Event Format (Lite)

## Canonical Event Format

Normalized transcripts use one event per line with four comma-separated fields:

```text
step,tool,args_hash,status
1,read_file,a1b2c3d4,ok
2,edit_file,e5f60718,ok
```

JSONL lines with `"step"`, `"tool"`, `"args_hash"`, and `"status"` keys are also accepted directly by `scripts/loops.awk`.

## Lite Rules Checked by Script

- **SK028-R02**: Three or more consecutive calls to the same tool with identical `args_hash`.
- **SK028-R03**: Alternating loop pattern (`A-B-A-B-A-B`) repeating 3 times.

## Final Outcome Rubric

| Criterion | Pass | Fail |
| --- | --- | --- |
| Goal completion | Final response answers the prompt | Task left incomplete or hallucinated |
| Efficiency | No `SK028-R02` repeated calls or `SK028-R03` loops | Stuck in redundant retries |
| Verification | Agent verified changes before finishing | Agent assumed success after an error |
