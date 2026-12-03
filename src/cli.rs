//! # CLI
//!
//! Defines CLI commands for the program.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// Represents the top-level CLI entry point.
#[derive(Parser)]
#[command(about = "Demonstrates features of the toy compiler.")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// Input arguments for the different compiler commands.
#[derive(Args)]
pub struct InputArgs {
    /// Input source file.
    #[arg(value_name = "FILE", help = "Input source file.")]
    pub file: PathBuf,
}

/// Represents the different commands for the toy compiler.
#[derive(Subcommand)]
pub enum Command {
    /// Scans and outputs the token of a MiniJava program.
    Scan(InputArgs),

    /// Parsers a MiniJava program into an AST.
    Parse(InputArgs),

    /// Performs semantic analysis on a MiniJava program.
    Semantic(InputArgs),
}
