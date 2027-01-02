![poet — One gate to your local AI tools.](docs/banner.png)

# Chrysopoet (`poet`)

Front-door CLI dispatcher for the [chrysopoet](https://github.com/chrysopoet) family of local-AI Rust building blocks. Discovers and runs `poet-<verb>` tools on your `PATH`, shows what is installed, and guides you when a block is missing.

Track: Start here (front-door CLI)

Stage: public.

## Why poet

- **One command to start.** Run `poet` to see the 5 Starter verbs (`sandbox`, `filter`, `fit`, `eval`, `proxy`) and their install status.
- **Zero duplicated logic.** `poet` is a thin, stdlib-only dispatcher (`git`/`cargo` style) that `exec`s each standalone `poet-<verb>` binary directly.
- **Self-teaching when missing.** Running an uninstalled verb explains what it does and prints the exact `brew install` command.
- **Extensible via `PATH`.** Drop any executable named `poet-<name>` on your `PATH` and `poet <name>` and `poet list` pick it up automatically.

### How it works

`poet <verb> [args...]` resolves `poet-<verb>` from `PATH` (or `POET_BIN_DIR` when set) and replaces the process with inherited stdin, stdout, stderr, and exit code. `poet sandbox -- <cmd...>` expands cleanly to `poet-sandbox run -- <cmd...>`.

Separate binaries keep macOS Hypervisor entitlements isolated to `poet-sandbox` and `poet-vm` while letting every block stay independently installable and composable.

## Quick start

### Install

Install `poet` and the 5 Starter CLIs via Homebrew:

```sh
brew install chrysopoet/tap/poet
```

Or build the dispatcher alone from source (Rust 1.89+):

```sh
git clone https://github.com/chrysopoet/poet
cd poet
cargo install --locked --path crates/poet-cli
```

### Use

```sh
poet                             # show the 5 Starter verbs and install status
poet sandbox -- cargo test       # run a command inside an isolated local sandbox
cargo test | poet filter         # compress verbose output while keeping every failure
poet fit                         # predict local model RAM and KV-cache fit
poet eval                        # run reproducible local benchmarks
poet proxy                       # run a secret-substituting egress allowlist proxy
poet list                        # reveal Ring 2/3 tools and custom poet-* plugins
poet doctor --json               # check installed blocks and platform readiness
```

## Explore further

- **Examples:** runnable Level 1–3 blueprints in [chrysopoet/examples](https://github.com/chrysopoet/examples).
- **Ring 1 (Start here):** [sandbox](https://github.com/chrysopoet/sandbox), [filter](https://github.com/chrysopoet/filter), [fit](https://github.com/chrysopoet/fit), [eval](https://github.com/chrysopoet/eval), [proxy](https://github.com/chrysopoet/proxy).
- **Ring 2 (Go deeper):** [vm](https://github.com/chrysopoet/vm), [agent](https://github.com/chrysopoet/agent) (Rust library crate).
- **Ring 3 (Foundation):** [workspace](https://github.com/chrysopoet/workspace), [seal](https://github.com/chrysopoet/seal) (Rust library crate). Process supervision and machine-wide memory/disk budgeting live in `ordinith/order` (`order`), backed by `materith/matter` (`matter`).
- **Decision record:** [docs/adr/front-door.md](docs/adr/front-door.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
