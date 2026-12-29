use std::ffi::OsString;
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
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    let result = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|source| punk::anchor::check(&source));
    let path = path.display();
    match result {
        Ok(open) if open.is_empty() => {
            println!("{path}: complete");
            ExitCode::SUCCESS
        }
        Ok(open) => {
            println!("{path}: {} open", open.len());
            for field in open {
                println!("  {field}");
            }
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::from(2)
        }
    }
}
