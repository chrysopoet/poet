//! Built-in catalog of Chrysopoet CLI blocks, library crates, helpers, and platform info.

use std::env;
use std::path::PathBuf;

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

/// Built-in library-only Chrysopoet crate metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Library {
    pub verb: &'static str,
    pub crate_name: &'static str,
    pub repo: &'static str,
    pub ring: Ring,
    pub summary: &'static str,
}

const fn library(
    verb: &'static str,
    crate_name: &'static str,
    repo: &'static str,
    ring: Ring,
    summary: &'static str,
) -> Library {
    Library {
        verb,
        crate_name,
        repo,
        ring,
        summary,
    }
}

/// All built-in CLI blocks across the 3 rings.
pub const BLOCKS: &[Block] = &[
    // Ring 1 — Start here (5 Starter Verbs)
    block(
        "sandbox",
        "poet-sandbox",
        "chrysopoet/sandbox",
        Ring::StartHere,
        "Run coding agents and commands in an isolated local sandbox",
        "chrysopoet/tap/poet-sandbox",
    ),
    block(
        "filter",
        "poet-filter",
        "chrysopoet/filter",
        Ring::StartHere,
        "Compress command output for LLMs while keeping every failure",
        "chrysopoet/tap/poet-filter",
    ),
    block(
        "fit",
        "poet-fit",
        "chrysopoet/fit",
        Ring::StartHere,
        "Predict local model RAM and KV-cache fit for your hardware",
        "chrysopoet/tap/poet-fit",
    ),
    block(
        "eval",
        "poet-eval",
        "chrysopoet/eval",
        Ring::StartHere,
        "Run reproducible local benchmarks with statistical comparisons",
        "chrysopoet/tap/poet-eval",
    ),
    block(
        "proxy",
        "poet-proxy",
        "chrysopoet/proxy",
        Ring::StartHere,
        "Secret-substituting egress allowlist proxy for agents",
        "chrysopoet/tap/poet-proxy",
    ),
    // Ring 2 — Go deeper
    block(
        "vm",
        "poet-vm",
        "chrysopoet/vm",
        Ring::GoDeeper,
        "No-guest-kernel Linux process VM",
        "chrysopoet/tap/poet-vm",
    ),
    block(
        "budget",
        "poet-budget",
        "chrysopoet/budget",
        Ring::GoDeeper,
        "Machine-wide cooperative memory and disk admission permits",
        "chrysopoet/tap/poet-budget",
    ),
    // Ring 3 — Foundation
    block(
        "workspace",
        "poet-workspace",
        "chrysopoet/workspace",
        Ring::Foundation,
        "Cross-tool project workspaces and process-safe holds",
        "chrysopoet/tap/poet-workspace",
    ),
    block(
        "proc",
        "poet-proc",
        "chrysopoet/proc",
        Ring::Foundation,
        "Cross-platform process-tree supervision and memory tracking",
        "chrysopoet/tap/poet-proc",
    ),
];

/// All built-in library-only crates across the 3 rings.
pub const LIBRARIES: &[Library] = &[
    // Ring 2 — Go deeper
    library(
        "agent",
        "poet-agent",
        "chrysopoet/agent",
        Ring::GoDeeper,
        "Verified local coding-agent loop (Rust library crate)",
    ),
    // Ring 3 — Foundation
    library(
        "seal",
        "poet-seal",
        "chrysopoet/seal",
        Ring::Foundation,
        "Hash-chained Ed25519 + ML-DSA-65 signed audit records (Rust library crate)",
    ),
];

pub(crate) const KNOWN_HELPERS: &[&str] = &[
    "sandbox-hook",
    "sandbox-vm-runner",
    "sandbox-cell",
    "sandbox-confine",
    "vm-runner",
];
pub(crate) const MACOS_ARM64_HELPERS: &[&str] = &[
    "poet-sandbox",
    "poet-sandbox-hook",
    "poet-sandbox-vm-runner",
    "poet-sandbox-cell",
    "poet-vm",
    "poet-vm-runner",
];

pub fn find_block(verb: &str) -> Option<&'static Block> {
    BLOCKS.iter().find(|b| b.verb == verb)
}

pub fn find_library(verb: &str) -> Option<&'static Library> {
    LIBRARIES.iter().find(|l| l.verb == verb)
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
