use std::process::ExitCode;

fn main() -> anyhow::Result<ExitCode> {
    aplint::run_cli(std::env::args_os().skip(1)).map(ExitCode::from)
}
