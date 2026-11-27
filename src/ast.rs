//! Abstract Syntax Tree
//!
//! The types in this module mirror the MiniJava grammar: a [`Program`] is a
//! [`MainClass`] plus zero or more regular [`Class`]es, each class has fields
//! and methods, and method bodies are built from [`Statement`]s and
//! [`Expression`]s.

use crate::span::Span;

/// AST nodes that implement this have a `span` field.
pub trait HasSpan {
    fn span(&self) -> Span;
}

// Implement `HasSpan` for all AST nodes.
macro_rules! impl_has_span {
    ($($node:ty),*) => {
        $(impl HasSpan for $node {
            fn span(&self) -> Span {
                self.span.clone()
            }
        })*
    };
}

impl_has_span!(
    Program, MainClass, Class, Method, Variable, Expression, Statement
);

/// A complete MiniJava program: one main class followed by zero or more
/// regular classes.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub main: MainClass,
    pub classes: Vec<Class>,
    pub span: Span,
}

/// MiniJava's main class.
///
/// Every program has exactly one, containing a single `public static void
/// main(String[] args)` method whose body is a single statement.
#[derive(Clone, Debug, PartialEq)]
pub struct MainClass {
    pub name: Identifier,

    /// The single statement that forms the body of `main`.
    pub body: Statement,
    pub span: Span,
}

/// A class declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    pub name: Identifier,

    /// The explicit superclass, or `None` if the class has no `extends`.
    pub super_class: Option<Identifier>,

    pub fields: Vec<Variable>,
    pub methods: Vec<Method>,
    pub span: Span,
}

/// A method declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct Method {
    pub return_type: Type,
    pub name: Identifier,
    pub parameters: Vec<Variable>,

    /// Local variables declared at the top of the method body, distinct from
    /// [`parameters`](Self::parameters) and from the enclosing class's fields.
    pub variables: Vec<Variable>,

    pub body: Vec<Statement>,

    /// The expression returned by the method. MiniJava methods always end in
    /// a single `return` expression, so this is a required field.
    pub return_expression: Expression,
    pub span: Span,
}

/// A typed name binding used for fields, method parameters, and locals.
#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub ty: Type,
    pub name: Identifier,
    pub span: Span,
}

/// A MiniJava identifier.
///
/// Wrapping `String` in a newtype keeps identifiers from being mixed up with
/// arbitrary strings.
#[derive(Clone, Debug, PartialEq)]
pub struct Identifier(pub String);

impl ToString for Identifier {
    fn to_string(&self) -> String {
        self.0.to_string()
    }
}

impl Identifier {
    /// Construct an `Identifier` from anything convertible into a `String`.
    pub fn new(identifier: impl Into<String>) -> Self {
        Identifier(identifier.into())
    }

    /// Borrow the identifier as a `&str`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An expression - anything that evaluates to a value.
#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    pub kind: ExpressionKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExpressionKind {
    /// `left && right`
    And {
        left: Box<Expression>,
        right: Box<Expression>,
    },

    /// `array.length`
    ArrayLength { array: Box<Expression> },

    /// `array[index]`
    ArrayLookup {
        array: Box<Expression>,
        index: Box<Expression>,
    },

    /// A boolean literal: `true` or `false`.
    BooleanLiteral(bool),

    /// `receiver.method(args)`
    Call {
        receiver: Box<Expression>,
        method: Identifier,
        args: Vec<Expression>,
    },

    /// An expression wrapped with parenthesis.
    Group { expression: Box<Expression> },

    /// An identifier for variables, etc.
    Identifier(Identifier),

    /// An integer literal like `42`.
    IntegerLiteral(i64),

    /// `left < right`
    LessThan {
        left: Box<Expression>,
        right: Box<Expression>,
    },

    /// `left - right`
    Minus {
        left: Box<Expression>,
        right: Box<Expression>,
    },

    /// `new int[length]`
    NewArray { length: Box<Expression> },

    /// `new name()`
    NewObject { name: Identifier },

    /// `!operand`
    Not { operand: Box<Expression> },

    /// `left + right`
    Plus {
        left: Box<Expression>,
        right: Box<Expression>,
    },

    /// `this`
    This,

    /// `left * right`
    Times {
        left: Box<Expression>,
        right: Box<Expression>,
    },
}

/// A statement - anything that executes for its effect rather than producing
/// a value.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StatementKind {
    /// `array[index] = value`
    ArrayAssign {
        array: Identifier,
        index: Expression,
        value: Expression,
    },

    /// `target = value`
    Assign {
        target: Identifier,
        value: Expression,
    },

    /// A braced block: `{ stmt; stmt; ... }`.
    Block { statements: Vec<Statement> },

    /// `if (condition) then_branch else else_branch`. MiniJava requires the
    /// `else` branch so it is not optional.
    If {
        condition: Expression,
        then_branch: Box<Statement>,
        else_branch: Box<Statement>,
    },

    /// `System.out.println(expression)`
    Print { expression: Expression },

    /// `while (condition) body`
    While {
        condition: Expression,
        body: Box<Statement>,
    },
}

/// A MiniJava type.
#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    /// `boolean`
    Boolean,

    /// `String`. Only used as the elemtn type of `String[]` in `main`'s
    /// signature; not usable type elsewhere in MiniJava.
    String,

    /// `int[]`
    IntegerArray,

    /// `int`
    Integer,

    /// Class or object type.
    Identifier(Identifier),
}
