use std::process::ExitCode;

fn main() -> ExitCode {
    spl::cli::main(std::env::args_os().skip(1).collect())
}
