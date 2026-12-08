use aura_ast::{
    BinOp, Block, Expr, Function, Item, LetStmt, Param, Program, Span, Stmt, Type, UnOp,
};
use aura_lexer::{Lexer, Token};
use thiserror::Error;

#[derive(Debug, Error)]
#[error("Parse error at {span:?}: {message}")]
pub struct ParseError {
    pub span: Span,
    pub message: String,
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut items = Vec::new();
        while !self.is_at_end() {
            if matches!(self.current(), Token::Eof) {
                break;
            }
            items.push(self.parse_item()?);
        }
        Ok(Program { items })
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.tokens.len() || matches!(self.current(), Token::Eof)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.pos += 1;
        }
        &self.tokens[self.pos - 1]
    }

    fn check(&self, token: &Token) -> bool {
        !self.is_at_end() && std::mem::discriminant(self.current()) == std::mem::discriminant(token)
    }

    fn match_token(&mut self, token: &Token) -> bool {
        if self.check(token) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: Token, msg: &str) -> Result<(), ParseError> {
        if self.check(&token) {
            self.advance();
            Ok(())
        } else {
            Err(self.error(msg))
        }
    }

    fn error(&self, msg: &str) -> ParseError {
        let span = self.current_span();
        ParseError {
            span,
            message: msg.to_string(),
        }
    }

    fn current_span(&self) -> Span {
        Span {
            start: self.pos,
            end: self.pos + 1,
        }
    }

    fn parse_item(&mut self) -> Result<Item, ParseError> {
        if self.match_token(&Token::KwFn) {
            self.parse_function().map(Item::Function)
        } else if self.match_token(&Token::KwLet) {
            self.parse_let_statement().map(Item::LetStatement)
        } else {
            Err(self.error("Expected 'fn' or 'let'"))
        }
    }

    fn parse_function(&mut self) -> Result<Function, ParseError> {
        let name = self.parse_identifier()?;
        self.expect(Token::LParen, "Expected '(' after function name")?;
        let mut params = Vec::new();
        if !self.check(&Token::RParen) {
            loop {
                let param_name = self.parse_identifier()?;
                self.expect(Token::Colon, "Expected ':' after parameter name")?;
                let param_type = self.parse_type()?;
                params.push(Param {
                    name: param_name,
                    ty: param_type,
                });
                if !self.match_token(&Token::Comma) {
                    break;
                }
            }
        }
        self.expect(Token::RParen, "Expected ')' after parameters")?;

        let ret_type = if self.match_token(&Token::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };

        let body = self.parse_block()?;
        Ok(Function {
            name,
            params,
            ret_type,
            body,
        })
    }

    fn parse_let_statement(&mut self) -> Result<LetStmt, ParseError> {
        let name = self.parse_identifier()?;
        let ty = if self.match_token(&Token::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(Token::Eq, "Expected '=' after variable declaration")?;
        let value = self.parse_expression()?;
        self.expect(Token::Semicolon, "Expected ';' after let statement")?;
        Ok(LetStmt { name, ty, value })
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        let ident = self.parse_identifier()?;
        match ident.as_str() {
            "Int" => Ok(Type::Int),
            "String" => Ok(Type::String),
            "Bool" => Ok(Type::Bool),
            "Void" => Ok(Type::Void),
            _ => Err(self.error(&format!("Unknown type: {ident}"))),
        }
    }

    fn parse_identifier(&mut self) -> Result<String, ParseError> {
        if let Token::Ident(name) = self.current().clone() {
            self.advance();
            Ok(name)
        } else {
            Err(self.error("Expected identifier"))
        }
    }

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        self.expect(Token::LBrace, "Expected '{'")?;
        let mut stmts = Vec::new();
        while !self.check(&Token::RBrace) && !self.is_at_end() {
            stmts.push(self.parse_statement()?);
        }
        self.expect(Token::RBrace, "Expected '}'")?;
        Ok(Block { stmts })
    }

    fn parse_statement(&mut self) -> Result<Stmt, ParseError> {
        if self.match_token(&Token::KwPrint) {
            let expr = self.parse_expression()?;
            self.expect(Token::Semicolon, "Expected ';' after print")?;
            Ok(Stmt::Print(expr))
        } else if self.match_token(&Token::KwIf) {
            self.parse_if_statement()
        } else if self.match_token(&Token::KwWhile) {
            self.parse_while_statement()
        } else if self.match_token(&Token::KwFor) {
            self.parse_for_statement()
        } else if self.match_token(&Token::KwReturn) {
            let expr = if self.check(&Token::Semicolon) {
                None
            } else {
                Some(self.parse_expression()?)
            };
            self.expect(Token::Semicolon, "Expected ';' after return")?;
            Ok(Stmt::Return(expr))
        } else if self.match_token(&Token::KwLet) {
            self.parse_let_statement().map(Stmt::Let)
        } else {
            let expr = self.parse_expression()?;
            self.expect(Token::Semicolon, "Expected ';' after expression")?;
            Ok(Stmt::Expr(expr))
        }
    }

    fn parse_if_statement(&mut self) -> Result<Stmt, ParseError> {
        let cond = self.parse_expression()?;
        let then_branch = self.parse_block()?;
        let else_branch = if self.match_token(&Token::KwElse) {
            Some(self.parse_block()?)
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then_branch,
            else_branch,
        })
    }

    fn parse_while_statement(&mut self) -> Result<Stmt, ParseError> {
        let cond = self.parse_expression()?;
        let body = self.parse_block()?;
        Ok(Stmt::While { cond, body })
    }

    fn parse_for_statement(&mut self) -> Result<Stmt, ParseError> {
        self.expect(Token::LParen, "Expected '(' after 'for'")?;
        let init = if self.check(&Token::Semicolon) {
            self.advance();
            Box::new(Stmt::Expr(Expr::IntLiteral(0)))
        } else {
            Box::new(self.parse_statement()?)
        };
        let cond = self.parse_expression()?;
        self.expect(Token::Semicolon, "Expected ';' after for condition")?;
        let post = if self.check(&Token::RParen) {
            Box::new(Stmt::Expr(Expr::IntLiteral(0)))
        } else {
            let stmt = self.parse_statement_no_semi()?;
            Box::new(stmt)
        };
        self.expect(Token::RParen, "Expected ')' after for clauses")?;
        let body = self.parse_block()?;
        Ok(Stmt::For {
            init,
            cond,
            post,
            body,
        })
    }

    fn parse_statement_no_semi(&mut self) -> Result<Stmt, ParseError> {
        if self.match_token(&Token::KwPrint) {
            let expr = self.parse_expression()?;
            Ok(Stmt::Print(expr))
        } else if self.match_token(&Token::KwLet) {
            self.parse_let_statement_no_semi().map(Stmt::Let)
        } else {
            let expr = self.parse_expression()?;
            Ok(Stmt::Expr(expr))
        }
    }

    fn parse_let_statement_no_semi(&mut self) -> Result<LetStmt, ParseError> {
        let name = self.parse_identifier()?;
        let ty = if self.match_token(&Token::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(Token::Eq, "Expected '=' after variable declaration")?;
        let value = self.parse_expression()?;
        Ok(LetStmt { name, ty, value })
    }

    fn parse_expression(&mut self) -> Result<Expr, ParseError> {
        self.parse_assignment()
    }

    fn parse_assignment(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_logical_or()?;
        if self.match_token(&Token::Eq) {
            let rhs = self.parse_assignment()?;
            lhs = Expr::Binary {
                op: BinOp::Assign,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_logical_or(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_logical_and()?;
        while self.match_token(&Token::PipePipe) {
            let rhs = self.parse_logical_and()?;
            lhs = Expr::Binary {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_logical_and(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_equality()?;
        while self.match_token(&Token::AmpAmp) {
            let rhs = self.parse_equality()?;
            lhs = Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_comparison()?;
        loop {
            if self.match_token(&Token::EqEq) {
                let rhs = self.parse_comparison()?;
                lhs = Expr::Binary {
                    op: BinOp::Eq,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::BangEq) {
                let rhs = self.parse_comparison()?;
                lhs = Expr::Binary {
                    op: BinOp::Ne,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_comparison(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_term()?;
        loop {
            if self.match_token(&Token::Lt) {
                let rhs = self.parse_term()?;
                lhs = Expr::Binary {
                    op: BinOp::Lt,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::Le) {
                let rhs = self.parse_term()?;
                lhs = Expr::Binary {
                    op: BinOp::Le,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::Gt) {
                let rhs = self.parse_term()?;
                lhs = Expr::Binary {
                    op: BinOp::Gt,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::Ge) {
                let rhs = self.parse_term()?;
                lhs = Expr::Binary {
                    op: BinOp::Ge,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_factor()?;
        loop {
            if self.match_token(&Token::Plus) {
                let rhs = self.parse_factor()?;
                lhs = Expr::Binary {
                    op: BinOp::Add,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::Minus) {
                let rhs = self.parse_factor()?;
                lhs = Expr::Binary {
                    op: BinOp::Sub,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_factor(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_unary()?;
        loop {
            if self.match_token(&Token::Star) {
                let rhs = self.parse_unary()?;
                lhs = Expr::Binary {
                    op: BinOp::Mul,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::Slash) {
                let rhs = self.parse_unary()?;
                lhs = Expr::Binary {
                    op: BinOp::Div,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else if self.match_token(&Token::Percent) {
                let rhs = self.parse_unary()?;
                lhs = Expr::Binary {
                    op: BinOp::Mod,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                };
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if self.match_token(&Token::Minus) {
            let rhs = self.parse_unary()?;
            Ok(Expr::Unary {
                op: UnOp::Neg,
                rhs: Box::new(rhs),
            })
        } else if self.match_token(&Token::KwFalse) {
            Ok(Expr::BoolLiteral(false))
        } else if self.match_token(&Token::KwTrue) {
            Ok(Expr::BoolLiteral(true))
        } else {
            self.parse_call()
        }
    }

    fn parse_call(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.match_token(&Token::Dot) {
                let method = self.parse_identifier()?;
                self.expect(Token::LParen, "Expected '(' after method name")?;
                let mut args = Vec::new();
                if !self.check(&Token::RParen) {
                    loop {
                        args.push(self.parse_expression()?);
                        if !self.match_token(&Token::Comma) {
                            break;
                        }
                    }
                }
                self.expect(Token::RParen, "Expected ')' after arguments")?;
                expr = Expr::MethodCall {
                    receiver: Box::new(expr),
                    method,
                    args,
                };
            } else if self.match_token(&Token::LParen) {
                let mut args = Vec::new();
                if !self.check(&Token::RParen) {
                    loop {
                        args.push(self.parse_expression()?);
                        if !self.match_token(&Token::Comma) {
                            break;
                        }
                    }
                }
                self.expect(Token::RParen, "Expected ')' after arguments")?;
                if let Expr::Identifier(name) = expr {
                    expr = Expr::Call { callee: name, args };
                } else {
                    return Err(self.error("Expected function name before '('"));
                }
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        if self.match_token(&Token::Int(0)) {
            if let Token::Int(value) = self.tokens[self.pos - 1].clone() {
                Ok(Expr::IntLiteral(value))
            } else {
                Err(self.error("Expected integer literal"))
            }
        } else if let Token::Str(s) = self.current().clone() {
            self.advance();
            Ok(Expr::StringLiteral(s))
        } else if let Token::Ident(name) = self.current().clone() {
            self.advance();
            Ok(Expr::Identifier(name))
        } else if self.match_token(&Token::LParen) {
            let expr = self.parse_expression()?;
            self.expect(Token::RParen, "Expected ')' after expression")?;
            Ok(expr)
        } else {
            Err(self.error("Expected expression"))
        }
    }
}

pub fn parse(source: &str) -> Result<Program, ParseError> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize().map_err(|e| ParseError {
        span: Span { start: 0, end: 0 },
        message: e.to_string(),
    })?;
    let mut parser = Parser::new(tokens);
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_let() {
        let source = "let x = 42;";
        let program = parse(source).unwrap();
        assert_eq!(program.items.len(), 1);
    }

    #[test]
    fn test_parse_function() {
        let source = "fn add(a: Int, b: Int) -> Int { a + b; }";
        let program = parse(source).unwrap();
        assert_eq!(program.items.len(), 1);
    }

    #[test]
    fn test_parse_if() {
        let source = "fn main() { if true { print(1); } else { print(2); } }";
        let program = parse(source).unwrap();
        assert_eq!(program.items.len(), 1);
    }
}
