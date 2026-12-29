use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: punk anchor check [PATH]

PATH defaults to baseline/anchor.zon.
Exit status: 0 complete, 1 open fields, 2 error.";

fn main() -> ExitCode {
    // `args` would panic on a path that is not UTF-8.
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let path = match args.as_slice() {
        [a, c] if a == "anchor" && c == "check" => Path::new("baseline/anchor.zon"),
        [a, c, path] if a == "anchor" && c == "check" => Path::new(path),
        [flag] if flag == "-h" || flag == "--help" => {
            return print(&format!("{USAGE}\n"), ExitCode::SUCCESS);
        }
        _ => {
            complain(USAGE);
            return ExitCode::from(2);
        }
    };

    let result = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|source| punk::anchor::check(&source));
    let path = path.display();
    match result {
        Ok(open) if open.is_empty() => print(&format!("{path}: complete\n"), ExitCode::SUCCESS),
        Ok(open) => {
            let mut report = format!("{path}: {} open\n", open.len());
            for field in open {
                report.push_str(&format!("  {field}\n"));
            }
            print(&report, ExitCode::FAILURE)
        }
        Err(e) => {
            complain(&format!("{path}: {e}"));
            ExitCode::from(2)
        }
    }
}

/// Writes to stdout and returns `status`. `println!` would panic, and so exit
/// with 101, if the reader is gone or the disk is full.
fn print(text: &str, status: ExitCode) -> ExitCode {
    match io::stdout().write_all(text.as_bytes()) {
        // A reader such as `head` may stop early; the result still stands.
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            complain(&format!("stdout: {e}"));
            ExitCode::from(2)
        }
        _ => status,
    }
}

/// Writes a line to stderr. `eprintln!` would panic, and so exit with 101.
fn complain(text: &str) {
    // There is nowhere left to report a failure; the exit status still stands.
    let _ = writeln!(io::stderr(), "{text}");
}
