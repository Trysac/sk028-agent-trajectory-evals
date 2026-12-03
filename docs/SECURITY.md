# Security & Threat Model

## Threat Model

`agent-trajectory-evals` processes untrusted agent transcripts and policy files.

### Mitigations

- **No Code Execution**: Transcripts and policies are parsed as passive data; no tool calls or shell commands are ever replayed.
- **No Network or Environment Reads**: The CLI and scripts never make network connections or read environment variables.
- **Bounded Resource Consumption**:
  - Each transcript line is capped at `MAX_LINE_BYTES` (1 MiB).
  - Policy files are capped at `MAX_POLICY_BYTES` (1 MiB).
  - JSON structural validation caps nesting depth at 64.
  - Trajectory analysis streams events with a 64-entry sliding window so 100,000+ events execute in O(1) working memory.
- **Safe Error Reporting**: Error messages include stable codes (`E_PARSE_TRACE`, `E_PARSE_POLICY`, `E_INVALID_ARGS`, `E_IO`, `E_INPUT_TOO_LARGE`) and truncate echoed fragments to under 200 characters.
