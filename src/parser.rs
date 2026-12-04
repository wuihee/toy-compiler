//! # Parser
//!
//! This module takes a stream of [`Token`]s, and transforms them into an AST.
//!
//! ## Resources
//!
//! - [Simple but Powerful Pratt Parsing](https://matklad.github.io/2020/04/13/simple-but-powerful-pratt-parsing.html)

mod binding_powers;
pub mod errors;

#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use crate::{
    ast::{
        Class, Expression, ExpressionKind, Identifier, MainClass, Method, Program, Statement,
        StatementKind, Type, Variable,
    },
    lexer::{
        Lexer,
        token::{Token, TokenKind},
    },
    parser::errors::ParseError,
    span::Span,
};

/// This struct transforms a stream of [`Token`]s into an AST.
pub struct Parser<'a> {
    /// A [`Lexer`] containing the stream of [`Token`]s from program.
    lexer: Lexer<'a>,

    /// When we peek or consume, fill this buffer from `lexer`.
    lookahead: VecDeque<Token>,
}

impl<'a> Parser<'a> {
    /// Instantiate a new [`Parser`].
    ///
    /// # Arguments
    ///
    /// - `lexer`: A [`Lexer`] holding the [`Token`]s from a MiniJava program.
    pub fn new(lexer: Lexer) -> Parser {
        Parser {
            lexer,
            lookahead: VecDeque::new(),
        }
    }

    /// Transforms a stream of [`Token`]s into an AST with a root of [`Program`].
    ///
    /// Pre: lexer.peek() in FIRST(P).
    /// Post: All tokens in P consumed.
    ///
    /// # Example
    ///
    /// ```rust
    /// use indoc::indoc;
    ///
    /// use toy_compiler::{lexer::Lexer, parser::Parser};
    ///
    /// let source = indoc! {"
    ///     class Main {
    ///         public static void main(String[] args) {
    ///             System.out.println(1);
    ///         }
    ///     }
    ///
    ///     class Foo {}
    /// "};
    /// let mut parser = Parser::new(Lexer::new(source));
    /// let program = parser.parse();
    /// ```
    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let start = self.lexer.get_position();
        let main = self.parse_main_class()?;
        let mut classes = Vec::<Class>::new();

        while self.peek_next().kind == TokenKind::Class {
            classes.push(self.parse_class()?);
        }

        self.eat(TokenKind::Eof)?;

        let end = self.lexer.get_position();
        let span = Span::new(start, end);

        Ok(Program {
            main,
            classes,
            span,
        })
    }

    fn parse_main_class(&mut self) -> Result<MainClass, ParseError> {
        let class = self.eat(TokenKind::Class)?;
        let start = class.span.start;
        let name = self.eat_identifier()?;
        self.eat(TokenKind::LeftBrace)?;
        self.eat(TokenKind::Public)?;
        self.eat(TokenKind::Static)?;
        self.eat(TokenKind::Void)?;
        self.eat(TokenKind::Main)?;
        self.eat(TokenKind::LeftParenthesis)?;
        self.eat(TokenKind::String)?;
        self.eat(TokenKind::LeftBracket)?;
        self.eat(TokenKind::RightBracket)?;
        self.eat_identifier()?;
        self.eat(TokenKind::RightParenthesis)?;
        self.eat(TokenKind::LeftBrace)?;
        let body = self.parse_statement()?;
        self.eat(TokenKind::RightBrace)?;
        self.eat(TokenKind::RightBrace)?;

        let end = self.lexer.get_position();
        let span = Span::new(start, end);

        Ok(MainClass { name, body, span })
    }

    fn parse_class(&mut self) -> Result<Class, ParseError> {
        let class = self.eat(TokenKind::Class)?;
        let start = class.span.start;
        let name = self.eat_identifier()?;

        let mut super_class = None;
        if self.eat(TokenKind::Extends).is_ok() {
            super_class = Some(self.eat_identifier()?);
        }

        self.eat(TokenKind::LeftBrace)?;

        let mut fields = Vec::<Variable>::new();
        while self.is_peek_type() {
            fields.push(self.parse_variable()?);
        }

        let mut methods = Vec::<Method>::new();
        while self.peek_next().kind == TokenKind::Public {
            methods.push(self.parse_method()?);
        }

        self.eat(TokenKind::RightBrace)?;

        let end = self.lexer.get_position();
        let span = Span::new(start, end);

        Ok(Class {
            name,
            super_class,
            fields,
            methods,
            span,
        })
    }

    fn parse_method(&mut self) -> Result<Method, ParseError> {
        let public = self.eat(TokenKind::Public)?;
        let start = public.span.start;
        let return_type = self.parse_type()?;
        let name = self.eat_identifier()?;
        self.eat(TokenKind::LeftParenthesis)?;

        // Method parameters.
        let mut parameters = Vec::<Variable>::new();
        if self.peek_next().kind != TokenKind::RightParenthesis {
            loop {
                let start = self.peek_next().span.start;
                let parameter_type = self.parse_type()?;
                let parameter_name = self.eat_identifier()?;
                let end = self.lexer.get_position();
                let span = Span::new(start, end);
                let parameter = Variable {
                    ty: parameter_type,
                    name: parameter_name,
                    span,
                };
                parameters.push(parameter);

                if self.eat(TokenKind::Comma).is_err() {
                    break;
                }
            }
        }

        self.eat(TokenKind::RightParenthesis)?;
        self.eat(TokenKind::LeftBrace)?;

        // Variable declarations.
        let mut variables = Vec::<Variable>::new();
        while self.is_peek_type() {
            variables.push(self.parse_variable()?);
        }

        // Method body.
        let mut body = Vec::<Statement>::new();
        while self.peek_next().kind != TokenKind::Return {
            body.push(self.parse_statement()?);
        }

        // Return.
        self.eat(TokenKind::Return)?;
        let return_expression = self.parse_expression()?;
        self.eat(TokenKind::Semicolon)?;
        self.eat(TokenKind::RightBrace)?;

        let end = self.lexer.get_position();
        let span = Span::new(start, end);

        Ok(Method {
            return_type,
            name,
            parameters,
            variables,
            body,
            return_expression,
            span,
        })
    }

    fn parse_variable(&mut self) -> Result<Variable, ParseError> {
        let start = self.peek_next().span.start;
        let ty = self.parse_type()?;
        let name = self.eat_identifier()?;
        self.eat(TokenKind::Semicolon)?;

        let end = self.lexer.get_position();
        let span = Span::new(start, end);

        Ok(Variable { ty, name, span })
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        let token = self.peek_next();

        Ok(match token.kind {
            // `boolean`
            TokenKind::Boolean => {
                self.eat_next();
                Type::Boolean
            }

            TokenKind::Int => {
                self.eat_next();

                match self.peek_next().kind {
                    // `int[]`
                    TokenKind::LeftBracket => {
                        self.eat(TokenKind::LeftBracket)?;
                        self.eat(TokenKind::RightBracket)?;

                        Type::IntegerArray
                    }

                    // `int`
                    _ => Type::Integer,
                }
            }

            // Some class name. E.g. `Foo`.
            TokenKind::Identifier(_) => {
                let identifier = self.eat_identifier()?;

                Type::Identifier(identifier)
            }

            _ => {
                return Err(ParseError::UnexpectedToken {
                    kind: token.kind.clone(),
                    expected: String::from("a type"),
                    span: token.span.clone(),
                });
            }
        })
    }

    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        let token = self.peek_next();
        let start = token.span.start;

        match &token.kind {
            // "{" ( Statement )* "}"
            TokenKind::LeftBrace => {
                self.eat(TokenKind::LeftBrace)?;

                let mut statements = Vec::new();

                // Parse statements until we see a closing '}'.
                while self.peek_next().kind != TokenKind::RightBrace {
                    statements.push(self.parse_statement()?);
                }

                self.eat(TokenKind::RightBrace)?;

                Ok(Statement {
                    kind: StatementKind::Block { statements },
                    span: Span::new(start, self.lexer.get_position()),
                })
            }

            // "if" "(" Expression ")" Statement "else" Statement
            TokenKind::If => {
                self.eat(TokenKind::If)?;
                self.eat(TokenKind::LeftParenthesis)?;
                let condition = self.parse_expression()?;
                self.eat(TokenKind::RightParenthesis)?;
                let then_branch = Box::new(self.parse_statement()?);
                self.eat(TokenKind::Else)?;
                let else_branch = Box::new(self.parse_statement()?);

                Ok(Statement {
                    kind: StatementKind::If {
                        condition,
                        then_branch,
                        else_branch,
                    },
                    span: Span::new(start, self.lexer.get_position()),
                })
            }

            // "while" "(" Expression ")" Statement
            TokenKind::While => {
                self.eat(TokenKind::While)?;
                self.eat(TokenKind::LeftParenthesis)?;
                let condition = self.parse_expression()?;
                self.eat(TokenKind::RightParenthesis)?;
                let body = Box::new(self.parse_statement()?);

                Ok(Statement {
                    kind: StatementKind::While { condition, body },
                    span: Span::new(start, self.lexer.get_position()),
                })
            }

            // "System.out.println" "(" Expression ")" ";"
            TokenKind::SystemOutPrintln => {
                self.eat(TokenKind::SystemOutPrintln)?;
                self.eat(TokenKind::LeftParenthesis)?;
                let expression = self.parse_expression()?;
                self.eat(TokenKind::RightParenthesis)?;
                self.eat(TokenKind::Semicolon)?;

                Ok(Statement {
                    kind: StatementKind::Print { expression },
                    span: Span::new(start, self.lexer.get_position()),
                })
            }

            TokenKind::Identifier(_) => {
                let identifier = self.eat_identifier()?;
                let token = self.eat_next();

                match token.kind {
                    // Identifier "=" Expression ";"
                    TokenKind::Equal => {
                        let value = self.parse_expression()?;
                        self.eat(TokenKind::Semicolon)?;

                        Ok(Statement {
                            kind: StatementKind::Assign {
                                target: identifier,
                                value,
                            },
                            span: Span::new(start, self.lexer.get_position()),
                        })
                    }

                    // Identifier "[" Expression "]" "=" Expression ";"
                    TokenKind::LeftBracket => {
                        let index = self.parse_expression()?;
                        self.eat(TokenKind::RightBracket)?;
                        self.eat(TokenKind::Equal)?;
                        let value = self.parse_expression()?;
                        self.eat(TokenKind::Semicolon)?;

                        Ok(Statement {
                            kind: StatementKind::ArrayAssign {
                                array: identifier,
                                index,
                                value,
                            },
                            span: Span::new(start, self.lexer.get_position()),
                        })
                    }

                    _ => Err(ParseError::UnexpectedToken {
                        kind: token.kind.clone(),
                        expected: String::from("assignment or array assignment"),
                        span: token.span.clone(),
                    }),
                }
            }

            _ => Err(ParseError::UnexpectedToken {
                kind: token.kind.clone(),
                expected: String::from("a MiniJava statement"),
                span: token.span.clone(),
            }),
        }
    }

    fn parse_expression(&mut self) -> Result<Expression, ParseError> {
        self.parse_expression_bp(0)
    }

    /// Handles expressions that require precedence with Pratt Parsing.
    ///
    /// Our goal is to build an AST - concretely, this will be an [`Expression']. The core of this
    /// algorithm are assigning binding powers to operators which determine their precedence. A
    /// token will get "pulled" towards the operator with a higher binding power when building the
    /// AST.
    ///
    /// 1. Initialize LHS. We could encounter a prefix operator here, but we simply build our
    ///    tree and recurse.
    /// 2. Start looping and processing operators.
    /// 3. If the LHS is getting pulled towards the operator, we consume it, update the tree
    ///    (recursing) if necessary, and repeat.
    /// 4. If we're getting pulled away from the operator, return our current tree (i.e. `lhs`).
    ///    In the big picture, this means we've completed building the subtree that will likely
    ///    end up as the right subtree of the previous frame which called us.
    fn parse_expression_bp(&mut self, min_bp: u8) -> Result<Expression, ParseError> {
        let token = self.eat_next();

        let mut lhs = match token.kind {
            TokenKind::IntegerLiteral(value) => Expression {
                kind: ExpressionKind::IntegerLiteral(value),
                span: token.span,
            },
            TokenKind::BooleanLiteral(value) => Expression {
                kind: ExpressionKind::BooleanLiteral(value),
                span: token.span,
            },
            TokenKind::Identifier(value) => Expression {
                kind: ExpressionKind::Identifier(Identifier {
                    name: value,
                    span: token.span.clone(),
                }),
                span: token.span,
            },
            TokenKind::This => Expression {
                kind: ExpressionKind::This,
                span: token.span,
            },

            TokenKind::New => {
                match self.peek_next().kind {
                    // "new" "int" "[" Expression "]"
                    TokenKind::Int => {
                        self.eat(TokenKind::Int)?;
                        self.eat(TokenKind::LeftBracket)?;

                        // Binding power of 0 because this is array instantiation.
                        let length = Box::new(self.parse_expression_bp(0)?);
                        self.eat(TokenKind::RightBracket)?;

                        Expression {
                            kind: ExpressionKind::NewArray { length },
                            span: Span::new(token.span.start, self.lexer.get_position()),
                        }
                    }

                    // "new" Identifier "(" ")"
                    _ => {
                        let name = self.eat_identifier()?;
                        self.eat(TokenKind::LeftParenthesis)?;
                        self.eat(TokenKind::RightParenthesis)?;

                        Expression {
                            kind: ExpressionKind::NewObject { name },
                            span: Span::new(token.span.start, self.lexer.get_position()),
                        }
                    }
                }
            }

            // "!" Expression
            TokenKind::Bang => {
                let ((), right_bp) = binding_powers::prefix_binding_power(&TokenKind::Bang)
                    .unwrap_or_else(|| unreachable!("Bang is always a valid prefix operator"));
                let operand = Box::new(self.parse_expression_bp(right_bp)?);

                Expression {
                    kind: ExpressionKind::Not { operand },
                    span: Span::new(token.span.start, self.lexer.get_position()),
                }
            }

            // "(" Expression ")"
            TokenKind::LeftParenthesis => {
                let expression = self.parse_expression_bp(0)?;
                self.eat(TokenKind::RightParenthesis)?;

                Expression {
                    kind: ExpressionKind::Group {
                        expression: Box::new(expression),
                    },
                    span: Span::new(token.span.start, self.lexer.get_position()),
                }
            }

            kind => {
                return Err(ParseError::UnexpectedToken {
                    kind,
                    expected: String::from("a MiniJava expression"),
                    span: token.span.clone(),
                });
            }
        };

        loop {
            let token = self.peek_next();
            let operator = token.kind.clone();
            let span = token.span.clone();

            // The new expression wraps `lhs`, so it starts where `lhs` starts.
            let start = lhs.span.start;

            // Check if the next token is a postfix operator.
            if let Some((left_bp, ())) = binding_powers::postfix_binding_power(&operator) {
                if left_bp < min_bp {
                    break;
                }

                // Consume operator.
                self.eat_next();

                lhs = match operator {
                    TokenKind::Dot => {
                        let identifier = self.eat_identifier()?;

                        // Expression "." Identifier "(" ( Expression ( "," Expression )* )? ")"
                        if self.peek_next().kind == TokenKind::LeftParenthesis {
                            self.eat(TokenKind::LeftParenthesis)?;

                            let mut args = Vec::<Expression>::new();

                            // Parse first argument.
                            if self.peek_next().kind != TokenKind::RightParenthesis {
                                args.push(self.parse_expression_bp(0)?);

                                // Parse remaining arguments.
                                while self.peek_next().kind == TokenKind::Comma {
                                    self.eat(TokenKind::Comma)?;
                                    args.push(self.parse_expression_bp(0)?);
                                }
                            }

                            self.eat(TokenKind::RightParenthesis)?;

                            Expression {
                                kind: ExpressionKind::Call {
                                    receiver: Box::new(lhs),
                                    method: identifier,
                                    args,
                                },
                                span: Span::new(start, self.lexer.get_position()),
                            }
                        }
                        // Expression "." "length"
                        else if identifier.as_str() == "length" {
                            Expression {
                                kind: ExpressionKind::ArrayLength {
                                    array: Box::new(lhs),
                                },
                                span: Span::new(start, self.lexer.get_position()),
                            }
                        } else {
                            return Err(ParseError::UnexpectedToken {
                                kind: self.peek_next().kind.clone(),
                                expected: String::from("method call or array length"),
                                span,
                            });
                        }
                    }

                    // Expression "[" Expression "]"
                    TokenKind::LeftBracket => {
                        let index = Box::new(self.parse_expression_bp(0)?);
                        self.eat(TokenKind::RightBracket)?;

                        Expression {
                            kind: ExpressionKind::ArrayLookup {
                                array: Box::new(lhs),
                                index,
                            },
                            span: Span::new(start, self.lexer.get_position()),
                        }
                    }

                    // Token is not a valid postfix operator.
                    _ => {
                        return Err(ParseError::UnexpectedToken {
                            kind: operator,
                            expected: String::from("dot operator or array index"),
                            span,
                        });
                    }
                };

                continue;
            }

            // Handle infix operator.
            if let Some((left_bp, right_bp)) = binding_powers::infix_binding_power(&operator) {
                if left_bp < min_bp {
                    break;
                }

                // Consume operator.
                self.eat_next();

                lhs = match operator {
                    TokenKind::And => {
                        let left = Box::new(lhs);
                        let right = Box::new(self.parse_expression_bp(right_bp)?);

                        Expression {
                            kind: ExpressionKind::And { left, right },
                            span: Span::new(start, self.lexer.get_position()),
                        }
                    }

                    TokenKind::LessThan => {
                        let left = Box::new(lhs);
                        let right = Box::new(self.parse_expression_bp(right_bp)?);

                        Expression {
                            kind: ExpressionKind::LessThan { left, right },
                            span: Span::new(start, self.lexer.get_position()),
                        }
                    }

                    TokenKind::Plus => {
                        let left = Box::new(lhs);
                        let right = Box::new(self.parse_expression_bp(right_bp)?);

                        Expression {
                            kind: ExpressionKind::Plus { left, right },
                            span: Span::new(start, self.lexer.get_position()),
                        }
                    }

                    TokenKind::Minus => {
                        let left = Box::new(lhs);
                        let right = Box::new(self.parse_expression_bp(right_bp)?);

                        Expression {
                            kind: ExpressionKind::Minus { left, right },
                            span: Span::new(start, self.lexer.get_position()),
                        }
                    }

                    TokenKind::Star => {
                        let left = Box::new(lhs);
                        let right = Box::new(self.parse_expression_bp(right_bp)?);

                        Expression {
                            kind: ExpressionKind::Times { left, right },
                            span: Span::new(start, self.lexer.get_position()),
                        }
                    }

                    // Token is not a valid infix operator.
                    _ => {
                        return Err(ParseError::UnexpectedToken {
                            kind: operator,
                            expected: String::from("a binary operation"),
                            span,
                        });
                    }
                };

                continue;
            }

            break;
        }

        Ok(lhs)
    }

    /// Ensures there are `n` tokens in `lookahead`.
    ///
    /// This method is a layer of abstraction between the `lexer` and token consumption in the
    /// parser, and should be the only method calling `self.lexer.next()`.
    pub fn fill(&mut self, n: usize) {
        while self.lookahead.len() < n {
            let token = self.lexer.next_token();
            self.lookahead.push_back(token);
        }
    }

    /// Peek the nth token.
    fn peek(&mut self, n: usize) -> &Token {
        self.fill(n + 1);
        self.lookahead
            .get(n)
            .expect("`fill(n + 1)` guarantees at least `n + 1` tokens in `lookahead`.")
    }

    /// Peek at the next token.
    fn peek_next(&mut self) -> &Token {
        self.peek(0)
    }

    /// Check that the next stream of tokens is a Type.
    fn is_peek_type(&mut self) -> bool {
        match self.peek_next().kind {
            TokenKind::Boolean | TokenKind::Identifier(_) => {
                matches!(self.peek(1).kind, TokenKind::Identifier(_))
            }
            TokenKind::Int => match self.peek(1).kind {
                TokenKind::Identifier(_) => true,
                TokenKind::LeftBracket => matches!(self.peek(2).kind, TokenKind::RightBracket),
                _ => false,
            },
            _ => false,
        }
    }

    /// Consume the next token.
    fn eat_next(&mut self) -> Token {
        self.fill(1);
        self.lookahead
            .pop_front()
            .expect("`fill(1)` guarantees at least 1 token in `lookahead`.")
    }

    /// Checks that the next token matches `kind`, and consume it.
    fn eat(&mut self, kind: TokenKind) -> Result<Token, ParseError> {
        let token = self.peek_next();

        if token.kind == kind {
            Ok(self.eat_next())
        } else {
            Err(ParseError::UnexpectedToken {
                kind: token.kind.clone(),
                expected: kind.to_string(),
                span: token.span.clone(),
            })
        }
    }

    /// Checks that the next token is [`TokenKind::Identifier`], consume it, and return the
    /// identifer `String`.
    fn eat_identifier(&mut self) -> Result<Identifier, ParseError> {
        let token = self.peek_next();

        if let TokenKind::Identifier(identifier) = &token.kind {
            let identifier = identifier.to_string();
            let span = self.eat_next().span;

            Ok(Identifier {
                name: identifier,
                span,
            })
        } else {
            Err(ParseError::UnexpectedToken {
                kind: token.kind.clone(),
                expected: String::from("identifier"),
                span: token.span.clone(),
            })
        }
    }
}
