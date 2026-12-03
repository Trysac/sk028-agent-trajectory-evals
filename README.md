# agent-trajectory-evals

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/Trysac/sk028-agent-trajectory-evals/actions/workflows/ci.yml/badge.svg)](https://github.com/Trysac/sk028-agent-trajectory-evals/actions/workflows/ci.yml)

Evaluate agent trajectories from exported transcripts: tool-call sequence, redundant steps, loops and policy violations, with a deterministic report and rubric for the final outcome

## Problem

Describe in two or three sentences the concrete problem this utility solves, who hits it, and what
they do today without it. Replace this paragraph when the first real feature lands.

## Install

```sh
cargo add trysac-agent-trajectory-evals --git https://github.com/Trysac/sk028-agent-trajectory-evals
```

Requires Rust 1.88 or newer. No dependencies outside the standard library.

## Usage

```rust
use agent_trajectory_evals::{Error, normalize};

// normalize trims surrounding whitespace and lower-cases the text.
assert_eq!(normalize("  Hello World ").as_deref(), Ok("hello world"));

// Blank input is rejected explicitly instead of returning an empty string.
assert_eq!(agent_trajectory_evals::normalize("   "), Err(Error::Blank));
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/decisions/)
- [Testing](docs/TESTING.md) and [security](docs/SECURITY.md)
- [Project record](docs/PROJECT.md) and [stack](docs/STACK.md)
- [Changelog](CHANGELOG.md) and [contributing guide](CONTRIBUTING.md)

## License

[MIT](LICENSE) (c) 2026 Miguel Gomez
