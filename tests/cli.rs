use std::process::{Command, Stdio};

#[test]
fn closed_stdout_keeps_the_exit_status() {
    for (args, status) in [(&["anchor", "check"][..], 1), (&["--help"][..], 0)] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_punk"))
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // Close the read end before the child writes.
        drop(child.stdout.take());
        assert_eq!(child.wait().unwrap().code(), Some(status), "{args:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn full_stderr_keeps_the_exit_status() {
    // Every write to `/dev/full` fails.
    let full = std::fs::File::options()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_punk"))
        .stderr(full)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}
