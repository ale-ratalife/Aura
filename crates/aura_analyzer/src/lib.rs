use aura_ast::{BinOp, Block, Expr, Function, Item, LetStmt, Program, Span, Stmt, Type, UnOp};
use aura_parser::ParseError;
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AnalysisError {
    #[error("Undeclared identifier '{name}' at {span:?}")]
    UndeclaredIdentifier { name: String, span: Span },
    #[error("Type mismatch at {span:?}: expected {expected}, found {found}")]
    TypeMismatch {
        expected: String,
        found: String,
        span: Span,
    },
    #[error("Wrong number of arguments for function '{name}' at {span:?}: expected {expected}, found {found}")]
    WrongArity {
        name: String,
        expected: usize,
        found: usize,
        span: Span,
    },
    #[error("Duplicate declaration of '{name}' at {span:?}")]
    DuplicateDeclaration { name: String, span: Span },
    #[error("Missing return statement in non-void function '{name}' at {span:?}")]
    MissingReturn { name: String, span: Span },
    #[error("Not a function: '{name}' at {span:?}")]
    NotAFunction { name: String, span: Span },
    #[error("Void type not allowed here at {span:?}")]
    VoidNotAllowed { span: Span },
    #[error("Parse error: {0}")]
    ParseError(#[from] ParseError),
}

#[derive(Debug, Clone)]
pub struct SymbolInfo {
    pub name: String,
    pub ty: Type,
    pub is_function: bool,
    pub param_types: Vec<Type>,
    pub return_type: Option<Type>,
}

#[derive(Debug, Clone)]
pub struct SymbolTable {
    scopes: Vec<HashMap<String, SymbolInfo>>,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    pub fn enter_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    pub fn declare(&mut self, name: String, info: SymbolInfo) -> Result<(), AnalysisError> {
        let current_scope = self.scopes.last_mut().unwrap();
        if current_scope.contains_key(&name) {
            return Err(AnalysisError::DuplicateDeclaration {
                name,
                span: Span { start: 0, end: 0 },
            });
        }
        current_scope.insert(name, info);
        Ok(())
    }

    pub fn resolve(&self, name: &str) -> Option<&SymbolInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(info);
            }
        }
        None
    }
}

#[derive(Debug)]
pub struct AnalyzedProgram {
    pub program: Program,
    pub symbols: SymbolTable,
}

#[derive(Default)]
pub struct Analyzer {
    symbols: SymbolTable,
    current_function: Option<String>,
    current_return_type: Option<Type>,
    has_return: bool,
}

impl Analyzer {
    pub fn new() -> Self {
        let mut analyzer = Self::default();
        analyzer.declare_builtins();
        analyzer
    }

    fn declare_builtins(&mut self) {
        self.symbols
            .declare(
                "print".to_string(),
                SymbolInfo {
                    name: "print".to_string(),
                    ty: Type::Void,
                    is_function: true,
                    param_types: vec![Type::String],
                    return_type: Some(Type::Void),
                },
            )
            .unwrap();

        self.symbols
            .declare(
                "sleep_ms".to_string(),
                SymbolInfo {
                    name: "sleep_ms".to_string(),
                    ty: Type::Void,
                    is_function: true,
                    param_types: vec![Type::Int],
                    return_type: Some(Type::Void),
                },
            )
            .unwrap();

        self.symbols
            .declare(
                "now_millis".to_string(),
                SymbolInfo {
                    name: "now_millis".to_string(),
                    ty: Type::Int,
                    is_function: true,
                    param_types: vec![],
                    return_type: Some(Type::Int),
                },
            )
            .unwrap();

        self.symbols
            .declare(
                "println".to_string(),
                SymbolInfo {
                    name: "println".to_string(),
                    ty: Type::Void,
                    is_function: true,
                    param_types: vec![Type::String],
                    return_type: Some(Type::Void),
                },
            )
            .unwrap();
    }

    pub fn analyze(&mut self, program: Program) -> Result<AnalyzedProgram, AnalysisError> {
        for item in &program.items {
            self.collect_signatures(item)?;
        }

        for item in &program.items {
            self.check_item(item)?;
        }

        Ok(AnalyzedProgram {
            program,
            symbols: self.symbols.clone(),
        })
    }

    fn collect_signatures(&mut self, item: &Item) -> Result<(), AnalysisError> {
        match item {
            Item::Function(func) => {
                let param_types = func.params.iter().map(|p| p.ty.clone()).collect();
                let return_type = func.ret_type.clone().unwrap_or(Type::Void);
                self.symbols.declare(
                    func.name.clone(),
                    SymbolInfo {
                        name: func.name.clone(),
                        ty: return_type.clone(),
                        is_function: true,
                        param_types,
                        return_type: Some(return_type),
                    },
                )?;
            }
            Item::LetStatement(_) => {}
        }
        Ok(())
    }

    fn check_item(&mut self, item: &Item) -> Result<(), AnalysisError> {
        match item {
            Item::Function(func) => self.check_function(func),
            Item::LetStatement(stmt) => self.check_let_statement(stmt),
        }
    }

    fn check_function(&mut self, func: &Function) -> Result<(), AnalysisError> {
        self.current_function = Some(func.name.clone());
        self.current_return_type.clone_from(&func.ret_type);
        self.has_return = false;

        self.symbols.enter_scope();
        for param in &func.params {
            self.symbols.declare(
                param.name.clone(),
                SymbolInfo {
                    name: param.name.clone(),
                    ty: param.ty.clone(),
                    is_function: false,
                    param_types: vec![],
                    return_type: None,
                },
            )?;
        }

        self.check_block(&func.body)?;

        let return_type = self.current_return_type.clone().unwrap_or(Type::Void);
        if !matches!(return_type, Type::Void) && !self.has_return {
            return Err(AnalysisError::MissingReturn {
                name: func.name.clone(),
                span: Span { start: 0, end: 0 },
            });
        }

        self.symbols.exit_scope();
        self.current_function = None;
        self.current_return_type = None;
        Ok(())
    }

    fn check_let_statement(&mut self, stmt: &LetStmt) -> Result<(), AnalysisError> {
        let value_type = self.check_expression(&stmt.value)?;
        if let Some(expected_type) = &stmt.ty {
            if !self.types_equal(expected_type, &value_type) {
                return Err(AnalysisError::TypeMismatch {
                    expected: self.type_to_string(expected_type),
                    found: self.type_to_string(&value_type),
                    span: Span { start: 0, end: 0 },
                });
            }
        }
        self.symbols.declare(
            stmt.name.clone(),
            SymbolInfo {
                name: stmt.name.clone(),
                ty: value_type,
                is_function: false,
                param_types: vec![],
                return_type: None,
            },
        )?;
        Ok(())
    }

    fn check_block(&mut self, block: &Block) -> Result<(), AnalysisError> {
        for stmt in &block.stmts {
            self.check_statement(stmt)?;
        }
        Ok(())
    }

    fn check_statement(&mut self, stmt: &Stmt) -> Result<(), AnalysisError> {
        match stmt {
            Stmt::Print(expr) => {
                self.check_expression(expr)?;
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_type = self.check_expression(cond)?;
                if !matches!(cond_type, Type::Bool) {
                    return Err(AnalysisError::TypeMismatch {
                        expected: "Bool".to_string(),
                        found: self.type_to_string(&cond_type),
                        span: Span { start: 0, end: 0 },
                    });
                }
                self.symbols.enter_scope();
                self.check_block(then_branch)?;
                self.symbols.exit_scope();
                if let Some(else_branch) = else_branch {
                    self.symbols.enter_scope();
                    self.check_block(else_branch)?;
                    self.symbols.exit_scope();
                }
            }
            Stmt::While { cond, body } => {
                let cond_type = self.check_expression(cond)?;
                if !matches!(cond_type, Type::Bool) {
                    return Err(AnalysisError::TypeMismatch {
                        expected: "Bool".to_string(),
                        found: self.type_to_string(&cond_type),
                        span: Span { start: 0, end: 0 },
                    });
                }
                self.symbols.enter_scope();
                self.check_block(body)?;
                self.symbols.exit_scope();
            }
            Stmt::For {
                init,
                cond,
                post,
                body,
            } => {
                self.symbols.enter_scope();
                self.check_statement(init)?;
                let cond_type = self.check_expression(cond)?;
                if !matches!(cond_type, Type::Bool) {
                    return Err(AnalysisError::TypeMismatch {
                        expected: "Bool".to_string(),
                        found: self.type_to_string(&cond_type),
                        span: Span { start: 0, end: 0 },
                    });
                }
                self.check_statement(post)?;
                self.check_block(body)?;
                self.symbols.exit_scope();
            }
            Stmt::Return(expr) => {
                self.has_return = true;
                let expected_return = self.current_return_type.clone().unwrap_or(Type::Void);
                if let Some(expr) = expr {
                    let expr_type = self.check_expression(expr)?;
                    if !self.types_equal(&expected_return, &expr_type) {
                        return Err(AnalysisError::TypeMismatch {
                            expected: self.type_to_string(&expected_return),
                            found: self.type_to_string(&expr_type),
                            span: Span { start: 0, end: 0 },
                        });
                    }
                } else if !matches!(expected_return, Type::Void) {
                    return Err(AnalysisError::TypeMismatch {
                        expected: self.type_to_string(&expected_return),
                        found: "Void".to_string(),
                        span: Span { start: 0, end: 0 },
                    });
                }
            }
            Stmt::Expr(expr) => {
                self.check_expression(expr)?;
            }
            Stmt::Let(stmt) => {
                self.check_let_statement(stmt)?;
            }
        }
        Ok(())
    }

    fn check_expression(&mut self, expr: &Expr) -> Result<Type, AnalysisError> {
        match expr {
            Expr::IntLiteral(_) => Ok(Type::Int),
            Expr::StringLiteral(_) => Ok(Type::String),
            Expr::BoolLiteral(_) => Ok(Type::Bool),
            Expr::Identifier(name) => {
                if let Some(info) = self.symbols.resolve(name) {
                    if info.is_function {
                        Err(AnalysisError::NotAFunction {
                            name: name.clone(),
                            span: Span { start: 0, end: 0 },
                        })
                    } else {
                        Ok(info.ty.clone())
                    }
                } else {
                    Err(AnalysisError::UndeclaredIdentifier {
                        name: name.clone(),
                        span: Span { start: 0, end: 0 },
                    })
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let lhs_type = self.check_expression(lhs)?;
                let rhs_type = self.check_expression(rhs)?;

                match op {
                    BinOp::Add => {
                        if matches!(lhs_type, Type::String) && matches!(rhs_type, Type::String) {
                            Ok(Type::String)
                        } else if matches!(lhs_type, Type::Int) && matches!(rhs_type, Type::Int) {
                            Ok(Type::Int)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "Int or String".to_string(),
                                found: format!(
                                    "{} + {}",
                                    self.type_to_string(&lhs_type),
                                    self.type_to_string(&rhs_type)
                                ),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                    BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                        if matches!(lhs_type, Type::Int) && matches!(rhs_type, Type::Int) {
                            Ok(Type::Int)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "Int".to_string(),
                                found: format!(
                                    "{} {} {}",
                                    self.type_to_string(&lhs_type),
                                    self.binop_to_str(op),
                                    self.type_to_string(&rhs_type)
                                ),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        if self.types_equal(&lhs_type, &rhs_type) {
                            Ok(Type::Bool)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "matching types".to_string(),
                                found: format!(
                                    "{} {} {}",
                                    self.type_to_string(&lhs_type),
                                    self.binop_to_str(op),
                                    self.type_to_string(&rhs_type)
                                ),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                    BinOp::And | BinOp::Or => {
                        if matches!(lhs_type, Type::Bool) && matches!(rhs_type, Type::Bool) {
                            Ok(Type::Bool)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "Bool".to_string(),
                                found: format!(
                                    "{} {} {}",
                                    self.type_to_string(&lhs_type),
                                    self.binop_to_str(op),
                                    self.type_to_string(&rhs_type)
                                ),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                    BinOp::Assign => {
                        if let Expr::Identifier(_) = &**lhs {
                            Ok(rhs_type)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "lvalue".to_string(),
                                found: self.type_to_string(&lhs_type),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                }
            }
            Expr::Unary { op, rhs } => {
                let rhs_type = self.check_expression(rhs)?;
                match op {
                    UnOp::Neg => {
                        if matches!(rhs_type, Type::Int) {
                            Ok(Type::Int)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "Int".to_string(),
                                found: format!("-{}", self.type_to_string(&rhs_type)),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                    UnOp::Not => {
                        if matches!(rhs_type, Type::Bool) {
                            Ok(Type::Bool)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "Bool".to_string(),
                                found: format!("!{}", self.type_to_string(&rhs_type)),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                }
            }
            Expr::Call { callee, args } => {
                let info = match self.symbols.resolve(callee) {
                    Some(info) => info.clone(),
                    None => {
                        return Err(AnalysisError::UndeclaredIdentifier {
                            name: callee.clone(),
                            span: Span { start: 0, end: 0 },
                        });
                    }
                };
                if !info.is_function {
                    return Err(AnalysisError::NotAFunction {
                        name: callee.clone(),
                        span: Span { start: 0, end: 0 },
                    });
                }
                if info.param_types.len() != args.len() {
                    return Err(AnalysisError::WrongArity {
                        name: callee.clone(),
                        expected: info.param_types.len(),
                        found: args.len(),
                        span: Span { start: 0, end: 0 },
                    });
                }
                for (i, arg) in args.iter().enumerate() {
                    let arg_type = self.check_expression(arg)?;
                    if !self.types_equal(&info.param_types[i], &arg_type) {
                        return Err(AnalysisError::TypeMismatch {
                            expected: self.type_to_string(&info.param_types[i]),
                            found: self.type_to_string(&arg_type),
                            span: Span { start: 0, end: 0 },
                        });
                    }
                }
                Ok(info.return_type.clone().unwrap_or(Type::Void))
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
            } => {
                let receiver_type = self.check_expression(receiver)?;
                let receiver_type_for_error = receiver_type.clone();
                match (receiver_type, method.as_str()) {
                    (Type::Int, "to_string") if args.is_empty() => Ok(Type::String),
                    (Type::String, "repeat") if args.len() == 1 => {
                        let arg_type = self.check_expression(&args[0])?;
                        if matches!(arg_type, Type::Int) {
                            Ok(Type::String)
                        } else {
                            Err(AnalysisError::TypeMismatch {
                                expected: "Int".to_string(),
                                found: self.type_to_string(&arg_type),
                                span: Span { start: 0, end: 0 },
                            })
                        }
                    }
                    _ => Err(AnalysisError::UndeclaredIdentifier {
                        name: format!(
                            "{}.{}",
                            self.type_to_string(&receiver_type_for_error),
                            method
                        ),
                        span: Span { start: 0, end: 0 },
                    }),
                }
            }
        }
    }

    fn types_equal(&self, a: &Type, b: &Type) -> bool {
        std::mem::discriminant(a) == std::mem::discriminant(b)
    }

    fn type_to_string(&self, ty: &Type) -> String {
        match ty {
            Type::Int => "Int".to_string(),
            Type::String => "String".to_string(),
            Type::Bool => "Bool".to_string(),
            Type::Void => "Void".to_string(),
        }
    }

    fn binop_to_str(&self, op: &BinOp) -> String {
        match op {
            BinOp::Assign => "=",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
        .to_string()
    }
}

pub fn analyze(program: Program) -> Result<AnalyzedProgram, AnalysisError> {
    let mut analyzer = Analyzer::new();
    analyzer.analyze(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aura_parser::parse;

    #[test]
    fn test_analyze_let() {
        let source = "let x = 42;";
        let program = parse(source).unwrap();
        let analyzed = analyze(program).unwrap();
        assert_eq!(analyzed.program.items.len(), 1);
    }

    #[test]
    fn test_analyze_function() {
        let source = "fn add(a: Int, b: Int) -> Int { return a + b; }";
        let program = parse(source).unwrap();
        let analyzed = analyze(program).unwrap();
        assert_eq!(analyzed.program.items.len(), 1);
    }

    #[test]
    fn test_analyze_type_error() {
        let source = "let x: Int = \"hello\";";
        let program = parse(source).unwrap();
        let result = analyze(program);
        assert!(result.is_err());
    }
}
