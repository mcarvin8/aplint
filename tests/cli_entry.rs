//! The CLI can be called repeatedly by a host without terminating it.
use aplint::run_cli;
use std::process::Command;

const BAD: &str = "tests/fixtures/rules/AL401.cls";

#[test]
fn host_recovers_from_invalid_arguments_and_errors() {
    assert_eq!(run_cli(["--invalid-option"]).unwrap(), 2);
    assert_eq!(run_cli(["--version"]).unwrap(), 0);
    assert_eq!(run_cli(["rules", "--help"]).unwrap(), 0);
    let error = run_cli(["check", "--isolated", "--select", "UnknownRule"]).unwrap_err();
    assert!(error.to_string().contains("unknown rule selector"));
    let args = ["check", BAD, "--isolated", "--select", "AL401"];
    assert_eq!(run_cli(args).unwrap(), 1);
    assert_eq!(run_cli(args.into_iter().chain(["--exit-zero"])).unwrap(), 0);
    assert_eq!(
        run_cli([
            "check",
            "tests/fixtures/Clean.cls",
            "--isolated",
            "--select",
            "AL401"
        ])
        .unwrap(),
        0
    );
}

#[test]
fn executable_preserves_output_streams_and_status() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_aplint"))
            .args(args)
            .output()
            .unwrap()
    };
    let rules = run(&["rules", "--isolated", "--select", "AL401"]);
    assert!(rules.status.success());
    assert!(rules.stderr.is_empty());
    let text = String::from_utf8(rules.stdout).unwrap();
    assert_eq!(text.lines().next(), Some("errorprone"));
    assert!(text.contains("EmptyCatchBlock"));
    assert_eq!(text.lines().count(), 2);

    let check = run(&["check", BAD, "--isolated", "--select", "AL401"]);
    assert_eq!(check.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(check.stdout)
            .unwrap()
            .matches("[EmptyCatchBlock]")
            .count(),
        2
    );
    assert_eq!(
        String::from_utf8(check.stderr).unwrap().trim(),
        "Found 2 issue(s) in 1 file(s)."
    );

    let invalid = run(&["--invalid-option"]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(invalid.stdout.is_empty());
    assert!(
        String::from_utf8(invalid.stderr)
            .unwrap()
            .contains("--invalid-option")
    );
}
