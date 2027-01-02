//! End-to-end integration tests for the `poet` binary using temporary fake `poet-*` executables.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "poet-cli-test-{label}-{}-{nanos}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp test dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(unix)]
fn write_executable(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    fs::write(&path, body).expect("write fake executable");
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).expect("chmod +x");
    path
}

fn poet_bin() -> &'static str {
    env!("CARGO_BIN_EXE_poet")
}

fn run_poet_with_bin_dir(bin_dir: &Path, args: &[&str]) -> Output {
    Command::new(poet_bin())
        .args(args)
        .env("POET_BIN_DIR", bin_dir)
        .output()
        .expect("run poet")
}

#[test]
fn version_flag_prints_poet_version() {
    let dir = TempDir::new("version");
    for flag in ["--version", "-V"] {
        let out = run_poet_with_bin_dir(dir.path(), &[flag]);
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("poet {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[cfg(unix)]
#[test]
fn starter_help_shows_five_verbs_and_live_install_status() {
    let dir = TempDir::new("starter-help");
    write_executable(dir.path(), "poet-filter", "#!/bin/sh\nexit 0\n");

    for args in [&[][..], &["--help"][..], &["-h"][..]] {
        let out = run_poet_with_bin_dir(dir.path(), args);
        assert!(out.status.success());
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("Start here (5 Starter Verbs):"), "{stdout}");
        for verb in ["sandbox", "filter", "fit", "eval", "proxy"] {
            assert!(stdout.contains(verb), "missing verb {verb} in:\n{stdout}");
        }
        assert!(
            stdout.contains("filter") && stdout.contains("[installed]"),
            "{stdout}"
        );
        assert!(
            stdout.contains("[install: brew install chrysopoet/tap/poet-sandbox]"),
            "{stdout}"
        );
        assert!(
            stdout.contains("Run 'poet list' to see engines, foundation tools, and custom plugins, or 'poet doctor' to check your setup."),
            "{stdout}"
        );
    }
}

#[cfg(unix)]
#[test]
fn dispatches_verb_forwards_args_stdin_and_exact_exit_code() {
    let dir = TempDir::new("dispatch");
    write_executable(
        dir.path(),
        "poet-filter",
        "#!/bin/sh\necho \"args:$*\"\ncat\nexit 42\n",
    );

    let mut child = Command::new(poet_bin())
        .args(["filter", "--budget", "500"])
        .env("POET_BIN_DIR", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn poet");

    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"hello from stdin\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();

    assert_eq!(out.status.code(), Some(42));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout, "args:--budget 500\nhello from stdin\n");
}

#[cfg(unix)]
#[test]
fn dispatches_via_path_when_poet_bin_dir_is_unset() {
    let dir = TempDir::new("path-dispatch");
    write_executable(dir.path(), "poet-custom", "#!/bin/sh\necho \"custom:$*\"\n");

    let current_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![dir.path().to_path_buf()];
    paths.extend(std::env::split_paths(&current_path));
    let joined = std::env::join_paths(paths).unwrap();

    let out = Command::new(poet_bin())
        .args(["custom", "one", "two"])
        .env_remove("POET_BIN_DIR")
        .env("PATH", joined)
        .output()
        .expect("run poet via PATH");

    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "custom:one two\n");
}

#[cfg(unix)]
#[test]
fn sandbox_double_dash_shortcut_prepends_run() {
    let dir = TempDir::new("sandbox-shortcut");
    write_executable(
        dir.path(),
        "poet-sandbox",
        "#!/bin/sh\nprintf '%s|' \"$@\"\n",
    );

    let shortcut = run_poet_with_bin_dir(dir.path(), &["sandbox", "--", "cargo", "test"]);
    assert!(shortcut.status.success());
    assert_eq!(
        String::from_utf8_lossy(&shortcut.stdout),
        "run|--|cargo|test|"
    );

    let passthrough = run_poet_with_bin_dir(dir.path(), &["sandbox", "diff", "--stat"]);
    assert!(passthrough.status.success());
    assert_eq!(String::from_utf8_lossy(&passthrough.stdout), "diff|--stat|");
}

#[test]
fn missing_verb_prints_install_hint_and_exits_127() {
    let dir = TempDir::new("missing");
    let out = run_poet_with_bin_dir(dir.path(), &["eval", "--help"]);
    assert_eq!(out.status.code(), Some(127));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("poet-eval"), "{stderr}");
    assert!(
        stderr.contains("brew install chrysopoet/tap/poet-eval"),
        "{stderr}"
    );
    assert!(
        stderr.contains("brew install chrysopoet/tap/poet"),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn list_shows_three_rings_library_crates_and_custom_plugins() {
    let dir = TempDir::new("list");
    write_executable(dir.path(), "poet-filter", "#!/bin/sh\nexit 0\n");
    write_executable(dir.path(), "poet-custom", "#!/bin/sh\nexit 0\n");
    // Non-executable file with poet- prefix must be ignored.
    fs::write(dir.path().join("poet-ignored"), "not executable").unwrap();
    // Internal helper binaries must not show up as custom plugins.
    for helper in [
        "poet-sandbox-hook",
        "poet-sandbox-vm-runner",
        "poet-sandbox-cell",
        "poet-sandbox-confine",
        "poet-vm-runner",
    ] {
        write_executable(dir.path(), helper, "#!/bin/sh\nexit 0\n");
    }

    let text = run_poet_with_bin_dir(dir.path(), &["list"]);
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("Ring 1"), "{stdout}");
    assert!(stdout.contains("Ring 2"), "{stdout}");
    assert!(stdout.contains("Ring 3"), "{stdout}");
    assert!(stdout.contains("poet-agent"), "{stdout}");
    assert!(
        stdout.contains("[library crate: chrysopoet/agent]"),
        "{stdout}"
    );
    assert!(stdout.contains("poet-seal"), "{stdout}");
    assert!(
        stdout.contains("[library crate: chrysopoet/seal]"),
        "{stdout}"
    );
    assert!(
        !stdout.contains("brew install chrysopoet/tap/poet-agent"),
        "{stdout}"
    );
    assert!(stdout.contains("Custom plugins"), "{stdout}");
    assert!(stdout.contains("custom"), "{stdout}");
    assert!(!stdout.contains("ignored"), "{stdout}");
    for helper_verb in [
        "sandbox-hook",
        "sandbox-vm-runner",
        "sandbox-cell",
        "sandbox-confine",
        "vm-runner",
    ] {
        assert!(
            !stdout.contains(helper_verb),
            "leaked {helper_verb} in:\n{stdout}"
        );
    }

    let json = run_poet_with_bin_dir(dir.path(), &["list", "--json"]);
    assert!(json.status.success());
    let j = String::from_utf8_lossy(&json.stdout);
    assert!(j.starts_with("{\"version\":"), "{j}");
    assert!(
        j.contains("\"verb\":\"filter\",\"binary\":\"poet-filter\""),
        "{j}"
    );
    assert!(!j.contains("\"verb\":\"agent\""), "{j}");
    assert!(j.contains("\"installed\":true"), "{j}");
    assert!(j.contains("\"crate\":\"poet-agent\""), "{j}");
    assert!(j.contains("\"crate\":\"poet-seal\""), "{j}");
    assert!(
        j.contains("\"verb\":\"custom\",\"binary\":\"poet-custom\""),
        "{j}"
    );
    assert!(!j.contains("poet-ignored"), "{j}");
    for helper in [
        "poet-sandbox-hook",
        "poet-sandbox-vm-runner",
        "poet-sandbox-cell",
        "poet-sandbox-confine",
        "poet-vm-runner",
    ] {
        assert!(!j.contains(helper), "leaked {helper} in:\n{j}");
    }
}

#[test]
fn library_only_verbs_explain_crate_and_exit_127() {
    let dir = TempDir::new("library-only");
    for (verb, crate_name, repo) in [
        ("agent", "poet-agent", "https://github.com/chrysopoet/agent"),
        ("seal", "poet-seal", "https://github.com/chrysopoet/seal"),
    ] {
        let out = run_poet_with_bin_dir(dir.path(), &[verb]);
        assert_eq!(out.status.code(), Some(127));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(crate_name), "{stderr}");
        assert!(stderr.contains("library crate"), "{stderr}");
        assert!(stderr.contains(repo), "{stderr}");
        assert!(!stderr.contains("brew install"), "{stderr}");
    }
}

#[test]
fn rejects_trailing_arguments_on_help_version_and_builtin_flags_with_exit_2() {
    let dir = TempDir::new("trailing-args");
    for args in [
        &["--help", "bogus"][..],
        &["-h", "bogus"][..],
        &["--version", "bogus"][..],
        &["-V", "bogus"][..],
        &["help", "fit", "bogus"][..],
        &["list", "--json", "bogus"][..],
        &["doctor", "--json", "bogus"][..],
    ] {
        let out = run_poet_with_bin_dir(dir.path(), args);
        assert_eq!(out.status.code(), Some(2), "expected exit 2 for {args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("unexpected argument `bogus`"),
            "unexpected stderr for {args:?}: {stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn help_subcommand_dispatches_verb_help() {
    let dir = TempDir::new("help-verb");
    write_executable(dir.path(), "poet-filter", "#!/bin/sh\necho \"args:$*\"\n");

    let out = run_poet_with_bin_dir(dir.path(), &["help", "filter"]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "args:--help\n");
}

#[cfg(unix)]
#[test]
fn doctor_text_and_json_report_health_and_exit_codes() {
    let empty = TempDir::new("doctor-empty");
    let unhealthy = run_poet_with_bin_dir(empty.path(), &["doctor", "--json"]);
    assert_eq!(unhealthy.status.code(), Some(1));
    let uj = String::from_utf8_lossy(&unhealthy.stdout);
    assert!(uj.contains("\"healthy\":false"), "{uj}");
    assert!(uj.contains("\"installed_count\":0"), "{uj}");

    let populated = TempDir::new("doctor-healthy");
    write_executable(populated.path(), "poet-sandbox", "#!/bin/sh\nexit 0\n");
    write_executable(populated.path(), "poet-sandbox-hook", "#!/bin/sh\nexit 0\n");

    let healthy = run_poet_with_bin_dir(populated.path(), &["doctor", "--json"]);
    assert_eq!(healthy.status.code(), Some(0));
    let hj = String::from_utf8_lossy(&healthy.stdout);
    assert!(hj.contains("\"healthy\":true"), "{hj}");
    assert!(hj.contains("\"installed_count\":1"), "{hj}");
    assert!(
        hj.contains(&format!("\"os\":\"{}\"", std::env::consts::OS)),
        "{hj}"
    );
    assert!(
        hj.contains(&format!("\"arch\":\"{}\"", std::env::consts::ARCH)),
        "{hj}"
    );
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert!(
            hj.contains("\"name\":\"poet-sandbox-hook\",\"reachable\":true"),
            "{hj}"
        );
    }

    let text = run_poet_with_bin_dir(populated.path(), &["doctor"]);
    assert_eq!(text.status.code(), Some(0));
    let t = String::from_utf8_lossy(&text.stdout);
    assert!(t.contains("Platform:"), "{t}");
    assert!(t.contains("[ok]      sandbox"), "{t}");
}
