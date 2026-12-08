use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Int(i64),
    Str(String),
    Ident(String),
    KwLet,
    KwFn,
    KwIf,
    KwElse,
    KwWhile,
    KwFor,
    KwReturn,
    KwTrue,
    KwFalse,
    KwPrint,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    BangEq,
    Lt,
    Le,
    Gt,
    Ge,
    AmpAmp,
    PipePipe,
    Eq,
    Arrow,
    FatArrow,
    Pipe,
    Dot,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Semicolon,
    Colon,
    Eof,
}

#[derive(Debug, Error)]
#[error("Lexer error at line {line}, column {col}: {message}")]
pub struct LexError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        Self {
            chars,
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        while !self.is_at_end() {
            self.skip_whitespace();
            if self.is_at_end() {
                break;
            }
            let token = self.next_token()?;
            if !matches!(token, Token::Eof) {
                tokens.push(token);
            }
        }
        tokens.push(Token::Eof);
        Ok(tokens)
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied();
        if ch == Some('\n') {
            self.line += 1;
            self.col = 1;
        } else if ch.is_some() {
            self.col += 1;
        }
        self.pos += 1;
        ch
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.advance();
            } else if ch == '#' {
                self.skip_comment();
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) {
        self.advance();
        if self.peek() == Some('*') {
            self.advance();
            let mut depth = 1;
            while depth > 0 && !self.is_at_end() {
                if self.peek() == Some('#') && self.peek_next() == Some('*') {
                    self.advance();
                    self.advance();
                    depth += 1;
                } else if self.peek() == Some('*') && self.peek_next() == Some('#') {
                    self.advance();
                    self.advance();
                    depth -= 1;
                } else {
                    self.advance();
                }
            }
        } else {
            while let Some(ch) = self.peek() {
                if ch == '\n' {
                    break;
                }
                self.advance();
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, LexError> {
        let start_pos = self.pos;
        let ch = self.advance().ok_or_else(|| LexError {
            line: self.line,
            col: self.col,
            message: "Unexpected end of input".to_string(),
        })?;

        match ch {
            '(' => Ok(Token::LParen),
            ')' => Ok(Token::RParen),
            '{' => Ok(Token::LBrace),
            '}' => Ok(Token::RBrace),
            ',' => Ok(Token::Comma),
            ';' => Ok(Token::Semicolon),
            ':' => Ok(Token::Colon),
            '.' => Ok(Token::Dot),
            '+' => Ok(Token::Plus),
            '-' => {
                if self.peek() == Some('>') {
                    self.advance();
                    Ok(Token::Arrow)
                } else {
                    Ok(Token::Minus)
                }
            }
            '*' => Ok(Token::Star),
            '/' => Ok(Token::Slash),
            '%' => Ok(Token::Percent),
            '=' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(Token::EqEq)
                } else if self.peek() == Some('>') {
                    self.advance();
                    Ok(Token::FatArrow)
                } else {
                    Ok(Token::Eq)
                }
            }
            '!' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(Token::BangEq)
                } else {
                    Err(LexError {
                        line: self.line,
                        col: self.col,
                        message: "Expected '=' after '!'".to_string(),
                    })
                }
            }
            '<' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(Token::Le)
                } else {
                    Ok(Token::Lt)
                }
            }
            '>' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(Token::Ge)
                } else {
                    Ok(Token::Gt)
                }
            }
            '&' => {
                if self.peek() == Some('&') {
                    self.advance();
                    Ok(Token::AmpAmp)
                } else {
                    Err(LexError {
                        line: self.line,
                        col: self.col,
                        message: "Expected '&' after '&'".to_string(),
                    })
                }
            }
            '|' => {
                if self.peek() == Some('|') {
                    self.advance();
                    Ok(Token::PipePipe)
                } else if self.peek() == Some('>') {
                    self.advance();
                    Ok(Token::Pipe)
                } else {
                    Err(LexError {
                        line: self.line,
                        col: self.col,
                        message: "Expected '|' or '>' after '|'".to_string(),
                    })
                }
            }
            '"' => self.read_string(),
            '0'..='9' => self.read_number(start_pos),
            'a'..='z' | 'A'..='Z' | '_' => self.read_identifier(start_pos),
            _ => Err(LexError {
                line: self.line,
                col: self.col,
                message: format!("Unexpected character: '{ch}'"),
            }),
        }
    }

    fn read_string(&mut self) -> Result<Token, LexError> {
        let mut result = String::new();
        while let Some(ch) = self.peek() {
            if ch == '"' {
                self.advance();
                return Ok(Token::Str(result));
            } else if ch == '\\' {
                self.advance();
                match self.peek() {
                    Some('n') => {
                        self.advance();
                        result.push('\n');
                    }
                    Some('t') => {
                        self.advance();
                        result.push('\t');
                    }
                    Some('\\') => {
                        self.advance();
                        result.push('\\');
                    }
                    Some('"') => {
                        self.advance();
                        result.push('"');
                    }
                    Some(c) => {
                        self.advance();
                        result.push(c);
                    }
                    None => break,
                }
            } else if ch == '\n' {
                return Err(LexError {
                    line: self.line,
                    col: self.col,
                    message: "Unterminated string literal".to_string(),
                });
            } else {
                self.advance();
                result.push(ch);
            }
        }
        Err(LexError {
            line: self.line,
            col: self.col,
            message: "Unterminated string literal".to_string(),
        })
    }

    fn read_number(&mut self, start: usize) -> Result<Token, LexError> {
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                self.advance();
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        let value = text.parse::<i64>().map_err(|_| LexError {
            line: self.line,
            col: self.col,
            message: "Invalid integer literal".to_string(),
        })?;
        Ok(Token::Int(value))
    }

    fn read_identifier(&mut self, start: usize) -> Result<Token, LexError> {
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.advance();
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        let token = match text.as_str() {
            "let" => Token::KwLet,
            "fn" => Token::KwFn,
            "if" => Token::KwIf,
            "else" => Token::KwElse,
            "while" => Token::KwWhile,
            "for" => Token::KwFor,
            "return" => Token::KwReturn,
            "true" => Token::KwTrue,
            "false" => Token::KwFalse,
            "print" => Token::KwPrint,
            "Int" => Token::Ident("Int".to_string()),
            "String" => Token::Ident("String".to_string()),
            "Bool" => Token::Ident("Bool".to_string()),
            "Void" => Token::Ident("Void".to_string()),
            _ => Token::Ident(text),
        };
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lexer_basic() {
        let mut lexer = Lexer::new("let x = 42;");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0], Token::KwLet);
        assert_eq!(tokens[1], Token::Ident("x".to_string()));
        assert_eq!(tokens[2], Token::Eq);
        assert_eq!(tokens[3], Token::Int(42));
        assert_eq!(tokens[4], Token::Semicolon);
        assert_eq!(tokens[5], Token::Eof);
    }

    #[test]
    fn test_lexer_string() {
        let mut lexer = Lexer::new(r#""hello""#);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0], Token::Str("hello".to_string()));
    }

    #[test]
    fn test_lexer_operators() {
        let mut lexer = Lexer::new("== != < <= > >= && ||");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0], Token::EqEq);
        assert_eq!(tokens[1], Token::BangEq);
        assert_eq!(tokens[2], Token::Lt);
        assert_eq!(tokens[3], Token::Le);
        assert_eq!(tokens[4], Token::Gt);
        assert_eq!(tokens[5], Token::Ge);
        assert_eq!(tokens[6], Token::AmpAmp);
        assert_eq!(tokens[7], Token::PipePipe);
    }
}
