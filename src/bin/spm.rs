use std::process::ExitCode;

fn main() -> ExitCode {
    spl::spm::main(std::env::args_os().skip(1).collect())
}
