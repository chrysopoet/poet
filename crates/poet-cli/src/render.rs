//! Text and JSON rendering for `poet` help, catalog listing, `doctor`, and missing-verb hints.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::catalog::{
    find_block, find_library, Block, Platform, Plugin, Ring, BLOCKS, LIBRARIES, MACOS_ARM64_HELPERS,
};
use crate::dispatch::{discover_custom_plugins, find_executable};
use crate::{EXIT_OK, EXIT_UNHEALTHY, VERSION};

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
    let starters: Vec<&Block> = BLOCKS
        .iter()
        .filter(|b| b.ring == Ring::StartHere)
        .collect();
    let width = starters.iter().map(|b| b.summary.len()).max().unwrap_or(0);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Chrysopoet (poet {VERSION}) — local-AI Rust building blocks\n"
    );
    let _ = writeln!(out, "Usage: poet <verb> [args...]");
    let _ = writeln!(out, "       poet sandbox -- <cmd...>\n");
    let _ = writeln!(out, "Start here (5 Starter Verbs):");
    for b in starters {
        write_block_line(&mut out, b, dirs, width);
    }
    let _ = writeln!(
        out,
        "\nRun 'poet list' to see engines, foundation tools, and custom plugins, or 'poet doctor' to check your setup."
    );
    out
}

/// Render the full 3-ring catalog plus discovered custom plugins (`poet list [--json]`).
pub fn render_list(dirs: &[PathBuf], json: bool) -> String {
    let plugins = discover_custom_plugins(dirs);
    if json {
        return render_list_json(dirs, &plugins);
    }
    let width = BLOCKS
        .iter()
        .map(|b| b.summary.len())
        .chain(LIBRARIES.iter().map(|l| l.summary.len()))
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    let _ = writeln!(out, "Chrysopoet (poet {VERSION}) — all building blocks\n");
    for ring in [Ring::StartHere, Ring::GoDeeper, Ring::Foundation] {
        let _ = writeln!(out, "{}:", ring.title());
        for b in BLOCKS.iter().filter(|b| b.ring == ring) {
            write_block_line(&mut out, b, dirs, width);
        }
        for lib in LIBRARIES.iter().filter(|l| l.ring == ring) {
            let _ = writeln!(
                out,
                "  {:<10} {:<width$}  [library crate: {}]",
                lib.crate_name,
                lib.summary,
                lib.repo,
                width = width
            );
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "Custom plugins (poet-* on PATH):");
    if plugins.is_empty() {
        let _ = writeln!(
            out,
            "  (none found — place any executable named poet-<name> on PATH)"
        );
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
                json_str(b.verb),
                json_str(b.binary),
                json_str(b.repo),
                json_str(b.ring.json_key()),
                json_str(b.summary),
                path.is_some(),
                json_opt_path(path.as_deref()),
                json_str(&format!("brew install {}", b.brew_formula)),
            )
        })
        .collect();
    let libraries: Vec<String> = LIBRARIES
        .iter()
        .map(|l| {
            format!(
                "{{\"crate\":{},\"repo\":{},\"ring\":{},\"summary\":{}}}",
                json_str(l.crate_name),
                json_str(l.repo),
                json_str(l.ring.json_key()),
                json_str(l.summary),
            )
        })
        .collect();
    format!(
        "{{\"version\":{},\"blocks\":[{}],\"libraries\":[{}],\"custom_plugins\":[{}]}}\n",
        json_str(VERSION),
        blocks.join(","),
        libraries.join(","),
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
                    json_str(b.verb),
                    json_str(b.binary),
                    json_str(b.ring.json_key()),
                    p.is_some(),
                    json_opt_path(p.as_deref()),
                )
            })
            .collect();
        let helpers_json: Vec<String> = helpers
            .iter()
            .map(|(name, p)| {
                format!(
                    "{{\"name\":{},\"reachable\":{},\"path\":{}}}",
                    json_str(name),
                    p.is_some(),
                    json_opt_path(p.as_deref()),
                )
            })
            .collect();
        let body = format!(
            "{{\"version\":{},\"platform\":{{\"os\":{},\"arch\":{}}},\"healthy\":{},\"installed_count\":{},\"blocks\":[{}],\"custom_plugins\":[{}],\"helpers\":[{}]}}\n",
            json_str(VERSION),
            json_str(platform.os),
            json_str(platform.arch),
            healthy,
            installed_total,
            blocks_json.join(","),
            plugins_to_json(&plugins),
            helpers_json.join(","),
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
            Some(p) => {
                let _ = writeln!(out, "  [ok]      {:<10} {}", b.verb, p.display());
            }
            None => {
                let _ = writeln!(
                    out,
                    "  [missing] {:<10} brew install {}",
                    b.verb, b.brew_formula
                );
            }
        }
    }
    if !plugins.is_empty() {
        let _ = writeln!(out, "\nCustom plugins:");
        for p in &plugins {
            let _ = writeln!(out, "  [ok]      {:<10} {}", p.verb, p.path.display());
        }
    }
    if !helpers.is_empty() {
        let helper_width = helpers.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
        let _ = writeln!(out, "\nmacOS ARM64 helpers:");
        for (name, path) in &helpers {
            match path {
                Some(p) => {
                    let _ = writeln!(out, "  [ok]      {:<helper_width$}  {}", name, p.display());
                }
                None => {
                    let _ = writeln!(
                        out,
                        "  [missing] {:<helper_width$}  not found on PATH",
                        name
                    );
                }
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
    } else if let Some(lib) = find_library(verb) {
        format!(
            "poet: `{}` (`{}`) is a Rust library crate, not a CLI binary.\n\n  {}\n  https://github.com/{}\n",
            lib.verb, lib.crate_name, lib.summary, lib.repo
        )
    } else {
        format!(
            "poet: unknown verb `{verb}` (`poet-{verb}` was not found on PATH).\n\nRun `poet list` to list built-in blocks and installed custom plugins.\n"
        )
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
    fn missing_verb_messages_are_self_teaching() {
        let starter = render_missing_verb("filter");
        assert!(starter.contains("poet-filter"));
        assert!(starter.contains("brew install chrysopoet/tap/poet-filter"));
        assert!(starter.contains("brew install chrysopoet/tap/poet"));

        let deeper = render_missing_verb("vm");
        assert!(deeper.contains("poet-vm"));
        assert!(deeper.contains("brew install chrysopoet/tap/poet-vm"));

        let agent = render_missing_verb("agent");
        assert!(agent.contains("poet-agent"));
        assert!(agent.contains("library crate"));
        assert!(agent.contains("https://github.com/chrysopoet/agent"));
        assert!(!agent.contains("brew install"));

        let seal = render_missing_verb("seal");
        assert!(seal.contains("poet-seal"));
        assert!(seal.contains("library crate"));
        assert!(seal.contains("https://github.com/chrysopoet/seal"));
        assert!(!seal.contains("brew install"));

        let unknown = render_missing_verb("widgets");
        assert!(unknown.contains("poet-widgets"));
        assert!(unknown.contains("poet list"));
    }

    #[test]
    fn doctor_reports_macos_arm64_helpers_and_unhealthy_when_empty() {
        let mac = Platform {
            os: "macos",
            arch: "aarch64",
        };
        let (json_out, code) = render_doctor(&[], mac, true);
        assert_eq!(code, EXIT_UNHEALTHY);
        assert!(json_out.contains("\"healthy\":false"));
        assert!(json_out.contains("\"os\":\"macos\",\"arch\":\"aarch64\""));
        assert!(json_out.contains("\"poet-sandbox-hook\""));
        assert!(json_out.contains("\"poet-sandbox-vm-runner\""));
        assert!(json_out.contains("\"poet-sandbox-cell\""));
        assert!(json_out.contains("\"poet-vm-runner\""));
        assert!(!json_out.contains("\"verb\":\"agent\""));

        let linux = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let (linux_json, _) = render_doctor(&[], linux, true);
        assert!(linux_json.contains("\"helpers\":[]"));
    }

    #[test]
    fn list_classifies_agent_and_seal_as_library_crates() {
        let text = render_list(&[], false);
        assert!(text.contains("[library crate: chrysopoet/agent]"), "{text}");
        assert!(text.contains("[library crate: chrysopoet/seal]"), "{text}");
        assert!(
            !text.contains("brew install chrysopoet/tap/poet-agent"),
            "{text}"
        );
        let status_cols: Vec<usize> = text
            .lines()
            .filter_map(|line| {
                line.find("[install:")
                    .or_else(|| line.find("[library crate:"))
            })
            .collect();
        assert!(!status_cols.is_empty(), "{text}");
        assert!(
            status_cols.iter().all(|&col| col == status_cols[0]),
            "misaligned status columns {status_cols:?} in:\n{text}"
        );

        let json = render_list(&[], true);
        assert!(!json.contains("\"verb\":\"agent\""), "{json}");
        assert!(
            json.contains(
                "\"crate\":\"poet-agent\",\"repo\":\"chrysopoet/agent\",\"ring\":\"go_deeper\""
            ),
            "{json}"
        );
        assert!(
            json.contains(
                "\"crate\":\"poet-seal\",\"repo\":\"chrysopoet/seal\",\"ring\":\"foundation\""
            ),
            "{json}"
        );
    }
}
