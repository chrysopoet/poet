+++
id = "chrysopoet/poet/front-door"
area = "product"

[[claim]]
id = "c1"
text = "poet dispatches verbs to poet-<verb> executables, renders the 5-verb starter toolbar and 3-ring catalog with custom plugin discovery, supports the sandbox '--' shortcut, and passes doctor checks."
check = "command cargo test --workspace"
+++

# Thin Front-Door CLI Dispatcher (`poet`)

## Current State

`poet` (`poet-cli` crate) is the single front-door CLI for the Chrysopoet building-block family. It uses only the Rust standard library and contains zero domain logic from any underlying tool.

- **Starter toolbar (`poet`, `poet --help`):** Prints the five Ring 1 starter verbs (`sandbox`, `filter`, `fit`, `eval`, `proxy`) with one-line descriptions and live install status on `PATH`.
- **Full catalog & custom plugins (`poet list [--json]`):** Lists Ring 1 (Start here), Ring 2 (Go deeper: `vm`, plus the library-only `poet-agent` crate), Ring 3 (Foundation: `workspace`, plus the library-only `poet-seal` crate), and any additional `poet-<name>` executable found on `PATH`. Process supervision and machine-wide budgeting were absorbed into `ordinith/order` (backed by `materith/matter`).
- **Environment check (`poet doctor [--json]`):** Reports platform/architecture, installed block status, custom plugins, and macOS ARM64 helper reachability (`poet-sandbox-hook`, `poet-sandbox-vm-runner`, `poet-sandbox-cell`, `poet-vm-runner`).
- **Transparent dispatch (`poet <verb> [args...]`):** Locates `poet-<verb>` on `PATH` (or `POET_BIN_DIR` when set) and `exec`s it directly on Unix with inherited stdio and exact exit codes. `poet sandbox -- <cmd...>` expands to `poet-sandbox run -- <cmd...>`. Missing verbs print a plain-English explanation plus the exact `brew install` command and exit with code `127`.

## Rationale & Trade-offs

- **Multi-binary dispatch over a monolithic binary:** `poet-sandbox` and `poet-vm` require macOS Hypervisor entitlements while `poet-filter`, `poet-fit`, `poet-eval`, and `poet-proxy` do not. Keeping each block as an independent binary preserves standalone adoption, minimal privileges, and third-party `poet-*` plugins while still giving newcomers a single memorable command.
- **Zero external dependencies:** Relying strictly on `std` keeps cold builds sub-second, avoids transitive supply-chain risk, and enforces the "less is more" boundary so domain logic never leaks into the front door.
- **`POET_BIN_DIR` override:** Splitting `POET_BIN_DIR` when set lets integration tests and custom installations control `poet-*` resolution deterministically without hiding standard system utilities from child commands on `PATH`.

## Verification

- `cargo test --workspace` executes unit tests in `poet_cli` and end-to-end integration tests in `crates/poet-cli/tests/cli.rs` covering dispatch, exit codes, the `poet sandbox -- ...` shortcut, missing-verb guidance, `list [--json]`, custom plugin discovery, and `doctor --json`.
