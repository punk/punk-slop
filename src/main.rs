use std::process::ExitCode;

const USAGE: &str = "usage: punk anchor check [PATH]

PATH defaults to baseline/anchor.zon.
Exit status: 0 complete, 1 open fields, 2 error.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let path = match args.as_slice() {
        ["anchor", "check"] => "baseline/anchor.zon",
        ["anchor", "check", path] => path,
        ["-h" | "--help"] => {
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
