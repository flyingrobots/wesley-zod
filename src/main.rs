#![forbid(unsafe_code)]

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let types_module = match args.as_slice() {
        [flag, types_module] if flag == "--types-module" && !types_module.is_empty() => {
            types_module
        }
        [flag] if flag == "--help" || flag == "-h" => {
            println!("Usage: wesley-zod --types-module <module> < l1-ir.json");
            return Ok(());
        }
        _ => return Err("Usage: wesley-zod --types-module <module> < l1-ir.json".into()),
    };
    let ir = serde_json::from_reader(io::stdin().lock())?;
    io::stdout()
        .lock()
        .write_all(wesley_zod::emit_zod(&ir, types_module)?.as_bytes())?;
    Ok(())
}
