use clap::Parser;
use toy_compiler::cli::{Cli, Command};

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Scan(args) => toy_compiler::scan_file(&args.file).expect("Failed to read file."),
        Command::Parse(args) => {
            toy_compiler::parse_file(&args.file).expect("Failed to parse file.")
        }
        Command::Semantic(args) => {
            toy_compiler::analyze_file(&args.file).expect("Failed to perform semantic analysis.")
        }
    }
}
