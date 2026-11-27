//! # Symbol Table
//!
//! The symbol table consists of all variables and objects defined throughout the entire program,
//! so when we reference a variable or object, applying Java's scoping rules, we know exactly
//! which entry in our symbol table is being referred to.

use std::collections::HashMap;

use crate::{
    ast::{Class, Type, Variable},
    semantic_analysis::error_log::{ErrorLog, SemanticError},
};

pub struct ClassInfo {
    id: String,
    super_id: Option<String>,
    fields: HashMap<String, TypeInfo>,
    methods: HashMap<String, MethodInfo>,
}

pub struct MethodInfo {
    id: String,
    return_type: TypeInfo,
    parameters: HashMap<String, TypeInfo>,
    variables: HashMap<String, TypeInfo>,
}

pub struct VariableInfo {
    id: String,
    ty: TypeInfo,
}

pub enum TypeInfo {
    Boolean,
    Integer,
    IntegerArray,
}

/// The symbol table is used to store variables and objects during AST traversal, and also lets us
/// resolve said variables and objects when performing program analysis.
pub struct SymbolTable {
    /// Maps the names of classes to the class information.
    class_table: HashMap<String, ClassInfo>,

    /// Used to store errors during the name resolution and type checking passes.
    error_log: ErrorLog,
}

/// Helper to convert the [`Type`] AST node to [`TypeInfo`] used by the symbol table.
fn to_type_info(ty: &Type) -> TypeInfo {
    match ty {
        Type::Boolean => TypeInfo::Boolean,
        Type::Integer => TypeInfo::Integer,
        Type::IntegerArray => TypeInfo::IntegerArray,
        _ => unreachable!("Variables cannot have the String type."),
    }
}

impl SymbolTable {
    /// Instantiate a new [`SymbolTable`].
    pub fn new(error_log: ErrorLog) -> SymbolTable {
        SymbolTable {
            class_table: HashMap::new(),
            error_log,
        }
    }

    /// Add a [`Class`] to the symbol table.
    ///
    /// To add a class with no errors, class, methods, and fields must be unique. Duplicates will
    /// not be added to the table. Instead, we will add an error to the `error_log`.
    ///
    /// Note that super classes are not necessarily in the table - after the name resolution pass,
    /// we'll check that all super classes exist, and that there are no cycles.
    pub fn add_class(&mut self, class_node: &Class) {
        if self.class_table.contains_key(class_node.name.as_str()) {
            self.error_log
                .add_error(SemanticError::DuplicateIdentifier, class_node.span.clone());
            return;
        }

        // Construct fields for `ClassInfo`.
        let id = class_node.name.to_string();
        let super_id = class_node.super_class.clone().map(|id| id.to_string());
        let mut fields = self.to_var_infos(&class_node.fields);
        let mut methods = HashMap::new();

        // Construct `MethodInfo` for each method.
        for method_node in class_node.methods.iter() {
            let id = method_node.name.to_string();
            let method_info = MethodInfo {
                id: id.clone(),
                return_type: to_type_info(&method_node.return_type),
                parameters: self.to_var_infos(&method_node.parameters),
                variables: self.to_var_infos(&method_node.variables),
            };

            // Make sure they're no duplicate method names.
            if methods.contains_key(&id) {
                self.error_log
                    .add_error(SemanticError::DuplicateIdentifier, method_node.span.clone());
            } else {
                methods.insert(id, method_info);
            }
        }

        let class_info = ClassInfo {
            id: id.clone(),
            super_id,
            fields,
            methods,
        };
        self.class_table.insert(id, class_info);
    }

    /// Helper method to convert a list of [`Variable`] AST nodes to variable information for the
    /// symbol table.
    fn to_var_infos(&mut self, variables: &[Variable]) -> HashMap<String, TypeInfo> {
        let mut var_infos: HashMap<String, TypeInfo> = HashMap::new();

        for var_node in variables.iter() {
            let id = var_node.name.to_string();
            let ty = to_type_info(&var_node.ty);

            if var_infos.contains_key(&id) {
                self.error_log
                    .add_error(SemanticError::DuplicateIdentifier, var_node.span.clone());
            } else {
                var_infos.insert(id, ty);
            }
        }

        var_infos
    }
}
