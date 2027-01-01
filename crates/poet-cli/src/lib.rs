//! Thin front-door dispatcher for the Chrysopoet (`poet`) building-block family.
//!
//! Zero external dependencies and zero domain logic: `poet` discovers and invokes
//! `poet-<verb>` executables on `PATH` (or `POET_BIN_DIR` when set), renders the
//! 5-verb starter toolbar and 3-ring catalog, and runs `doctor` environment checks.

mod catalog;
mod dispatch;
mod render;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EXIT_OK: i32 = 0;
pub const EXIT_UNHEALTHY: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_EXEC_FAILED: i32 = 126;
pub const EXIT_NOT_FOUND: i32 = 127;

pub use catalog::{
    find_block, find_library, Block, Library, Platform, Plugin, Ring, BLOCKS, LIBRARIES,
};
pub use dispatch::{
    discover_custom_plugins, exec_or_spawn, find_executable, parse_args, rewrite_verb_args,
    search_dirs_env, search_dirs_from, spawn_and_wait, Action,
};
pub use render::{
    render_doctor, render_list, render_missing_verb, render_starter_help, write_text,
};
