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
