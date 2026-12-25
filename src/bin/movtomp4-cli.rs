//! Headless CLI binary for batch smart remuxing (`movtomp4-cli`).

use movtomp4::cli::{parse_cli_binary_args, run_cli, CliParseOutcome};

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();

    match parse_cli_binary_args(raw_args) {
        CliParseOutcome::Run(args) => {
            let code = run_cli(args);
            if code != 0 {
                std::process::exit(code);
            }
        }
        CliParseOutcome::PrintAndExit(text) => {
            println!("{text}");
        }
        CliParseOutcome::ErrorExit(err) => {
            eprintln!("[參數錯誤] {err}");
            std::process::exit(2);
        }
    }
}
