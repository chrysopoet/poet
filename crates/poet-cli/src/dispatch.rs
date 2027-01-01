//! CLI argument parsing, `PATH` executable discovery, and process execution.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command as ProcessCommand;

use crate::catalog::{find_block, Plugin, KNOWN_HELPERS};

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
        "-h" | "--help" => parse_no_args(&first, &rest, Action::StarterHelp),
        "help" => match rest.as_slice() {
            [] => Action::StarterHelp,
            [v] if is_valid_verb(v) => Action::Dispatch {
                verb: v.clone(),
                args: vec!["--help".into()],
            },
            [v, extra, ..] if is_valid_verb(v) => {
                Action::UsageError(format!("unexpected argument `{extra}` for `poet help {v}`"))
            }
            [other, ..] => Action::UsageError(format!("invalid verb `{other}`")),
        },
        "-V" | "--version" => parse_no_args(&first, &rest, Action::Version),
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

fn parse_no_args(cmd: &str, rest: &[String], action: Action) -> Action {
    match rest {
        [] => action,
        [other, ..] => {
            Action::UsageError(format!("unexpected argument `{other}` for `poet {cmd}`"))
        }
    }
}

fn parse_json_flag(cmd: &str, rest: &[String], build: impl FnOnce(bool) -> Action) -> Action {
    match rest {
        [] => build(false),
        [flag] if flag == "--json" => build(true),
        [flag, extra, ..] if flag == "--json" => Action::UsageError(format!(
            "unexpected argument `{extra}` for `poet {cmd}` (supported: --json)"
        )),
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
        .map(|raw| {
            env::split_paths(raw)
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_top_level_commands() {
        assert_eq!(parse_args::<_, &str>([]), Action::StarterHelp);
        assert_eq!(parse_args(["--help"]), Action::StarterHelp);
        assert_eq!(parse_args(["-h"]), Action::StarterHelp);
        assert_eq!(parse_args(["help"]), Action::StarterHelp);
        assert_eq!(
            parse_args(["help", "fit"]),
            Action::Dispatch {
                verb: "fit".into(),
                args: vec!["--help".into()],
            }
        );
        assert_eq!(parse_args(["-V"]), Action::Version);
        assert_eq!(parse_args(["--version"]), Action::Version);
        assert_eq!(parse_args(["--all"]), Action::List { json: false });
        assert_eq!(parse_args(["list"]), Action::List { json: false });
        assert_eq!(parse_args(["list", "--json"]), Action::List { json: true });
        assert_eq!(parse_args(["doctor"]), Action::Doctor { json: false });
        assert_eq!(
            parse_args(["doctor", "--json"]),
            Action::Doctor { json: true }
        );
    }

    #[test]
    fn rejects_trailing_arguments_on_help_version_and_json_flags() {
        for argv in [
            vec!["--help", "bogus"],
            vec!["-h", "bogus"],
            vec!["--version", "bogus"],
            vec!["-V", "bogus"],
            vec!["help", "fit", "bogus"],
            vec!["help", "--bad"],
            vec!["help", "../sh", "bogus"],
            vec!["list", "--json", "bogus"],
            vec!["--all", "--json", "bogus"],
            vec!["doctor", "--json", "bogus"],
        ] {
            assert!(
                matches!(parse_args(argv.clone()), Action::UsageError(_)),
                "expected UsageError for {argv:?}"
            );
        }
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
        assert!(matches!(
            parse_args(["doctor", "--unknown"]),
            Action::UsageError(_)
        ));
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
}
