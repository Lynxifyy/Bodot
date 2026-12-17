use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = match bodot_main::parse_args(&args) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("bodot: {err}");
            return ExitCode::FAILURE;
        }
    };
    match bodot_main::run(&config) {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(err) => {
            eprintln!("bodot: {err:?}");
            ExitCode::FAILURE
        }
    }
}
