#![forbid(unsafe_code)]

//! Independent Wesley lowerer and TypeScript emitter for the test witnesses.

use std::io::{self, Write};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let mut output = io::stdout().lock();
    match args.as_slice() {
        [format, input] if format == "ir" => {
            let document = wesley_core::lower_schema_sdl(&fs::read_to_string(input)?)?;
            serde_json::to_writer(&mut output, &document)?;
        }
        [format, input] if format == "typescript" => {
            let document = serde_json::from_slice(&fs::read(input)?)?;
            output.write_all(wesley_emit_typescript::emit_typescript(&document).as_bytes())?;
        }
        _ => return Err("Usage: cargo run --example reference -- <ir|typescript> <input>".into()),
    }
    output.flush()?;
    Ok(())
}
