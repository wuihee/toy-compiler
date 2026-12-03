//! # Semantic Analysis
//!
//! Performs semantic analysis on a MiniJava abstract syntax tree (AST). This includes name
//! resolution and type checking.

#![allow(unused)]

use crate::{
    ast::Program,
    semantic_analysis::{error_log::ErrorLog, symbol_table::SymbolTable},
};
mod error_log;
mod symbol_table;

/// Orchestrates the name resolution pass and builds the symbol table.
pub fn name_resolution(ast: &Program) -> SymbolTable<'_> {
    let error_log = ErrorLog::new();
    let mut symbol_table = SymbolTable::new(error_log);

    for class in ast.classes.iter() {
        symbol_table.add_class(class);
    }

    symbol_table.check_super_classes_exist();
    symbol_table.check_inheritance_cycles();

    symbol_table
}
