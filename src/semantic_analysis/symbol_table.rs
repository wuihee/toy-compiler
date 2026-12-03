//! # Symbol Table
//!
//! The symbol table consists of all variables and objects defined throughout the entire program,
//! so when we reference a variable or object, applying Java's scoping rules, we know exactly
//! which entry in our symbol table is being referred to.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use crate::{
    ast::{Class, Identifier, Method, Type, Variable},
    semantic_analysis::error_log::{ErrorLog, SemanticError},
};

/// Stores class information in the symbol table.
#[derive(Debug)]
pub struct ClassSymbol<'a> {
    id: String,
    super_id: Option<String>,
    fields: HashMap<String, VariableSymbol<'a>>,
    methods: HashMap<String, MethodSymbol<'a>>,
    ast: &'a Class,
}

/// Stores method information in the symbol table.
#[derive(Debug)]
pub struct MethodSymbol<'a> {
    id: String,
    return_type: TypeSymbol,
    parameters: HashMap<String, VariableSymbol<'a>>,
    variables: HashMap<String, VariableSymbol<'a>>,
    ast: &'a Method,
}

/// Stores variable information in the symbol table.
#[derive(Debug)]
pub struct VariableSymbol<'a> {
    id: String,
    ty: TypeSymbol,
    ast: &'a Variable,
}

/// Stores type information in the symbol table.
#[derive(Debug)]
pub enum TypeSymbol {
    Boolean,
    Integer,
    IntegerArray,
}

/// Easy conversion from the AST [`Type`] to the symbol table [`TypeSymbol`].
impl From<Type> for TypeSymbol {
    fn from(value: Type) -> Self {
        match value {
            Type::Boolean => TypeSymbol::Boolean,
            Type::Integer => TypeSymbol::Integer,
            Type::IntegerArray => TypeSymbol::IntegerArray,
            _ => unreachable!("Variables cannot have the String type."),
        }
    }
}

/// The symbol table is used to store variables and objects during AST traversal, and also lets us
/// resolve said variables and objects when performing program analysis.
#[derive(Debug)]
pub struct SymbolTable<'a> {
    /// Maps the names of classes to the class information.
    class_table: HashMap<String, ClassSymbol<'a>>,

    /// Used to store errors during the name resolution and type checking passes.
    error_log: ErrorLog,
}

impl<'a> SymbolTable<'a> {
    /// Instantiate a new [`SymbolTable`].
    pub fn new(error_log: ErrorLog) -> SymbolTable<'a> {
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
    pub fn add_class(&mut self, class_node: &'a Class) {
        if self.class_table.contains_key(class_node.name.as_str()) {
            self.error_log
                .add_error(SemanticError::DuplicateIdentifier, class_node.span.clone());
            return;
        }

        // Construct fields for `ClassInfo`.
        let id = class_node.name.to_string();
        let super_id = class_node.super_class.clone().map(|id| id.to_string());
        let mut fields = self.ast_to_variable_symbols(&class_node.fields);
        let mut methods = HashMap::new();

        // Construct `MethodInfo` for each method.
        for method_node in class_node.methods.iter() {
            let id = method_node.name.to_string();
            let method_info = MethodSymbol {
                id: id.clone(),
                return_type: method_node.return_type.clone().into(),
                parameters: self.ast_to_variable_symbols(&method_node.parameters),
                variables: self.ast_to_variable_symbols(&method_node.variables),
                ast: method_node,
            };

            // Make sure they're no duplicate method names.
            match methods.entry(id) {
                Entry::Occupied(_) => {
                    self.error_log
                        .add_error(SemanticError::DuplicateIdentifier, method_node.span.clone());
                }
                Entry::Vacant(entry) => {
                    entry.insert(method_info);
                }
            }
        }

        let class_info = ClassSymbol {
            id: id.clone(),
            super_id,
            fields,
            methods,
            ast: class_node,
        };
        self.class_table.insert(id, class_info);
    }

    /// Check that all super classes exist in the symbol table. This method should only be called
    /// after all classes in the AST are added.
    ///
    /// If a super class doesn't exist, an error is added to `error_log`.
    pub fn check_super_classes_exist(&mut self) {
        for class in self.class_table.values() {
            if let Some(super_id) = class.super_id.as_ref()
                && !self.class_table.contains_key(super_id)
            {
                self.error_log.add_error(
                    SemanticError::MissingSuperClass,
                    class.ast.name.span.clone(),
                );
            }
        }
    }

    /// Check if there are any inheritance cycles.
    ///
    /// # Post Conditions
    ///
    /// - All classes in an inheritance cycle will have errors recorded in `error_log`.
    pub fn check_inheritance_cycles(&mut self) {
        // Keep track of the classes we've already added to the `error_log` so we don't have
        // duplicate entries.
        let mut bad_classes = HashSet::new();

        // If there is a cycle, we log the first node we encounter that's part of the cycle.
        // So, if we iterate through all nodes, every node that's part of a cycle will be
        // encountered one or more times. Therefore, all of these nodes will be marked with errors.
        for class in self.class_table.values() {
            let mut visited = HashSet::new();
            let mut next_class = Some(&class.id);

            while let Some(identifier) = next_class {
                if visited.contains(identifier) && !bad_classes.contains(identifier) {
                    bad_classes.insert(identifier);
                    self.error_log
                        .add_error(SemanticError::InheritanceCycle, class.ast.name.span.clone());
                    break;
                }

                visited.insert(identifier);
                next_class = self
                    .class_table
                    .get(identifier)
                    .and_then(|class_symbol| class_symbol.super_id.as_ref());
            }
        }
    }

    /// Helper method to convert a list of [`Variable`] AST nodes to variable information for the
    /// symbol table.
    fn ast_to_variable_symbols(
        &mut self,
        variables: &'a [Variable],
    ) -> HashMap<String, VariableSymbol<'a>> {
        let mut var_infos = HashMap::new();

        for var_node in variables.iter() {
            let id = var_node.name.to_string();
            let ty: TypeSymbol = var_node.ty.clone().into();

            match var_infos.entry(id.clone()) {
                Entry::Occupied(_) => {
                    self.error_log
                        .add_error(SemanticError::DuplicateIdentifier, var_node.span.clone());
                }
                Entry::Vacant(entry) => {
                    entry.insert(VariableSymbol {
                        id,
                        ty,
                        ast: var_node,
                    });
                }
            }
        }

        var_infos
    }
}
