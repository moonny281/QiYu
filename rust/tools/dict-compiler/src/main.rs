use std::env;
use std::path::PathBuf;

use ime_dict::builder::build_imedict;
use ime_dict::importers::import_auto;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("Usage: dict-compiler <input.(yaml|scel|txt)> <output.imedict>");
        std::process::exit(1);
    }
    let input = PathBuf::from(&args[1]);
    let output = PathBuf::from(&args[2]);
    let entries = import_auto(&input).expect("failed to parse input dictionary");
    let count = build_imedict(&entries, &output).expect("failed to compile .imedict");
    println!("Compiled {} entries -> {}", count, output.display());
}
