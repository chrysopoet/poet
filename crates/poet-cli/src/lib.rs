//! Thin front-door dispatcher for the Chrysopoet (`poet`) building-block family.
//!
//! Zero external dependencies and zero domain logic: `poet` discovers and invokes
//! `poet-<verb>` executables on `PATH` (or `POET_BIN_DIR` when set), renders the
//! 5-verb starter toolbar and 3-ring catalog, and runs `doctor` environment checks.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command as ProcessCommand;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EXIT_OK: i32 = 0;
pub const EXIT_UNHEALTHY: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NOT_FOUND: i32 = 127;

/// Progression ring in the Chrysopoet 3-ring taxonomy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    StartHere,
    GoDeeper,
    Foundation,
}

impl Ring {
    pub const fn title(self) -> &'static str {
        match self {
            Ring::StartHere => "Ring 1 — Start here (5 Starter Verbs)",
            Ring::GoDeeper => "Ring 2 — Go deeper",
            Ring::Foundation => "Ring 3 — Foundation",
        }
    }

    pub const fn json_key(self) -> &'static str {
        match self {
            Ring::StartHere => "start_here",
            Ring::GoDeeper => "go_deeper",
            Ring::Foundation => "foundation",
        }
    }
}

/// Built-in Chrysopoet CLI block metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub verb: &'static str,
    pub binary: &'static str,
    pub repo: &'static str,
    pub ring: Ring,
    pub summary: &'static str,
    pub brew_formula: &'static str,
}

const fn block(
    verb: &'static str,
    binary: &'static str,
    repo: &'static str,
    ring: Ring,
    summary: &'static str,
    brew_formula: &'static str,
) -> Block {
    Block {
        verb,
        binary,
        repo,
        ring,
        summary,
        brew_formula,
    }
}

/// All built-in CLI blocks across the 3 rings.
pub const BLOCKS: &[Block] = &[
    // Ring 1 — Start here (5 Starter Verbs)
    block("sandbox", "poet-sandbox", "chrysopoet/sandbox", Ring::StartHere, "Run coding agents and commands in an isolated local sandbox", "chrysopoet/tap/poet-sandbox"),
    block("filter", "poet-filter", "chrysopoet/filter", Ring::StartHere, "Compress command output for LLMs while keeping every failure", "chrysopoet/tap/poet-filter"),
    block("fit", "poet-fit", "chrysopoet/fit", Ring::StartHere, "Predict local model RAM and KV-cache fit for your hardware", "chrysopoet/tap/poet-fit"),
    block("eval", "poet-eval", "chrysopoet/eval", Ring::StartHere, "Run reproducible local benchmarks with statistical comparisons", "chrysopoet/tap/poet-eval"),
    block("proxy", "poet-proxy", "chrysopoet/proxy", Ring::StartHere, "Secret-substituting egress allowlist proxy for agents", "chrysopoet/tap/poet-proxy"),
    // Ring 2 — Go deeper
    block("vm", "poet-vm", "chrysopoet/vm", Ring::GoDeeper, "No-guest-kernel Linux process VM", "chrysopoet/tap/poet-vm"),
    block("budget", "poet-budget", "chrysopoet/budget", Ring::GoDeeper, "Machine-wide cooperative memory and disk admission permits", "chrysopoet/tap/poet-budget"),
    block("agent", "poet-agent", "chrysopoet/agent", Ring::GoDeeper, "Verified local coding-agent loop", "chrysopoet/tap/poet-agent"),
    // Ring 3 — Foundation
    block("workspace", "poet-workspace", "chrysopoet/workspace", Ring::Foundation, "Cross-tool project workspaces and process-safe holds", "chrysopoet/tap/poet-workspace"),
    block("proc", "poet-proc", "chrysopoet/proc", Ring::Foundation, "Cross-platform process-tree supervision and memory tracking", "chrysopoet/tap/poet-proc"),
];

pub const SEAL_CRATE: &str = "poet-seal";
pub const SEAL_REPO: &str = "chrysopoet/seal";
pub const SEAL_SUMMARY: &str =
    "Hash-chained Ed25519 + ML-DSA-65 signed audit records (Rust library crate)";

const KNOWN_HELPERS: &[&str] = &["sandbox-hook", "vm-runner"];
const MACOS_ARM64_HELPERS: &[&str] = &[
    "poet-sandbox",
    "poet-sandbox-hook",
    "poet-vm",
    "poet-vm-runner",
];

pub fn find_block(verb: &str) -> Option<&'static Block> {
    BLOCKS.iter().find(|b| b.verb == verb)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub verb: String,
    pub binary: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub os: &'static str,
    pub arch: &'static str,
}

impl Platform {
    pub const fn current() -> Self {
        Self {
            os: env::consts::OS,
            arch: env::consts::ARCH,
        }
    }

    pub fn is_macos_arm64(self) -> bool {
        matches!((self.os, self.arch), ("macos", "aarch64"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    StarterHelp,
    Version,
    List { json: bool },
    Doctor { json: bool },
    Dispatch { verb: String, args: Vec<String> },
    UsageError(String),
}

/// Parse CLI arguments (excluding argv[0]).
pub fn parse_args<I, S>(args: I) -> Action
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut iter = args.into_iter().map(Into::into);
    let Some(first) = iter.next() else {
        return Action::StarterHelp;
    };
    let rest: Vec<String> = iter.collect();
    match first.as_str() {
        "-h" | "--help" => Action::StarterHelp,
        "help" => match rest.first() {
            None => Action::StarterHelp,
            Some(v) if is_valid_verb(v) => Action::Dispatch {
                verb: v.clone(),
                args: vec!["--help".into()],
            },
            Some(other) => Action::UsageError(format!("invalid verb `{other}`")),
        },
        "-V" | "--version" => Action::Version,
        "--all" | "list" => parse_json_flag(&first, &rest, |json| Action::List { json }),
        "doctor" => parse_json_flag("doctor", &rest, |json| Action::Doctor { json }),
        flag if flag.starts_with('-') => Action::UsageError(format!(
            "unknown option `{flag}`. Run `poet --help` to see available verbs."
        )),
        verb if !is_valid_verb(verb) => Action::UsageError(format!(
            "invalid verb `{verb}`. Verbs may not contain path separators."
        )),
        verb => Action::Dispatch {
            verb: verb.to_string(),
            args: rewrite_verb_args(verb, rest),
        },
    }
}

fn parse_json_flag(cmd: &str, rest: &[String], build: impl FnOnce(bool) -> Action) -> Action {
    match rest {
        [] => build(false),
        [flag] if flag == "--json" => build(true),
        [other, ..] => Action::UsageError(format!(
            "unexpected argument `{other}` for `poet {cmd}` (supported: --json)"
        )),
    }
}

/// Convenience shortcut: `poet sandbox -- <cmd...>` -> `poet-sandbox run -- <cmd...>`.
pub fn rewrite_verb_args(verb: &str, args: Vec<String>) -> Vec<String> {
    if verb == "sandbox" && args.first().map(String::as_str) == Some("--") {
        let mut out = Vec::with_capacity(args.len() + 1);
        out.push("run".to_string());
        out.extend(args);
        out
    } else {
        args
    }
}

fn is_valid_verb(verb: &str) -> bool {
    !verb.is_empty()
        && !verb.starts_with('-')
        && verb != "."
        && verb != ".."
        && !verb.contains('/')
        && !verb.contains('\\')
}

/// Resolve directories to search for `poet-<verb>` executables.
/// When `POET_BIN_DIR` is set, only its entries are searched for deterministic dispatch.
pub fn search_dirs_from(poet_bin_dir: Option<&OsStr>, path: Option<&OsStr>) -> Vec<PathBuf> {
    poet_bin_dir
        .or(path)
        .map(|raw| env::split_paths(raw).filter(|p| !p.as_os_str().is_empty()).collect())
        .unwrap_or_default()
}

pub fn search_dirs_env() -> Vec<PathBuf> {
    search_dirs_from(
        env::var_os("POET_BIN_DIR").as_deref(),
        env::var_os("PATH").as_deref(),
    )
}

/// Find the first executable matching `name` in `dirs`.
pub fn find_executable(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
        #[cfg(windows)]
        for ext in [".exe", ".cmd", ".bat"] {
            let candidate = dir.join(format!("{name}{ext}"));
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Discover additional executable `poet-<name>` plugins not in the built-in table.
pub fn discover_custom_plugins(dirs: &[PathBuf]) -> Vec<Plugin> {
    let mut found: BTreeMap<String, Plugin> = BTreeMap::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_executable(&path) {
                continue;
            }
            let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Some(verb) = extract_plugin_verb(&file_name) else {
                continue;
            };
            if verb.is_empty()
                || find_block(&verb).is_some()
                || KNOWN_HELPERS.contains(&verb.as_str())
            {
                continue;
            }
            found.entry(verb.clone()).or_insert_with(|| Plugin {
                verb,
                binary: file_name,
                path,
            });
        }
    }
    found.into_values().collect()
}

fn extract_plugin_verb(file_name: &str) -> Option<String> {
    let stripped = file_name.strip_prefix("poet-")?;
    #[cfg(windows)]
    let stripped = stripped
        .strip_suffix(".exe")
        .or_else(|| stripped.strip_suffix(".cmd"))
        .or_else(|| stripped.strip_suffix(".bat"))
        .unwrap_or(stripped);
    Some(stripped.to_string())
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn write_block_line(out: &mut String, block: &Block, dirs: &[PathBuf], summary_width: usize) {
    let status = match find_executable(block.binary, dirs) {
        Some(_) => "[installed]".to_string(),
        None => format!("[install: brew install {}]", block.brew_formula),
    };
    let _ = writeln!(
        out,
        "  {:<10} {:<width$}  {}",
        block.verb,
        block.summary,
        status,
        width = summary_width
    );
}

/// Render the layman-friendly Ring 1 starter toolbar (`poet` / `poet --help`).
pub fn render_starter_help(dirs: &[PathBuf]) -> String {
    let starters: Vec<&Block> = BLOCKS.iter().filter(|b| b.ring == Ring::StartHere).collect();
    let width = starters.iter().map(|b| b.summary.len()).max().unwrap_or(0);
    let mut out = String::new();
    let _ = writeln!(out, "Chrysopoet (poet {VERSION}) — local-AI Rust building blocks\n");
    let _ = writeln!(out, "Usage: poet <verb> [args...]");
    let _ = writeln!(out, "       poet sandbox -- <cmd...>\n");
    let _ = writeln!(out, "Start here (5 Starter Verbs):");
    for b in starters {
        write_block_line(&mut out, b, dirs, width);
    }
    let _ = writeln!(
        out,
        "\nRun 'poet --all' to see engines, foundation tools, and custom plugins, or 'poet doctor' to check your setup."
    );
    out
}

/// Render the full 3-ring catalog plus discovered custom plugins (`poet --all` / `poet list`).
pub fn render_list(dirs: &[PathBuf], json: bool) -> String {
    let plugins = discover_custom_plugins(dirs);
    if json {
        return render_list_json(dirs, &plugins);
    }
    let width = BLOCKS.iter().map(|b| b.summary.len()).max().unwrap_or(0);
    let mut out = String::new();
    let _ = writeln!(out, "Chrysopoet (poet {VERSION}) — all building blocks\n");
    for ring in [Ring::StartHere, Ring::GoDeeper, Ring::Foundation] {
        let _ = writeln!(out, "{}:", ring.title());
        for b in BLOCKS.iter().filter(|b| b.ring == ring) {
            write_block_line(&mut out, b, dirs, width);
        }
        if ring == Ring::Foundation {
            let _ = writeln!(
                out,
                "  {:<10} {}  [library crate: {}]",
                SEAL_CRATE, SEAL_SUMMARY, SEAL_REPO
            );
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "Custom plugins (poet-* on PATH):");
    if plugins.is_empty() {
        let _ = writeln!(out, "  (none found — place any executable named poet-<name> on PATH)");
    } else {
        for p in &plugins {
            let _ = writeln!(out, "  {:<10} {}", p.verb, p.path.display());
        }
    }
    out
}

fn render_list_json(dirs: &[PathBuf], plugins: &[Plugin]) -> String {
    let blocks: Vec<String> = BLOCKS
        .iter()
        .map(|b| {
            let path = find_executable(b.binary, dirs);
            format!(
                "{{\"verb\":{},\"binary\":{},\"repo\":{},\"ring\":{},\"summary\":{},\"installed\":{},\"path\":{},\"install\":{}}}",
                json_str(b.verb), json_str(b.binary), json_str(b.repo),
                json_str(b.ring.json_key()), json_str(b.summary), path.is_some(),
                json_opt_path(path.as_deref()), json_str(&format!("brew install {}", b.brew_formula)),
            )
        })
        .collect();
    format!(
        "{{\"version\":{},\"blocks\":[{}],\"libraries\":[{{\"crate\":{},\"repo\":{},\"ring\":\"foundation\",\"summary\":{}}}],\"custom_plugins\":[{}]}}\n",
        json_str(VERSION), blocks.join(","),
        json_str(SEAL_CRATE), json_str(SEAL_REPO), json_str(SEAL_SUMMARY),
        plugins_to_json(plugins),
    )
}

/// Evaluate `poet doctor` and return `(rendered_output, exit_code)`.
pub fn render_doctor(dirs: &[PathBuf], platform: Platform, json: bool) -> (String, i32) {
    let statuses: Vec<(&Block, Option<PathBuf>)> = BLOCKS
        .iter()
        .map(|b| (b, find_executable(b.binary, dirs)))
        .collect();
    let plugins = discover_custom_plugins(dirs);
    let helpers: Vec<(&'static str, Option<PathBuf>)> = if platform.is_macos_arm64() {
        MACOS_ARM64_HELPERS
            .iter()
            .map(|&name| (name, find_executable(name, dirs)))
            .collect()
    } else {
        Vec::new()
    };

    let installed_blocks = statuses.iter().filter(|(_, p)| p.is_some()).count();
    let installed_total = installed_blocks + plugins.len();
    let healthy = installed_total > 0;
    let code = if healthy { EXIT_OK } else { EXIT_UNHEALTHY };

    if json {
        let blocks_json: Vec<String> = statuses
            .iter()
            .map(|(b, p)| {
                format!(
                    "{{\"verb\":{},\"binary\":{},\"ring\":{},\"installed\":{},\"path\":{}}}",
                    json_str(b.verb), json_str(b.binary), json_str(b.ring.json_key()),
                    p.is_some(), json_opt_path(p.as_deref()),
                )
            })
            .collect();
        let helpers_json: Vec<String> = helpers
            .iter()
            .map(|(name, p)| {
                format!(
                    "{{\"name\":{},\"reachable\":{},\"path\":{}}}",
                    json_str(name), p.is_some(), json_opt_path(p.as_deref()),
                )
            })
            .collect();
        let body = format!(
            "{{\"version\":{},\"platform\":{{\"os\":{},\"arch\":{}}},\"healthy\":{},\"installed_count\":{},\"blocks\":[{}],\"custom_plugins\":[{}],\"helpers\":[{}]}}\n",
            json_str(VERSION), json_str(platform.os), json_str(platform.arch),
            healthy, installed_total, blocks_json.join(","),
            plugins_to_json(&plugins), helpers_json.join(","),
        );
        return (body, code);
    }

    let mut out = String::new();
    let _ = writeln!(out, "poet doctor (poet {VERSION})");
    let _ = writeln!(out, "Platform: {}/{}", platform.os, platform.arch);
    let _ = writeln!(
        out,
        "Installed blocks: {installed_blocks}/{} (+{} custom plugin(s))\n",
        BLOCKS.len(),
        plugins.len()
    );
    for (b, path) in &statuses {
        match path {
            Some(p) => { let _ = writeln!(out, "  [ok]      {:<10} {}", b.verb, p.display()); }
            None => { let _ = writeln!(out, "  [missing] {:<10} brew install {}", b.verb, b.brew_formula); }
        }
    }
    if !plugins.is_empty() {
        let _ = writeln!(out, "\nCustom plugins:");
        for p in &plugins {
            let _ = writeln!(out, "  [ok]      {:<10} {}", p.verb, p.path.display());
        }
    }
    if !helpers.is_empty() {
        let _ = writeln!(out, "\nmacOS ARM64 helpers:");
        for (name, path) in &helpers {
            match path {
                Some(p) => { let _ = writeln!(out, "  [ok]      {:<18} {}", name, p.display()); }
                None => { let _ = writeln!(out, "  [missing] {:<18} not found on PATH", name); }
            }
        }
    }
    if !healthy {
        let _ = writeln!(
            out,
            "\nNo poet blocks found on PATH. Install the 5 Starter CLIs with:\n  brew install chrysopoet/tap/poet"
        );
    }
    (out, code)
}

/// Render a friendly, self-teaching error message when `poet-<verb>` is missing.
pub fn render_missing_verb(verb: &str) -> String {
    if let Some(b) = find_block(verb) {
        let mut msg = format!(
            "poet: `{verb}` is not installed (`{}` was not found on PATH).\n\n  {} — {}\n\nInstall this block:\n  brew install {}\n",
            b.binary, b.binary, b.summary, b.brew_formula
        );
        if b.ring == Ring::StartHere {
            msg.push_str("\nOr install poet together with all 5 Starter CLIs:\n  brew install chrysopoet/tap/poet\n");
        }
        msg
    } else if verb == "seal" {
        format!(
            "poet: `seal` (`{SEAL_CRATE}`) is a Rust library crate, not a CLI binary.\n\n  {SEAL_SUMMARY}\n  https://github.com/{SEAL_REPO}\n"
        )
    } else {
        format!(
            "poet: unknown verb `{verb}` (`poet-{verb}` was not found on PATH).\n\nRun `poet --all` to list built-in blocks and installed custom plugins.\n"
        )
    }
}

/// Execute a resolved binary as a child process and return its exit code.
pub fn spawn_and_wait(binary: &Path, args: &[String]) -> io::Result<i32> {
    let status = ProcessCommand::new(binary).args(args).status()?;
    if let Some(code) = status.code() {
        return Ok(code);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return Ok(128 + sig);
        }
    }
    Ok(1)
}

/// Replace the current process on Unix via `exec`, or spawn and wait on non-Unix.
pub fn exec_or_spawn(binary: &Path, args: &[String]) -> io::Result<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(ProcessCommand::new(binary).args(args).exec())
    }
    #[cfg(not(unix))]
    {
        spawn_and_wait(binary, args)
    }
}

pub fn write_text(mut w: impl Write, text: &str) {
    let _ = w.write_all(text.as_bytes());
}

fn plugins_to_json(plugins: &[Plugin]) -> String {
    plugins
        .iter()
        .map(|p| {
            format!(
                "{{\"verb\":{},\"binary\":{},\"path\":{}}}",
                json_str(&p.verb),
                json_str(&p.binary),
                json_str(&p.path.display().to_string()),
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_opt_path(path: Option<&Path>) -> String {
    match path {
        Some(p) => json_str(&p.display().to_string()),
        None => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_top_level_commands() {
        assert_eq!(parse_args::<_, &str>([]), Action::StarterHelp);
        assert_eq!(parse_args(["--help"]), Action::StarterHelp);
        assert_eq!(parse_args(["-h"]), Action::StarterHelp);
        assert_eq!(parse_args(["help"]), Action::StarterHelp);
        assert_eq!(parse_args(["-V"]), Action::Version);
        assert_eq!(parse_args(["--version"]), Action::Version);
        assert_eq!(parse_args(["--all"]), Action::List { json: false });
        assert_eq!(parse_args(["list"]), Action::List { json: false });
        assert_eq!(parse_args(["list", "--json"]), Action::List { json: true });
        assert_eq!(parse_args(["doctor"]), Action::Doctor { json: false });
        assert_eq!(parse_args(["doctor", "--json"]), Action::Doctor { json: true });
    }

    #[test]
    fn rewrites_sandbox_double_dash_shortcut_only() {
        assert_eq!(
            parse_args(["sandbox", "--", "cargo", "test"]),
            Action::Dispatch {
                verb: "sandbox".into(),
                args: vec!["run".into(), "--".into(), "cargo".into(), "test".into()],
            }
        );
        assert_eq!(
            parse_args(["sandbox", "status", "--json"]),
            Action::Dispatch {
                verb: "sandbox".into(),
                args: vec!["status".into(), "--json".into()],
            }
        );
        assert_eq!(
            parse_args(["filter", "--", "foo"]),
            Action::Dispatch {
                verb: "filter".into(),
                args: vec!["--".into(), "foo".into()],
            }
        );
    }

    #[test]
    fn rejects_unknown_flags_and_path_traversal_verbs() {
        assert!(matches!(parse_args(["--bogus"]), Action::UsageError(_)));
        assert!(matches!(parse_args(["../sh"]), Action::UsageError(_)));
        assert!(matches!(parse_args(["a/b"]), Action::UsageError(_)));
        assert!(matches!(parse_args(["doctor", "--unknown"]), Action::UsageError(_)));
    }

    #[test]
    fn search_dirs_prefers_poet_bin_dir_over_path() {
        let dirs = search_dirs_from(
            Some(OsStr::new("/tmp/custom-poet")),
            Some(OsStr::new("/usr/bin:/bin")),
        );
        assert_eq!(dirs, vec![PathBuf::from("/tmp/custom-poet")]);
        let fallback = search_dirs_from(None, Some(OsStr::new("/usr/local/bin")));
        assert_eq!(fallback, vec![PathBuf::from("/usr/local/bin")]);
    }

    #[test]
    fn missing_verb_messages_are_self_teaching() {
        let starter = render_missing_verb("filter");
        assert!(starter.contains("poet-filter"));
        assert!(starter.contains("brew install chrysopoet/tap/poet-filter"));
        assert!(starter.contains("brew install chrysopoet/tap/poet"));

        let deeper = render_missing_verb("vm");
        assert!(deeper.contains("poet-vm"));
        assert!(deeper.contains("brew install chrysopoet/tap/poet-vm"));

        let seal = render_missing_verb("seal");
        assert!(seal.contains("poet-seal"));
        assert!(seal.contains("library crate"));

        let unknown = render_missing_verb("widgets");
        assert!(unknown.contains("poet-widgets"));
        assert!(unknown.contains("poet --all"));
    }

    #[test]
    fn doctor_reports_macos_arm64_helpers_and_unhealthy_when_empty() {
        let mac = Platform { os: "macos", arch: "aarch64" };
        let (json_out, code) = render_doctor(&[], mac, true);
        assert_eq!(code, EXIT_UNHEALTHY);
        assert!(json_out.contains("\"healthy\":false"));
        assert!(json_out.contains("\"os\":\"macos\",\"arch\":\"aarch64\""));
        assert!(json_out.contains("\"poet-sandbox-hook\""));
        assert!(json_out.contains("\"poet-vm-runner\""));

        let linux = Platform { os: "linux", arch: "x86_64" };
        let (linux_json, _) = render_doctor(&[], linux, true);
        assert!(linux_json.contains("\"helpers\":[]"));
    }
}
