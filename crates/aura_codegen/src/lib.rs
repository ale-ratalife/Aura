use aura_analyzer::{AnalyzedProgram, SymbolTable};
use aura_ast::{BinOp, Block, Expr, Function, Item, LetStmt, Program, Stmt, Type, UnOp};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodegenError {
    #[error("Codegen error: {0}")]
    Message(String),
    #[error("Unsupported type: {0}")]
    UnsupportedType(String),
}

struct CodegenContext {
    output: String,
    indent_level: usize,
    scope_depth: usize,
    var_names: HashMap<String, String>,
    in_function: Option<String>,
    symbols: SymbolTable,
}

impl CodegenContext {
    fn new(symbols: SymbolTable) -> Self {
        Self {
            output: String::new(),
            indent_level: 0,
            scope_depth: 0,
            var_names: HashMap::new(),
            in_function: None,
            symbols,
        }
    }

    fn indent(&self) -> String {
        "    ".repeat(self.indent_level)
    }

    fn writeln(&mut self, line: &str) {
        self.output.push_str(&self.indent());
        self.output.push_str(line);
        self.output.push('\n');
    }

    fn write(&mut self, text: &str) {
        self.output.push_str(&self.indent());
        self.output.push_str(text);
    }

    fn enter_scope(&mut self) {
        self.scope_depth += 1;
        self.indent_level += 1;
    }

    fn exit_scope(&mut self) {
        self.indent_level -= 1;
        self.scope_depth -= 1;
    }

    fn mangle_var(&mut self, name: &str) -> String {
        let key = format!("{}@{}", name, self.scope_depth);
        if let Some(mangled) = self.var_names.get(&key) {
            mangled.clone()
        } else {
            let mangled = format!("aura_var_{}_{}", name, self.scope_depth);
            self.var_names.insert(key, mangled.clone());
            mangled
        }
    }

    fn mangle_fn(&self, name: &str) -> String {
        format!("aura_fn_{}", name)
    }

    fn type_to_c(&self, ty: &Type) -> &'static str {
        match ty {
            Type::Int => "long long",
            Type::String => "AuraString",
            Type::Bool => "bool",
            Type::Void => "void",
        }
    }

    fn lookup_var_type(&self, name: &str) -> Option<&Type> {
        self.symbols.resolve(name).map(|info| &info.ty)
    }

    fn generate(&mut self, program: &AnalyzedProgram) -> Result<String, CodegenError> {
        self.emit_header();

        for item in &program.program.items {
            self.emit_item(item)?;
        }

        self.emit_main(&program.program)?;

        Ok(self.output.clone())
    }

    fn emit_header(&mut self) {
        self.writeln("#include <stdint.h>");
        self.writeln("#include <stdbool.h>");
        self.writeln("#include <stddef.h>");
        self.writeln("#include \"aura_runtime.h\"");
        self.writeln("");
    }

    fn emit_item(&mut self, item: &Item) -> Result<(), CodegenError> {
        match item {
            Item::Function(func) => self.emit_function(func),
            Item::LetStatement(_) => Ok(()),
        }
    }

    fn emit_function(&mut self, func: &Function) -> Result<(), CodegenError> {
        let fn_name = self.mangle_fn(&func.name);
        let return_type = func
            .ret_type
            .as_ref()
            .map(|t| self.type_to_c(t))
            .unwrap_or("void");

        self.write(&format!("{} {}(", return_type, fn_name));
        for (i, param) in func.params.iter().enumerate() {
            if i > 0 {
                self.output.push_str(", ");
            }
            self.output.push_str(self.type_to_c(&param.ty));
            self.output.push(' ');
            let mangled = self.mangle_var(&param.name);
            self.output.push_str(&mangled);
        }
        self.output.push(')');
        self.writeln(" {");

        self.enter_scope();
        self.in_function = Some(func.name.clone());

        self.emit_block(&func.body)?;

        if matches!(
            func.ret_type.as_ref(),
            Some(Type::Int) | Some(Type::String) | Some(Type::Bool)
        ) {
            self.writeln("return 0;");
        }

        self.exit_scope();
        self.in_function = None;
        self.writeln("}");
        self.writeln("");

        Ok(())
    }

    fn emit_main(&mut self, program: &Program) -> Result<(), CodegenError> {
        self.writeln("int main(void) {");
        self.enter_scope();

        for item in &program.items {
            match item {
                Item::LetStatement(stmt) => {
                    self.emit_let_statement(stmt)?;
                }
                Item::Function(_) => {}
            }
        }

        let has_main = program
            .items
            .iter()
            .any(|item| matches!(item, Item::Function(f) if f.name == "main"));
        if has_main {
            self.writeln("aura_fn_main();");
        }

        self.exit_scope();
        self.writeln("return 0;");
        self.writeln("}");

        Ok(())
    }

    fn emit_let_statement(&mut self, stmt: &LetStmt) -> Result<(), CodegenError> {
        let mangled = self.mangle_var(&stmt.name);
        let c_type = stmt
            .ty
            .as_ref()
            .map(|t| self.type_to_c(t))
            .unwrap_or_else(|| self.infer_type(&stmt.value));
        let value = self.emit_expression(&stmt.value)?;
        self.writeln(&format!("{} {} = {};", c_type, mangled, value));
        Ok(())
    }

    fn infer_type(&self, expr: &Expr) -> &'static str {
        match expr {
            Expr::IntLiteral(_) => "long long",
            Expr::StringLiteral(_) => "AuraString",
            Expr::BoolLiteral(_) => "bool",
            Expr::Identifier(name) => {
                if let Some(ty) = self.lookup_var_type(name) {
                    return self.type_to_c(ty);
                }
                "long long"
            }
            Expr::Binary { op, .. } => {
                if matches!(op, BinOp::Add) {
                    "AuraString"
                } else {
                    "long long"
                }
            }
            Expr::Unary { .. } => "long long",
            Expr::Call { callee, .. } => {
                if callee == "now_millis" {
                    "long long"
                } else {
                    "AuraString"
                }
            }
            Expr::MethodCall { .. } => "AuraString",
        }
    }

    fn emit_block(&mut self, block: &Block) -> Result<(), CodegenError> {
        for stmt in &block.stmts {
            self.emit_statement(stmt)?;
        }
        Ok(())
    }

    fn emit_statement(&mut self, stmt: &Stmt) -> Result<(), CodegenError> {
        match stmt {
            Stmt::Print(expr) => {
                let value = self.emit_expression(expr)?;
                self.writeln(&format!("aura_string_print({});", value));
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_expr = self.emit_expression(cond)?;
                self.writeln(&format!("if ({}) {{", cond_expr));
                self.enter_scope();
                self.emit_block(then_branch)?;
                self.exit_scope();
                self.writeln("}");
                if let Some(else_branch) = else_branch {
                    self.writeln("else {");
                    self.enter_scope();
                    self.emit_block(else_branch)?;
                    self.exit_scope();
                    self.writeln("}");
                }
            }
            Stmt::While { cond, body } => {
                let cond_expr = self.emit_expression(cond)?;
                self.writeln(&format!("while ({}) {{", cond_expr));
                self.enter_scope();
                self.emit_block(body)?;
                self.exit_scope();
                self.writeln("}");
            }
            Stmt::For {
                init,
                cond,
                post,
                body,
            } => {
                let init_str = self.statement_to_string(init)?;
                let cond_expr = self.emit_expression(cond)?;
                let post_str = self.statement_to_string(post)?;
                self.writeln(&format!(
                    "for ({}; {}; {}) {{",
                    init_str, cond_expr, post_str
                ));
                self.enter_scope();
                self.emit_block(body)?;
                self.exit_scope();
                self.writeln("}");
            }
            Stmt::Return(expr) => {
                if let Some(expr) = expr {
                    let value = self.emit_expression(expr)?;
                    self.writeln(&format!("return {};", value));
                } else {
                    self.writeln("return;");
                }
            }
            Stmt::Expr(expr) => {
                let value = self.emit_expression(expr)?;
                self.writeln(&format!("{};", value));
            }
            Stmt::Let(stmt) => {
                self.emit_let_statement(stmt)?;
            }
        }
        Ok(())
    }

    fn statement_to_string(&mut self, stmt: &Stmt) -> Result<String, CodegenError> {
        match stmt {
            Stmt::Expr(expr) => {
                if let Expr::IntLiteral(0) = expr {
                    Ok("".to_string())
                } else {
                    self.emit_expression(expr)
                }
            }
            Stmt::Let(stmt) => {
                let mangled = self.mangle_var(&stmt.name);
                let value = self.emit_expression(&stmt.value)?;
                Ok(format!("{} = {}", mangled, value))
            }
            _ => Ok("".to_string()),
        }
    }

    fn emit_expression(&mut self, expr: &Expr) -> Result<String, CodegenError> {
        match expr {
            Expr::IntLiteral(v) => Ok(v.to_string()),
            Expr::StringLiteral(s) => {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n")
                    .replace('\t', "\\t");
                Ok(format!("aura_string_from_cstr(\"{}\")", escaped))
            }
            Expr::BoolLiteral(v) => Ok(if *v { "true" } else { "false" }.to_string()),
            Expr::Identifier(name) => {
                for depth in (0..=self.scope_depth).rev() {
                    let key = format!("{}@{}", name, depth);
                    if let Some(mangled) = self.var_names.get(&key) {
                        return Ok(mangled.clone());
                    }
                }
                Ok(format!("aura_var_{}_{}", name, self.scope_depth))
            }
            Expr::Binary { op, lhs, rhs } => {
                let lhs_expr = self.emit_expression(lhs)?;
                let rhs_expr = self.emit_expression(rhs)?;

                let lhs_type = self.expr_type(lhs);
                let rhs_type = self.expr_type(rhs);
                let is_string_op = matches!(lhs_type, Some(Type::String))
                    || matches!(rhs_type, Some(Type::String));

                match op {
                    BinOp::Assign => Ok(format!("({} = {})", lhs_expr, rhs_expr)),
                    BinOp::Add if is_string_op => {
                        Ok(format!("aura_string_concat({}, {})", lhs_expr, rhs_expr))
                    }
                    BinOp::Add => Ok(format!("({} + {})", lhs_expr, rhs_expr)),
                    BinOp::Sub => Ok(format!("({} - {})", lhs_expr, rhs_expr)),
                    BinOp::Mul => Ok(format!("({} * {})", lhs_expr, rhs_expr)),
                    BinOp::Div => Ok(format!("({} / {})", lhs_expr, rhs_expr)),
                    BinOp::Mod => Ok(format!("({} % {})", lhs_expr, rhs_expr)),
                    BinOp::Eq if is_string_op => {
                        Ok(format!("aura_string_eq({}, {})", lhs_expr, rhs_expr))
                    }
                    BinOp::Eq => Ok(format!("({} == {})", lhs_expr, rhs_expr)),
                    BinOp::Ne if is_string_op => {
                        Ok(format!("(!aura_string_eq({}, {}))", lhs_expr, rhs_expr))
                    }
                    BinOp::Ne => Ok(format!("({} != {})", lhs_expr, rhs_expr)),
                    BinOp::Lt => Ok(format!("({} < {})", lhs_expr, rhs_expr)),
                    BinOp::Le => Ok(format!("({} <= {})", lhs_expr, rhs_expr)),
                    BinOp::Gt => Ok(format!("({} > {})", lhs_expr, rhs_expr)),
                    BinOp::Ge => Ok(format!("({} >= {})", lhs_expr, rhs_expr)),
                    BinOp::And => Ok(format!("({} && {})", lhs_expr, rhs_expr)),
                    BinOp::Or => Ok(format!("({} || {})", lhs_expr, rhs_expr)),
                }
            }
            Expr::Unary { op, rhs } => {
                let rhs_expr = self.emit_expression(rhs)?;
                match op {
                    UnOp::Neg => Ok(format!("(-{})", rhs_expr)),
                    UnOp::Not => Ok(format!("(!{})", rhs_expr)),
                }
            }
            Expr::Call { callee, args } => {
                let mut arg_exprs = Vec::new();
                for arg in args {
                    arg_exprs.push(self.emit_expression(arg)?);
                }
                let c_name = match callee.as_str() {
                    "print" | "println" => "aura_string_print".to_string(),
                    "sleep_ms" => "aura_sleep_ms".to_string(),
                    "now_millis" => "aura_now_millis".to_string(),
                    _ => self.mangle_fn(callee),
                };
                Ok(format!("{}({})", c_name, arg_exprs.join(", ")))
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
            } => {
                let receiver_expr = self.emit_expression(receiver)?;
                match method.as_str() {
                    "to_string" => Ok(format!("aura_string_from_int({})", receiver_expr)),
                    "repeat" => {
                        let mut arg_exprs = Vec::new();
                        for arg in args {
                            arg_exprs.push(self.emit_expression(arg)?);
                        }
                        Ok(format!(
                            "aura_string_repeat({}, {})",
                            receiver_expr,
                            arg_exprs.join(", ")
                        ))
                    }
                    _ => Err(CodegenError::Message(format!("Unknown method: {}", method))),
                }
            }
        }
    }

    fn expr_type(&self, expr: &Expr) -> Option<Type> {
        match expr {
            Expr::IntLiteral(_) => Some(Type::Int),
            Expr::StringLiteral(_) => Some(Type::String),
            Expr::BoolLiteral(_) => Some(Type::Bool),
            Expr::Identifier(name) => self.lookup_var_type(name).cloned(),
            Expr::Binary { op, lhs, rhs } => {
                let lhs_ty = self.expr_type(lhs);
                let rhs_ty = self.expr_type(rhs);
                match op {
                    BinOp::Add => {
                        if matches!(lhs_ty, Some(Type::String))
                            || matches!(rhs_ty, Some(Type::String))
                        {
                            Some(Type::String)
                        } else {
                            Some(Type::Int)
                        }
                    }
                    BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => Some(Type::Int),
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        Some(Type::Bool)
                    }
                    BinOp::And | BinOp::Or => Some(Type::Bool),
                    BinOp::Assign => rhs_ty,
                }
            }
            Expr::Unary { .. } => Some(Type::Int),
            Expr::Call { callee, .. } => {
                if let Some(info) = self.symbols.resolve(callee) {
                    if info.is_function {
                        return info.return_type.clone();
                    }
                }
                if callee == "now_millis" {
                    Some(Type::Int)
                } else {
                    Some(Type::String)
                }
            }
            Expr::MethodCall {
                receiver, method, ..
            } => {
                let recv_ty = self.expr_type(receiver);
                match (recv_ty, method.as_str()) {
                    (Some(Type::Int), "to_string") => Some(Type::String),
                    (Some(Type::String), "repeat") => Some(Type::String),
                    _ => Some(Type::String),
                }
            }
        }
    }
}

pub fn generate_c(program: &AnalyzedProgram) -> Result<String, CodegenError> {
    let mut ctx = CodegenContext::new(program.symbols.clone());
    ctx.generate(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aura_analyzer::analyze;
    use aura_parser::parse;

    #[test]
    fn test_codegen_basic() {
        let source = "fn main() -> Int { return 42; }";
        let program = parse(source).unwrap();
        let analyzed = analyze(program).unwrap();
        let c_code = generate_c(&analyzed).unwrap();
        assert!(c_code.contains("aura_fn_main"));
        assert!(c_code.contains("return 42"));
    }

    #[test]
    fn test_codegen_print() {
        let source = r#"fn main() { print("hello"); return; }"#;
        let program = parse(source).unwrap();
        let analyzed = analyze(program).unwrap();
        let c_code = generate_c(&analyzed).unwrap();
        assert!(c_code.contains("aura_string_print"));
    }
}
