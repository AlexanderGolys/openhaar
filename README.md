# OpenHaar

OpenHaar is a Rust CLI for measuring codebase shape and comparing it against a "golden" repository. The MVP focuses on cheap, explainable metrics that are useful immediately and can later feed richer software-metric analysis or an external agent.

## MVP scope

- Count files in a codebase
- Count total, blank, and code lines per file
- Count basic function declarations per file
- Count basic variable declarations per file
- Count unique identifier names per file
- Compare a repository against a golden sample using a simple delta vector and generated guidance

Language support in this first cut:

- Language-agnostic traversal and line counts
- Basic syntax-aware counting for Rust, Python, JavaScript, and TypeScript

## Usage

```bash
cargo run -- .
cargo run -- analyze .
cargo run -- compare path/to/current path/to/golden
```

Example output:

```text
OpenHaar analysis for /repo
files: 12
total_lines: 931
blank_lines: 143
code_lines: 788
functions: 64
variables: 122
unique_names: 511
```

The compare command prints a delta vector for a few normalized metrics and a short interpretation layer. That interpretation is intentionally simple for now. Later, the plan is to support:

- More software metrics beyond the structural MVP set
- More language-specific analyzers
- Machine-readable output formats
- Agent-assisted, longer-form code-style guidance based on the measured differences

## Design notes

- The implementation currently avoids third-party dependencies to keep the crate easy to build and inspect.
- The symbol counters are heuristic, not parser-accurate. That is acceptable for the MVP and should be replaced with AST-backed analyzers where precision matters.
