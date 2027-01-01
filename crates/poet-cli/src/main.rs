//! Entry point for the `poet` front-door CLI binary.

use std::env;
use std::io;
use std::process::ExitCode;

use poet_cli::{
    exec_or_spawn, find_executable, parse_args, render_doctor, render_list, render_missing_verb,
    render_starter_help, search_dirs_env, write_text, Action, Platform, EXIT_EXEC_FAILED,
    EXIT_NOT_FOUND, EXIT_OK, EXIT_USAGE, VERSION,
};

fn main() -> ExitCode {
    let dirs = search_dirs_env();
    let code = match parse_args(env::args().skip(1)) {
        Action::StarterHelp => {
            write_text(io::stdout(), &render_starter_help(&dirs));
            EXIT_OK
        }
        Action::Version => {
            write_text(io::stdout(), &format!("poet {VERSION}\n"));
            EXIT_OK
        }
        Action::List { json } => {
            write_text(io::stdout(), &render_list(&dirs, json));
            EXIT_OK
        }
        Action::Doctor { json } => {
            let (out, code) = render_doctor(&dirs, Platform::current(), json);
            write_text(io::stdout(), &out);
            code
        }
        Action::UsageError(msg) => {
            write_text(io::stderr(), &format!("poet: {msg}\n"));
            EXIT_USAGE
        }
        Action::Dispatch { verb, args } => {
            let binary_name = format!("poet-{verb}");
            match find_executable(&binary_name, &dirs) {
                Some(path) => match exec_or_spawn(&path, &args) {
                    Ok(status) => status,
                    Err(err) => {
                        write_text(
                            io::stderr(),
                            &format!("poet: failed to execute `{}`: {err}\n", path.display()),
                        );
                        EXIT_EXEC_FAILED
                    }
                },
                None => {
                    write_text(io::stderr(), &render_missing_verb(&verb));
                    EXIT_NOT_FOUND
                }
            }
        }
    };
    ExitCode::from(code as u8)
}
