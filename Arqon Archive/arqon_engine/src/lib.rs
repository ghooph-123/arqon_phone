use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

static RANDOM_COUNTER: AtomicU64 = AtomicU64::new(1);

const MAX_SOURCE_BYTES: usize = 1_000_000;
const MAX_CONNECTED_LIBRARIES: usize = 256;
const MAX_LIBRARY_DEPENDENCY_DEPTH: usize = 64;
const MAX_TOKEN_COUNT: usize = 200_000;
const MAX_DELIMITER_DEPTH: usize = 128;
const MAX_UNARY_DEPTH: usize = 128;
const MAX_POWER_DEPTH: usize = 128;
const MAX_OPERATOR_CHAIN: usize = 128;
const MAX_TOTAL_LOOP_ITERATIONS: usize = 1_000_000;
const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_LIST_ITEMS: usize = 10_000;
const MAX_LIST_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    FixedNumber(f64, usize),
    Text(String),
    Bool(bool),
    List(Vec<Value>),
}

impl Value {
    pub fn display(&self) -> String {
        let mut output = String::new();
        self.write_display(&mut output);
        output
    }

    fn write_display(&self, output: &mut String) {
        match self {
            Value::Number(n) => {
                if n.fract() == 0.0 {
                    output.push_str(&format!("{n:.0}"));
                } else {
                    output.push_str(&n.to_string());
                }
            }
            Value::FixedNumber(n, digits) => {
                output.push_str(&format!("{n:.digits$}"));
            }
            Value::Text(text) => output.push_str(text),
            Value::Bool(value) => output.push_str(if *value { "True" } else { "False" }),
            Value::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        output.push_str(", ");
                    }
                    item.write_display(output);
                }
            }
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) | Value::FixedNumber(_, _) => "number",
            Value::Text(_) => "text",
            Value::Bool(_) => "boolean",
            Value::List(_) => "list",
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Value::Number(n) | Value::FixedNumber(n, _) => Some(*n),
            _ => None,
        }
    }

    fn estimated_size(&self) -> usize {
        let own_size = std::mem::size_of::<Value>();
        match self {
            Value::Text(text) => own_size.saturating_add(text.len()),
            Value::FixedNumber(_, precision) => own_size.saturating_add(*precision),
            Value::List(items) => items.iter().fold(own_size, |size, item| {
                size.saturating_add(item.estimated_size())
            }),
            _ => own_size,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArqonError {
    pub kind: &'static str,
    pub message: String,
    pub line: usize,
}

impl fmt::Display for ArqonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}. Line: {}", self.kind, self.message, self.line)
    }
}

impl std::error::Error for ArqonError {}

fn error(kind: &'static str, message: impl Into<String>, line: usize) -> ArqonError {
    ArqonError {
        kind,
        message: message.into(),
        line,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Number(f64, usize),
    String(String),
    Identifier(String),

    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Power,

    Equal,
    EqualEqual,
    NotEqual,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,

    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    LeftBrace,
    RightBrace,

    Comma,
    Semicolon,
    Colon,
    DoubleColon,
    Newline,

    End,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
    column: usize,
    tab_prefix: bool,
}

fn push_token(
    tokens: &mut Vec<Token>,
    kind: TokenKind,
    line: usize,
    column: usize,
    tab_prefix: bool,
) -> Result<(), ArqonError> {
    if tokens.len() >= MAX_TOKEN_COUNT {
        return Err(error(
            "Resource Limit Error",
            "Program contains too many tokens",
            line,
        ));
    }
    tokens.push(Token { kind, line, column, tab_prefix });
    Ok(())
}

fn tokenize(source: &str) -> Result<Vec<Token>, ArqonError> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut pos = 0;
    let mut line = 1;
    let mut column = 0usize;
    let mut line_has_tab = false;

    while pos < chars.len() {
        let c = chars[pos];

        if c == ' ' {
            column += 1;
            pos += 1;
            continue;
        }

        if c == '\t' {
            column = (column / 4 + 1) * 4;
            line_has_tab = true;
            pos += 1;
            continue;
        }

        if c == '\r' {
            pos += 1;
            continue;
        }

        if c == '\n' {
            push_token(&mut tokens, TokenKind::Newline, line, column, line_has_tab)?;
            line += 1;
            pos += 1;
            column = 0;
            line_has_tab = false;
            continue;
        }

        if c == '/' && chars.get(pos + 1) == Some(&'/') {
            while pos < chars.len() && chars[pos] != '\n' {
                pos += 1;
                column += 1;
            }
            continue;
        }

        // Имена могут начинаться с цифры.
        // Например, 2age — имя, а не число 2 и имя age.
        if c.is_ascii_digit() {
            let start = pos;
            let token_column = column;
            let token_tab_prefix = line_has_tab;

            while pos < chars.len() && (chars[pos].is_alphanumeric() || chars[pos] == '_') {
                pos += 1;
            }

            let has_letters = chars[start..pos]
                .iter()
                .any(|ch| ch.is_alphabetic() || *ch == '_');

            if has_letters {
                let name: String = chars[start..pos].iter().collect();
                validate_name(&name, line)?;
                column += pos - start;
                push_token(&mut tokens, TokenKind::Identifier(name), line, token_column, token_tab_prefix)?;
                continue;
            }

            let mut precision = 0;

            if pos < chars.len() && chars[pos] == '.' {
                pos += 1;

                while pos < chars.len() && chars[pos].is_ascii_digit() {
                    precision += 1;
                    pos += 1;
                }
            }

            let raw: String = chars[start..pos].iter().collect();
            let number = raw
                .parse::<f64>()
                .map_err(|_| error("Syntax Error", "Invalid number", line))?;

            if !number.is_finite() {
                return Err(error("Syntax Error", "Invalid number", line));
            }

            column += pos - start;
            push_token(&mut tokens, TokenKind::Number(number, precision), line, token_column, token_tab_prefix)?;
            continue;
        }

        if c == '.' && chars.get(pos + 1).is_some_and(|x| x.is_ascii_digit()) {
            let start = pos;
            let token_column = column;
            let token_tab_prefix = line_has_tab;
            pos += 1;
            let mut precision = 0;

            while pos < chars.len() && chars[pos].is_ascii_digit() {
                precision += 1;
                pos += 1;
            }

            let raw: String = chars[start..pos].iter().collect();
            let number = raw
                .parse::<f64>()
                .map_err(|_| error("Syntax Error", "Invalid number", line))?;

            column += pos - start;
            push_token(&mut tokens, TokenKind::Number(number, precision), line, token_column, token_tab_prefix)?;
            continue;
        }

        if c == '"' {
            let start = pos;
            let token_column = column;
            let token_tab_prefix = line_has_tab;
            pos += 1;
            let mut value = String::new();
            let mut closed = false;

            while pos < chars.len() {
                let ch = chars[pos];

                if ch == '"' {
                    pos += 1;
                    closed = true;
                    break;
                }

                if ch == '\n' {
                    return Err(error("Syntax Error", "String cannot cross a line", line));
                }

                if ch == '\\' {
                    pos += 1;

                    if pos >= chars.len() {
                        break;
                    }

                    match chars[pos] {
                        'n' => value.push('\n'),
                        '"' => value.push('"'),
                        '\\' => value.push('\\'),
                        other => {
                            return Err(error(
                                "Syntax Error",
                                format!("Unknown escape sequence '\\{other}'"),
                                line,
                            ));
                        }
                    }

                    pos += 1;
                    continue;
                }

                value.push(ch);
                pos += 1;
            }

            if !closed {
                return Err(error("Syntax Error", "Unclosed string", line));
            }

            column += pos - start;
            push_token(&mut tokens, TokenKind::String(value), line, token_column, token_tab_prefix)?;
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let start = pos;
            let token_column = column;
            let token_tab_prefix = line_has_tab;
            pos += 1;

            while pos < chars.len() && (chars[pos].is_alphanumeric() || chars[pos] == '_') {
                pos += 1;
            }

            let name: String = chars[start..pos].iter().collect();
            validate_name(&name, line)?;

            column += pos - start;
            push_token(&mut tokens, TokenKind::Identifier(name), line, token_column, token_tab_prefix)?;
            continue;
        }

        let token_column = column;
        let token_tab_prefix = line_has_tab;
        let next = chars.get(pos + 1).copied();

        let (kind, advance) = match (c, next) {
            (':', Some(':')) => (TokenKind::DoubleColon, 2),
            ('=', Some('=')) => (TokenKind::EqualEqual, 2),
            ('!', Some('=')) => (TokenKind::NotEqual, 2),
            ('>', Some('=')) => (TokenKind::GreaterEqual, 2),
            ('<', Some('=')) => (TokenKind::LessEqual, 2),
            ('*', Some('*')) => (TokenKind::Power, 2),

            ('+', _) => (TokenKind::Plus, 1),
            ('-', _) => (TokenKind::Minus, 1),
            ('*', _) => (TokenKind::Star, 1),
            ('/', _) => (TokenKind::Slash, 1),
            ('%', _) => (TokenKind::Percent, 1),

            ('=', _) => (TokenKind::Equal, 1),
            ('>', _) => (TokenKind::Greater, 1),
            ('<', _) => (TokenKind::Less, 1),

            ('(', _) => (TokenKind::LeftParen, 1),
            (')', _) => (TokenKind::RightParen, 1),
            ('[', _) => (TokenKind::LeftBracket, 1),
            (']', _) => (TokenKind::RightBracket, 1),
            ('{', _) => (TokenKind::LeftBrace, 1),
            ('}', _) => (TokenKind::RightBrace, 1),

            (',', _) => (TokenKind::Comma, 1),
            (';', _) => (TokenKind::Semicolon, 1),
            (':', _) => (TokenKind::Colon, 1),

            _ => {
                return Err(error(
                    "Syntax Error",
                    format!("Unexpected character '{c}'"),
                    line,
                ));
            }
        };

        push_token(&mut tokens, kind, line, token_column, token_tab_prefix)?;
        pos += advance;
        column += advance;
    }

    push_token(&mut tokens, TokenKind::End, line, column, line_has_tab)?;

    Ok(tokens)
}

fn validate_name(name: &str, line: usize) -> Result<(), ArqonError> {
    if name.is_empty() || name.starts_with('_') || name.ends_with('_') {
        return Err(error(
            "Syntax Error",
            "Variable and function names cannot start or end with '_'",
            line,
        ));
    }

    Ok(())
}

#[derive(Debug, Clone)]
enum Expr {
    Value(Value, usize),
    Variable(String, usize),
    Index(String, Box<Expr>, usize),
    ListSize(String, usize),
    RandomChoice(Vec<Expr>, usize),
    Unary(String, Box<Expr>, usize),
    Binary(Box<Expr>, String, Box<Expr>, usize),
    Call(String, Vec<Expr>, usize),
    Input(Box<Expr>, usize),
    List(Vec<Expr>, usize),
}

#[derive(Debug, Clone)]
enum Stmt {
    Let(String, Expr, usize),
    Change(String, Expr, usize),
    ChangeList(String, Expr, Expr, usize),
    Say(Vec<Expr>, usize),
    Add(String, Option<Expr>, Expr, usize),
    ClearList(String, usize),
    DeleteList(String, Expr, usize),
    ListLoop(String, String, Vec<Stmt>, usize),
    Function(String, Vec<String>, Vec<Stmt>, usize),
    Call(String, Vec<Expr>, usize),
    If(Vec<(Option<Expr>, Vec<Stmt>)>, usize),
    While(Expr, Vec<Stmt>, usize),
    Loop(Expr, Vec<Stmt>, usize),
    Break(usize),
    Return(Expr, usize),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    unary_depth: usize,
    power_depth: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            unary_depth: 0,
            power_depth: 0,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        if !matches!(token.kind, TokenKind::End) {
            self.pos += 1;
        }
        token
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.current().kind) == std::mem::discriminant(kind)
    }

    fn take(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, message: &str) -> Result<Token, ArqonError> {
        if self.check(kind) {
            Ok(self.advance())
        } else {
            Err(error("Syntax Error", message, self.current().line))
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }

    fn open_block(&mut self, keyword_line: usize, keyword_column: usize) -> Result<Token, ArqonError> {
        self.skip_newlines();
        let opening = self.expect(&TokenKind::LeftBrace, "Expected '{' before block body")?;
        if opening.line > keyword_line {
            if opening.line != keyword_line + 1 || opening.column != keyword_column || opening.tab_prefix {
                return Err(error("Syntax Error", "A multiline '{' must be on the next line, aligned with the block keyword, without a tab", opening.line));
            }
        }
        Ok(opening)
    }

    fn close_block(&mut self, opening: &Token, keyword_line: usize) -> Result<Token, ArqonError> {
        let closing = self.expect(&TokenKind::RightBrace, "Expected '}' after block body")?;
        if opening.line > keyword_line && opening.column != closing.column {
            return Err(error("Syntax Error", "A multiline '}' must align with its opening '{'", closing.line));
        }
        Ok(closing)
    }

    fn identifier(&mut self) -> Result<(String, usize), ArqonError> {
        let token = self.advance();
        match token.kind {
            TokenKind::Identifier(name) => Ok((name, token.line)),
            _ => Err(error("Syntax Error", "Expected a name", token.line)),
        }
    }

    fn parse_program(&mut self) -> Result<Vec<Stmt>, ArqonError> {
        let statements = self.parse_statements(false)?;
        if self.check(&TokenKind::RightBrace) {
            return Err(error("Syntax Error", "Unexpected '}'", self.current().line));
        }
        Ok(statements)
    }

    fn parse_statements(&mut self, stop_at_branch: bool) -> Result<Vec<Stmt>, ArqonError> {
        let mut statements = Vec::new();

        loop {
            self.skip_newlines();

            if self.check(&TokenKind::End) || self.check(&TokenKind::RightBrace) {
                break;
            }

            if stop_at_branch {
                if let TokenKind::Identifier(name) = &self.current().kind {
                    if name == "elif" || name == "else" {
                        break;
                    }
                }
            }

            if self.take(&TokenKind::DoubleColon) {
                continue;
            }

            let stmt = self.statement()?;
            statements.push(stmt);

            if self.check(&TokenKind::Newline) || self.check(&TokenKind::DoubleColon) {
                while self.take(&TokenKind::Newline) || self.take(&TokenKind::DoubleColon) {}
            } else if !self.check(&TokenKind::End) && !self.check(&TokenKind::RightBrace) {
                let name_is_branch = matches!(
                    &self.current().kind,
                    TokenKind::Identifier(n) if n == "elif" || n == "else"
                );

                if !name_is_branch {
                    return Err(error(
                        "Syntax Error",
                        "Expected a new line or '::' between commands",
                        self.current().line,
                    ));
                }
            }
        }

        Ok(statements)
    }

    fn statement(&mut self) -> Result<Stmt, ArqonError> {
        let token = self.advance();
        let line = token.line;

        match token.kind {
            TokenKind::Identifier(name) if name == "let" => {
                let (variable, _) = self.identifier()?;
                self.expect(&TokenKind::Equal, "Expected '=' after variable name")?;
                let value = self.expression()?;
                Ok(Stmt::Let(variable, value, line))
            }

            TokenKind::Identifier(name) if name == "ch" => {
                let (variable, _) = self.identifier()?;
                if matches!(&self.current().kind, TokenKind::Identifier(n) if n == "nm") {
                    self.advance();
                    let index = self.expression()?;
                    self.expect(&TokenKind::Equal, "Expected '=' after list index")?;
                    let value = self.expression()?;
                    Ok(Stmt::ChangeList(variable, index, value, line))
                } else {
                    self.expect(&TokenKind::Equal, "Expected '=' after variable name")?;
                    let value = self.expression()?;
                    Ok(Stmt::Change(variable, value, line))
                }
            }

            TokenKind::Identifier(name) if name == "say" => {
                self.expect(&TokenKind::LeftParen, "Expected '(' after say")?;
                let mut args = Vec::new();

                if !self.check(&TokenKind::RightParen) {
                    loop {
                        args.push(self.expression()?);
                        if !self.take(&TokenKind::Comma) {
                            break;
                        }
                    }
                }

                self.expect(&TokenKind::RightParen, "Expected ')' after say arguments")?;
                Ok(Stmt::Say(args, line))
            }

            TokenKind::Identifier(name) if name == "fn" => {
                let (function, _) = self.identifier()?;
                self.expect(&TokenKind::LeftParen, "Expected '(' after function name")?;

                let mut params = Vec::new();

                if !self.check(&TokenKind::RightParen) {
                    loop {
                        let (param, param_line) = self.identifier()?;
                        if params.contains(&param) {
                            return Err(error(
                                "Name Error",
                                format!("Duplicate parameter '{param}'"),
                                param_line,
                            ));
                        }
                        params.push(param);

                        if !self.take(&TokenKind::Comma) {
                            break;
                        }
                    }
                }

                self.expect(&TokenKind::RightParen, "Expected ')' after parameters")?;
                self.expect(&TokenKind::Colon, "Expected ':' after function declaration")?;
                let opening = self.open_block(line, token.column)?;

                let body = self.parse_statements(false)?;
                self.close_block(&opening, line)?;

                Ok(Stmt::Function(function, params, body, line))
            }

            TokenKind::Identifier(name) if name == "call" => {
                let (function, _) = self.identifier()?;
                let args = if self.check(&TokenKind::LeftParen) {
                    self.arguments()?
                } else {
                    Vec::new()
                };
                Ok(Stmt::Call(function, args, line))
            }

            TokenKind::Identifier(name) if name == "if" => self.parse_if(line, token.column),

            TokenKind::Identifier(name) if name == "while" => {
                let condition = self.expression()?;
                self.expect(&TokenKind::Colon, "Expected ':' after while condition")?;
                let opening = self.open_block(line, token.column)?;
                let body = self.parse_statements(false)?;
                self.close_block(&opening, line)?;
                Ok(Stmt::While(condition, body, line))
            }

            TokenKind::Identifier(name) if name == "lp" => {
                let loop_stmt = if let TokenKind::Identifier(list_name) = &self.current().kind {
                    if matches!(self.tokens.get(self.pos + 1).map(|t| &t.kind), Some(TokenKind::Identifier(as_word)) if as_word == "as") {
                        let list_name = list_name.clone();
                        self.advance();
                        self.advance();
                        let (item_name, _) = self.identifier()?;
                        self.expect(&TokenKind::Colon, "Expected ':' after lp list iterator")?;
                        let opening = self.open_block(line, token.column)?;
                        let body = self.parse_statements(false)?;
                        self.close_block(&opening, line)?;
                        Stmt::ListLoop(list_name, item_name, body, line)
                    } else {
                        let count = self.expression()?;
                        self.expect(&TokenKind::Colon, "Expected ':' after lp count")?;
                        let opening = self.open_block(line, token.column)?;
                        let body = self.parse_statements(false)?;
                        self.close_block(&opening, line)?;
                        Stmt::Loop(count, body, line)
                    }
                } else {
                    let count = self.expression()?;
                    self.expect(&TokenKind::Colon, "Expected ':' after lp count")?;
                    let opening = self.open_block(line, token.column)?;
                    let body = self.parse_statements(false)?;
                    self.close_block(&opening, line)?;
                    Stmt::Loop(count, body, line)
                };
                Ok(loop_stmt)
            }

            TokenKind::Identifier(name) if name == "break" => Ok(Stmt::Break(line)),

            TokenKind::Identifier(name) if name == "ret" => {
                let value = self.expression()?;
                Ok(Stmt::Return(value, line))
            }

            TokenKind::Identifier(name) if name == "add" => {
                let (list_name, _) = self.identifier()?;
                let first = self.expression()?;
                let at_end = self.check(&TokenKind::Newline)
                    || self.check(&TokenKind::DoubleColon)
                    || self.check(&TokenKind::RightBrace)
                    || self.check(&TokenKind::End);
                if at_end {
                    Ok(Stmt::Add(list_name, None, first, line))
                } else {
                    let value = self.expression()?;
                    Ok(Stmt::Add(list_name, Some(first), value, line))
                }
            }

            TokenKind::Identifier(name) if name == "clear" => {
                let (list_name, _) = self.identifier()?;
                Ok(Stmt::ClearList(list_name, line))
            }

            TokenKind::Identifier(name) if name == "del" => {
                let (list_name, _) = self.identifier()?;
                let index = self.expression()?;
                Ok(Stmt::DeleteList(list_name, index, line))
            }

            _ => Err(error("Syntax Error", "Unknown command", line)),
        }
    }

    fn parse_if(&mut self, line: usize, keyword_column: usize) -> Result<Stmt, ArqonError> {
        let condition = self.expression()?;
        self.expect(&TokenKind::Colon, "Expected ':' after if condition")?;
        let opening = self.open_block(line, keyword_column)?;

        let mut branches = Vec::new();
        let body = self.parse_statements(true)?;
        branches.push((Some(condition), body));

        loop {
            self.skip_newlines();

            let branch = match &self.current().kind {
                TokenKind::Identifier(name) if name == "elif" => 1,
                TokenKind::Identifier(name) if name == "else" => 2,
                _ => 0,
            };

            if branch == 1 {
                self.advance();
                let condition = self.expression()?;
                self.expect(&TokenKind::Colon, "Expected ':' after elif condition")?;
                self.skip_newlines();
                let body = self.parse_statements(true)?;
                branches.push((Some(condition), body));
            } else if branch == 2 {
                self.advance();
                self.expect(&TokenKind::Colon, "Expected ':' after else")?;
                self.skip_newlines();
                let body = self.parse_statements(false)?;
                branches.push((None, body));
                break;
            } else {
                break;
            }
        }

        self.close_block(&opening, line)?;
        Ok(Stmt::If(branches, line))
    }

    fn arguments(&mut self) -> Result<Vec<Expr>, ArqonError> {
        self.expect(&TokenKind::LeftParen, "Expected '(' before arguments")?;
        let mut args = Vec::new();

        if !self.check(&TokenKind::RightParen) {
            loop {
                args.push(self.expression()?);
                if !self.take(&TokenKind::Comma) {
                    break;
                }
            }
        }

        self.expect(&TokenKind::RightParen, "Expected ')' after arguments")?;
        Ok(args)
    }

    fn random_arguments(&mut self) -> Result<(Vec<Expr>, bool), ArqonError> {
        self.expect(&TokenKind::LeftParen, "Expected '(' before random arguments")?;
        let mut args = Vec::new();
        let mut separator: Option<bool> = None;
        if !self.check(&TokenKind::RightParen) {
            loop {
                args.push(self.expression()?);
                let next = if self.take(&TokenKind::Comma) {
                    Some(false)
                } else if self.take(&TokenKind::Semicolon) {
                    Some(true)
                } else { None };
                let Some(next) = next else { break; };
                if separator.is_some_and(|previous| previous != next) {
                    return Err(error("Syntax Error", "Do not mix ',' and ';' in random arguments", self.current().line));
                }
                separator = Some(next);
            }
        }
        self.expect(&TokenKind::RightParen, "Expected ')' after random arguments")?;
        Ok((args, separator == Some(true)))
    }

    fn expression(&mut self) -> Result<Expr, ArqonError> {
        self.logical_or()
    }

    fn logical_or(&mut self) -> Result<Expr, ArqonError> {
        let mut expr = self.logical_and()?;
        let mut operations = 0usize;

        while matches!(&self.current().kind, TokenKind::Identifier(n) if n == "or") {
            if operations >= MAX_OPERATOR_CHAIN {
                return Err(error("Syntax Error", "Maximum operator chain length exceeded", self.current().line));
            }
            operations += 1;
            let line = self.advance().line;
            let right = self.logical_and()?;
            expr = Expr::Binary(Box::new(expr), "or".into(), Box::new(right), line);
        }

        Ok(expr)
    }

    fn logical_and(&mut self) -> Result<Expr, ArqonError> {
        let mut expr = self.comparison()?;
        let mut operations = 0usize;

        while matches!(&self.current().kind, TokenKind::Identifier(n) if n == "and") {
            if operations >= MAX_OPERATOR_CHAIN {
                return Err(error("Syntax Error", "Maximum operator chain length exceeded", self.current().line));
            }
            operations += 1;
            let line = self.advance().line;
            let right = self.comparison()?;
            expr = Expr::Binary(Box::new(expr), "and".into(), Box::new(right), line);
        }

        Ok(expr)
    }

    fn comparison(&mut self) -> Result<Expr, ArqonError> {
        let mut expr = self.addition()?;
        let mut operations = 0usize;

        loop {
            let op = match self.current().kind {
                TokenKind::EqualEqual => "==",
                TokenKind::NotEqual => "!=",
                TokenKind::Greater => ">",
                TokenKind::Less => "<",
                TokenKind::GreaterEqual => ">=",
                TokenKind::LessEqual => "<=",
                _ => break,
            };

            if operations >= MAX_OPERATOR_CHAIN {
                return Err(error("Syntax Error", "Maximum operator chain length exceeded", self.current().line));
            }
            operations += 1;
            let line = self.advance().line;
            let right = self.addition()?;
            expr = Expr::Binary(Box::new(expr), op.into(), Box::new(right), line);
        }

        Ok(expr)
    }

    fn addition(&mut self) -> Result<Expr, ArqonError> {
        let mut expr = self.multiplication()?;
        let mut operations = 0usize;

        loop {
            let op = match self.current().kind {
                TokenKind::Plus => "+",
                TokenKind::Minus => "-",
                _ => break,
            };

            if operations >= MAX_OPERATOR_CHAIN {
                return Err(error("Syntax Error", "Maximum operator chain length exceeded", self.current().line));
            }
            operations += 1;
            let line = self.advance().line;
            let right = self.multiplication()?;
            expr = Expr::Binary(Box::new(expr), op.into(), Box::new(right), line);
        }

        Ok(expr)
    }

    fn multiplication(&mut self) -> Result<Expr, ArqonError> {
        let mut expr = self.unary()?;
        let mut operations = 0usize;

        loop {
            let op = match self.current().kind {
                TokenKind::Star => "*",
                TokenKind::Slash => "/",
                TokenKind::Percent => "%",
                _ => break,
            };

            if operations >= MAX_OPERATOR_CHAIN {
                return Err(error("Syntax Error", "Maximum operator chain length exceeded", self.current().line));
            }
            operations += 1;
            let line = self.advance().line;
            let right = self.unary()?;
            expr = Expr::Binary(Box::new(expr), op.into(), Box::new(right), line);
        }

        Ok(expr)
    }

    fn power(&mut self) -> Result<Expr, ArqonError> {
        let expr = self.primary()?;

        if self.check(&TokenKind::Power) {
            if self.power_depth >= MAX_POWER_DEPTH {
                return Err(error(
                    "Syntax Error",
                    "Maximum exponentiation nesting depth exceeded",
                    self.current().line,
                ));
            }

            self.advance();
            let line = self.tokens[self.pos - 1].line;
            self.power_depth += 1;
            let right = self.unary();
            self.power_depth -= 1;
            let right = right?;

            Ok(Expr::Binary(
                Box::new(expr),
                "**".into(),
                Box::new(right),
                line,
            ))
        } else {
            Ok(expr)
        }
    }

    fn unary(&mut self) -> Result<Expr, ArqonError> {
        let operator = if self.check(&TokenKind::Minus) {
            Some("-")
        } else if matches!(&self.current().kind, TokenKind::Identifier(n) if n == "not") {
            Some("not")
        } else {
            None
        };

        if let Some(operator) = operator {
            if self.unary_depth >= MAX_UNARY_DEPTH {
                return Err(error(
                    "Syntax Error",
                    "Maximum unary operator nesting depth exceeded",
                    self.current().line,
                ));
            }

            let line = self.advance().line;
            self.unary_depth += 1;
            let expression = self.unary();
            self.unary_depth -= 1;
            return Ok(Expr::Unary(operator.into(), Box::new(expression?), line));
        }

        self.power()
    }

    fn primary(&mut self) -> Result<Expr, ArqonError> {
        let token = self.advance();

        match token.kind {
            TokenKind::Number(n, precision) => {
                if precision == 0 {
                    Ok(Expr::Value(Value::Number(n), token.line))
                } else {
                    Ok(Expr::Value(Value::FixedNumber(n, precision), token.line))
                }
            }

            TokenKind::String(text) => Ok(Expr::Value(Value::Text(text), token.line)),

            TokenKind::Identifier(name) if name == "True" => Ok(Expr::Value(Value::Bool(true), token.line)),

            TokenKind::Identifier(name) if name == "False" => Ok(Expr::Value(Value::Bool(false), token.line)),

            TokenKind::Identifier(name) if name == "call" => {
                let (function, _) = self.identifier()?;
                let args = if self.check(&TokenKind::LeftParen) {
                    self.arguments()?
                } else {
                    Vec::new()
                };
                Ok(Expr::Call(function, args, token.line))
            }

            TokenKind::Identifier(name) if name == "inp" => {
                let args = self.arguments()?;

                if args.len() > 1 {
                    return Err(error(
                        "Syntax Error",
                        "inp accepts only one prompt",
                        token.line,
                    ));
                }

                let prompt = args
                    .into_iter()
                    .next()
                    .unwrap_or(Expr::Value(Value::Text(String::new()), token.line));

                Ok(Expr::Input(Box::new(prompt), token.line))
            }

            TokenKind::Identifier(name) if name == "random" => {
                let (args, is_choice) = self.random_arguments()?;
                if !is_choice && args.len() > 2 {
                    return Err(error("Syntax Error", "random range accepts exactly two comma-separated arguments", token.line));
                }
                if is_choice { Ok(Expr::RandomChoice(args, token.line)) }
                else { Ok(Expr::Call(name, args, token.line)) }
            }

            TokenKind::Identifier(name)
                if (name == "len"
                    || name == "cnt"
                    || name == "round"
                    || name == "str"
                    || name == "num"
                    || name == "abs"
                    || name == "min"
                    || name == "max"
                    || name == "up"
                    || name == "low"
                    || name == "type"
                    || name == "root"
                    || name == "flr"
                    || name == "cel"
                    || name == "has"
                    || name == "cln")
                    && self.check(&TokenKind::LeftParen) =>
            {
                let args = self.arguments()?;
                Ok(Expr::Call(name, args, token.line))
            }

            TokenKind::Identifier(name) => {
                if matches!(&self.current().kind, TokenKind::Identifier(n) if n == "nm") {
                    self.advance();
                    let index_starts = matches!(self.current().kind,
                        TokenKind::Number(_, _) | TokenKind::String(_) | TokenKind::Identifier(_)
                        | TokenKind::Minus | TokenKind::LeftParen | TokenKind::LeftBracket);
                    if index_starts {
                        let index = self.expression()?;
                        Ok(Expr::Index(name, Box::new(index), token.line))
                    } else {
                        Ok(Expr::ListSize(name, token.line))
                    }
                } else if matches!(self.current().kind, TokenKind::Number(_, _)) {
                    let index = self.primary()?;
                    Ok(Expr::Index(name, Box::new(index), token.line))
                } else {
                    Ok(Expr::Variable(name, token.line))
                }
            }

            TokenKind::LeftBracket => {
                let mut items = Vec::new();

                self.skip_newlines();

                if !self.check(&TokenKind::RightBracket) {
                    loop {
                        items.push(self.expression()?);
                        self.skip_newlines();

                        if self.take(&TokenKind::Comma) || self.take(&TokenKind::Semicolon) {
                            self.skip_newlines();
                            if self.check(&TokenKind::RightBracket) {
                                break;
                            }
                            continue;
                        }

                        break;
                    }
                }

                self.expect(&TokenKind::RightBracket, "Expected ']' after list")?;
                Ok(Expr::List(items, token.line))
            }

            TokenKind::LeftParen => {
                let expr = self.expression()?;
                self.expect(&TokenKind::RightParen, "Expected ')'")?;
                Ok(expr)
            }

            _ => Err(error("Syntax Error", "Expected an expression", token.line)),
        }
    }
}

#[derive(Clone)]
struct Function {
    params: Vec<String>,
    body: Vec<Stmt>,
}

enum Flow {
    Normal,
    Break,
    Return(Value),
}

struct Runtime<'a> {
    globals: HashMap<String, Value>,
    locals: Vec<HashMap<String, Value>>,
    functions: Vec<HashMap<String, Function>>,
    output: String,
    input: &'a mut dyn FnMut(&str) -> Result<String, String>,
    on_output: &'a mut dyn FnMut(&str),
    native_function: &'a mut dyn FnMut(&str, Vec<Value>) -> Option<Result<Value, String>>,
    call_depth: usize,
    loop_depth: usize,
    total_loop_iterations: usize,
    replay_seed: Option<u64>,
    replay_random_counter: u64,
    active_list_loops: Vec<String>,
}

impl<'a> Runtime<'a> {
    fn consume_loop_iteration(&mut self, line: usize) -> Result<(), ArqonError> {
        self.total_loop_iterations += 1;
        if self.total_loop_iterations > MAX_TOTAL_LOOP_ITERATIONS {
            return Err(error(
                "Runtime Error",
                "Maximum total loop iteration limit exceeded",
                line,
            ));
        }
        Ok(())
    }

    fn new(
        input: &'a mut dyn FnMut(&str) -> Result<String, String>,
        on_output: &'a mut dyn FnMut(&str),
        native_function: &'a mut dyn FnMut(&str, Vec<Value>) -> Option<Result<Value, String>>,
        replay_seed: Option<u64>,
    ) -> Self {
        Self {
            globals: HashMap::new(),
            locals: Vec::new(),
            functions: vec![HashMap::new()],
            output: String::new(),
            input,
            on_output,
            native_function,
            call_depth: 0,
            loop_depth: 0,
            total_loop_iterations: 0,
            replay_seed,
            replay_random_counter: 0,
            active_list_loops: Vec::new(),
        }
    }

    fn random(&mut self, values: Vec<Value>, line: usize, choice_mode: bool) -> Result<Value, ArqonError> {
        let deterministic_seed = self.replay_seed.map(|seed| {
            let counter = self.replay_random_counter;
            self.replay_random_counter = self.replay_random_counter.saturating_add(1);
            seed.wrapping_add(counter.wrapping_mul(0x9E3779B97F4A7C15))
        });
        random_value(values, line, choice_mode, deterministic_seed)
    }

    fn get(&self, name: &str) -> Option<Value> {
        for scope in self.locals.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value.clone());
            }
        }

        self.globals.get(name).cloned()
    }

    fn declare(&mut self, name: String, value: Value, line: usize) -> Result<(), ArqonError> {
        if let Some(scope) = self.locals.last_mut() {
            if scope.contains_key(&name) {
                return Err(error(
                    "Name Error",
                    format!("'{name}' is already declared in this function"),
                    line,
                ));
            }

            scope.insert(name, value);
        } else {
            if self.globals.contains_key(&name) {
                return Err(error(
                    "Name Error",
                    format!("'{name}' is already declared"),
                    line,
                ));
            }

            self.globals.insert(name, value);
        }

        Ok(())
    }

    fn change(&mut self, name: &str, value: Value, line: usize) -> Result<(), ArqonError> {
        if self.active_list_loops.iter().any(|active| active == name) {
            return Err(error("Runtime Error", format!("List '{name}' cannot be modified while it is being iterated"), line));
        }
        for scope in self.locals.iter_mut().rev() {
            if let Some(old) = scope.get_mut(name) {
                *old = value;
                return Ok(());
            }
        }

        if let Some(old) = self.globals.get_mut(name) {
            *old = value;
            return Ok(());
        }

        Err(error(
            "Name Error",
            format!("'{name}' is not declared"),
            line,
        ))
    }

    fn get_function(&self, name: &str) -> Option<Function> {
        for scope in self.functions.iter().rev() {
            if let Some(function) = scope.get(name) {
                return Some(function.clone());
            }
        }
        None
    }

    fn evaluate_arguments(
        &mut self,
        expressions: &[Expr],
        line: usize,
    ) -> Result<Vec<Value>, ArqonError> {
        if expressions.len() > MAX_LIST_ITEMS {
            return Err(error(
                "Resource Limit Error",
                "Argument list exceeds the maximum supported item count",
                line,
            ));
        }

        let mut values = Vec::with_capacity(expressions.len());
        let mut total_size = std::mem::size_of::<Value>();

        for expression in expressions {
            let value = self.evaluate(expression)?;
            total_size = total_size.saturating_add(value.estimated_size());

            if total_size > MAX_LIST_BYTES {
                return Err(error(
                    "Resource Limit Error",
                    "Argument values exceed the maximum supported size",
                    line,
                ));
            }

            values.push(value);
        }

        Ok(values)
    }

    fn evaluate_has(&mut self, args: &[Expr], line: usize) -> Result<Value, ArqonError> {
        if args.len() != 2 {
            return Err(error("Argument Error", "has expects two arguments", line));
        }
        let list_name = match &args[0] {
            Expr::Variable(variable, _) => variable,
            _ => return Err(error("Type Error", "has expects a list variable as its first argument", line)),
        };
        let list = self.get(list_name)
            .ok_or_else(|| error("Name Error", format!("Unknown name '{list_name}'"), line))?;
        let items = match list {
            Value::List(items) => items,
            other => return Err(error("Type Error", format!("has expects a list, got {}", other.type_name()), line)),
        };
        let sought = self.evaluate(&args[1])?;
        Ok(Value::Bool(items.iter().any(|item| strict_value_equal(item, &sought))))
    }

    fn evaluate_cln(&mut self, args: &[Expr], line: usize) -> Result<Value, ArqonError> {
        if args.len() != 1 {
            return Err(error("Argument Error", "cln expects one argument", line));
        }
        self.evaluate(&args[0])
    }

    fn evaluate(&mut self, expr: &Expr) -> Result<Value, ArqonError> {
        match expr {
            Expr::Value(Value::Text(text), line) => {
                Ok(Value::Text(interpolate(text, self, *line)?))
            }

            Expr::Value(value, _) => Ok(value.clone()),

            Expr::Variable(name, line) => self
                .get(name)
                .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), *line)),

            Expr::ListSize(name, line) => {
                let value = self.get(name)
                    .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), *line))?;
                match value {
                    Value::List(items) => Ok(Value::Number(items.len() as f64)),
                    other => Err(error("Type Error", format!("Expected list, got {}", other.type_name()), *line)),
                }
            }

            Expr::Index(name, index, line) => {
                let list = self.get(name)
                    .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), *line))?;
                let index_number = expect_list_index(self.evaluate(index)?, *line)?;
                match list {
                    Value::List(items) => items.get(index_number).cloned().ok_or_else(|| error(
                        "Index Error",
                        format!("Index {index_number} is out of range. List contains {} elements", items.len()),
                        *line,
                    )),
                    other => Err(error("Type Error", format!("Expected list, got {}", other.type_name()), *line)),
                }
            }

            Expr::RandomChoice(expressions, line) => {
                let values = self.evaluate_arguments(expressions, *line)?;
                self.random(values, *line, true)
            }

            Expr::List(expressions, line) => {
                let mut values = Vec::new();
                let mut total_size = std::mem::size_of::<Value>();
                for expression in expressions {
                    let value = self.evaluate(expression)?;
                    total_size = total_size.saturating_add(value.estimated_size());
                    if values.len() >= MAX_LIST_ITEMS || total_size > MAX_LIST_BYTES {
                        return Err(error(
                            "Resource Limit Error",
                            "List exceeds the maximum supported size",
                            *line,
                        ));
                    }
                    values.push(value);
                }
                Ok(Value::List(values))
            }

            Expr::Input(prompt, line) => {
                let prompt_value = self.evaluate(prompt)?;
                let prompt_text = match prompt_value {
                    Value::Text(text) => text,
                    other => {
                        return Err(error(
                            "Type Error",
                            format!("inp prompt must be text, got {}", other.type_name()),
                            *line,
                        ));
                    }
                };

                let entered = (self.input)(&prompt_text)
                    .map_err(|message| error("Runtime Error", message, *line))?;

                if entered.len() > MAX_TEXT_BYTES {
                    return Err(error(
                        "Resource Limit Error",
                        "Maximum text value size exceeded",
                        *line,
                    ));
                }

                Ok(Value::Text(entered))
            }

            Expr::Unary(operator, expression, line) => {
                let value = self.evaluate(expression)?;

                match (operator.as_str(), value) {
                    ("-", Value::Number(n)) => Ok(Value::Number(-n)),
                    ("-", Value::FixedNumber(n, p)) => Ok(Value::FixedNumber(-n, p)),
                    ("not", Value::Bool(value)) => Ok(Value::Bool(!value)),

                    ("-", other) => Err(error(
                        "Type Error",
                        format!("Unary minus requires a number, got {}", other.type_name()),
                        *line,
                    )),

                    ("not", other) => Err(error(
                        "Type Error",
                        format!("not requires a boolean, got {}", other.type_name()),
                        *line,
                    )),

                    _ => Err(error("Syntax Error", "Unknown unary operator", *line)),
                }
            }

            Expr::Binary(left, operator, right, line) => {
                let a = self.evaluate(left)?;

                if operator == "and" {
                    let left_bool = expect_bool(a, *line)?;
                    if !left_bool {
                        return Ok(Value::Bool(false));
                    }
                    return Ok(Value::Bool(expect_bool(self.evaluate(right)?, *line)?));
                }

                if operator == "or" {
                    let left_bool = expect_bool(a, *line)?;
                    if left_bool {
                        return Ok(Value::Bool(true));
                    }
                    return Ok(Value::Bool(expect_bool(self.evaluate(right)?, *line)?));
                }

                let b = self.evaluate(right)?;
                evaluate_binary(a, b, operator, *line)
            }

            Expr::Call(name, args, line) => {
                if name == "has" {
                    return self.evaluate_has(args, *line);
                }
                if name == "cln" {
                    return self.evaluate_cln(args, *line);
                }

                let values = self.evaluate_arguments(args, *line)?;

                match name.as_str() {
                    "len" => {
                        if values.len() != 1 {
                            return Err(error("Argument Error", "len expects one argument", *line));
                        }

                        match &values[0] {
                            Value::Text(text) => Ok(Value::Number(text.chars().count() as f64)),
                            Value::List(items) => Ok(Value::Number(items.len() as f64)),
                            other => Err(error(
                                "Type Error",
                                format!("len expects text or list, got {}", other.type_name()),
                                *line,
                            )),
                        }
                    }

                    "cnt" => {
                        if values.len() != 2 {
                            return Err(error(
                                "Argument Error",
                                "cnt expects two arguments",
                                *line,
                            ));
                        }

                        let text = match &values[0] {
                            Value::Text(s) => s,
                            other => {
                                return Err(error(
                                    "Type Error",
                                    format!("cnt expects text, got {}", other.type_name()),
                                    *line,
                                ));
                            }
                        };

                        let part = match &values[1] {
                            Value::Text(s) => s,
                            other => {
                                return Err(error(
                                    "Type Error",
                                    format!("cnt expects text, got {}", other.type_name()),
                                    *line,
                                ));
                            }
                        };

                        Ok(Value::Bool(text.contains(part)))
                    }

                    "round" => {
                        if values.len() != 2 {
                            return Err(error(
                                "Argument Error",
                                "round expects two arguments",
                                *line,
                            ));
                        }

                        let number = values[0].number().ok_or_else(|| {
                            error(
                                "Type Error",
                                "round expects a number as its first argument",
                                *line,
                            )
                        })?;

                        let digits = values[1].number().ok_or_else(|| {
                            error("Type Error", "round expects a number of digits", *line)
                        })?;

                        if digits < 0.0 || digits > 15.0 || digits.fract() != 0.0 {
                            return Err(error(
                                "Argument Error",
                                "round digits must be an integer from 0 to 15",
                                *line,
                            ));
                        }

                        let factor = 10_f64.powi(digits as i32);
                        let rounded = (number * factor).round() / factor;
                        if !rounded.is_finite() {
                            return Err(error("Overflow Error", "round result is not finite", *line));
                        }
                        Ok(Value::FixedNumber(rounded, digits as usize))
                    }

                    "str" => {
                        if values.len() != 1 {
                            return Err(error(
                                "Argument Error",
                                "str expects one argument",
                                *line,
                            ));
                        }

                        Ok(Value::Text(values[0].display()))
                    }

                    "num" => {
                        if values.len() != 1 {
                            return Err(error(
                                "Argument Error",
                                "num expects one argument",
                                *line,
                            ));
                        }

                        let text = match &values[0] {
                            Value::Text(text) => text.trim(),
                            other => {
                                return Err(error(
                                    "Type Error",
                                    format!("num expects text, got {}", other.type_name()),
                                    *line,
                                ));
                            }
                        };

                        let number = text.parse::<f64>().map_err(|_| {
                            error("Value Error", "num could not convert text to a number", *line)
                        })?;

                        if !number.is_finite() {
                            return Err(error(
                                "Value Error",
                                "num requires a finite number",
                                *line,
                            ));
                        }

                        Ok(Value::Number(number))
                    }

                    "abs" => {
                        if values.len() != 1 {
                            return Err(error("Argument Error", "abs expects one argument", *line));
                        }
                        match &values[0] {
                            Value::Number(number) => Ok(Value::Number(number.abs())),
                            Value::FixedNumber(number, digits) => Ok(Value::FixedNumber(number.abs(), *digits)),
                            other => Err(error(
                                "Type Error",
                                format!("abs expects a number, got {}", other.type_name()),
                                *line,
                            )),
                        }
                    }

                    "min" | "max" => {
                        if values.len() < 2 {
                            return Err(error(
                                "Argument Error",
                                format!("{name} expects at least two arguments"),
                                *line,
                            ));
                        }
                        let mut best = values[0].clone();
                        let mut best_number = best.number().ok_or_else(|| {
                            error("Type Error", format!("{name} expects numbers only"), *line)
                        })?;
                        for value in values.iter().skip(1) {
                            let number = value.number().ok_or_else(|| {
                                error("Type Error", format!("{name} expects numbers only"), *line)
                            })?;
                            let is_better = if name == "min" {
                                number < best_number
                            } else {
                                number > best_number
                            };
                            if is_better {
                                best = value.clone();
                                best_number = number;
                            }
                        }
                        Ok(best)
                    }

                    "up" | "low" => {
                        if values.len() != 1 {
                            return Err(error(
                                "Argument Error",
                                format!("{name} expects one argument"),
                                *line,
                            ));
                        }
                        match &values[0] {
                            Value::Text(text) => {
                                if name == "up" {
                                    Ok(Value::Text(text.to_uppercase()))
                                } else {
                                    Ok(Value::Text(text.to_lowercase()))
                                }
                            }
                            other => Err(error(
                                "Type Error",
                                format!("{name} expects text, got {}", other.type_name()),
                                *line,
                            )),
                        }
                    }

                    "type" => {
                        if values.len() != 1 {
                            return Err(error("Argument Error", "type expects one argument", *line));
                        }
                        let type_name = match values[0].type_name() {
                            "number" => "Number",
                            "text" => "Text",
                            "boolean" => "Boolean",
                            "list" => "List",
                            other => return Err(error(
                                "Type Error",
                                format!("Unknown runtime value type '{other}'"),
                                *line,
                            )),
                        };
                        Ok(Value::Text(type_name.to_string()))
                    }

                    "root" => {
                        if values.len() != 1 {
                            return Err(error("Argument Error", "root expects one argument", *line));
                        }
                        let number = values[0].number().ok_or_else(|| {
                            error("Type Error", "root expects a number", *line)
                        })?;
                        if number < 0.0 {
                            return Err(error("Value Error", "root requires a non-negative number", *line));
                        }
                        Ok(Value::Number(number.sqrt()))
                    }

                    "flr" | "cel" => {
                        if values.len() != 1 {
                            return Err(error("Argument Error", format!("{name} expects one argument"), *line));
                        }
                        let number = values[0].number().ok_or_else(|| {
                            error("Type Error", format!("{name} expects a number"), *line)
                        })?;
                        let result = if name == "flr" { number.floor() } else { number.ceil() };
                        if !result.is_finite() {
                            return Err(error("Overflow Error", format!("{name} result is not finite"), *line));
                        }
                        Ok(Value::Number(result))
                    }

                    "random" => self.random(values, *line, false),

                    _ => self.call_function(name, values, *line),
                }
            }
        }
    }

    fn call_function(
        &mut self,
        name: &str,
        args: Vec<Value>,
        line: usize,
    ) -> Result<Value, ArqonError> {
        let function = match self.get_function(name) {
            Some(function) => function,
            None => {
                return match (self.native_function)(name, args) {
                    Some(Ok(value)) => Ok(value),
                    Some(Err(message)) => Err(error("Native Function Error", message, line)),
                    None => Err(error("Name Error", format!("Unknown function '{name}'"), line)),
                };
            }
        };

        if args.len() != function.params.len() {
            return Err(error(
                "Argument Error",
                format!(
                    "Function '{name}' expects {} arguments, got {}",
                    function.params.len(),
                    args.len()
                ),
                line,
            ));
        }

        if self.call_depth >= 64 {
            return Err(error(
                "Runtime Error",
                "Maximum function call depth exceeded",
                line,
            ));
        }

        let mut scope = HashMap::new();

        for (param, value) in function.params.iter().zip(args) {
            scope.insert(param.clone(), value);
        }

        self.locals.push(scope);
        self.functions.push(HashMap::new());
        self.call_depth += 1;
        let caller_loop_depth = self.loop_depth;
        self.loop_depth = 0;

        let result = self.execute_block(&function.body);

        self.loop_depth = caller_loop_depth;
        self.call_depth -= 1;
        self.functions.pop();
        self.locals.pop();

        match result? {
            Flow::Return(value) => Ok(value),
            Flow::Normal => Ok(Value::Text(String::new())),
            Flow::Break => Err(error(
                "Runtime Error",
                "break cannot leave a function",
                line,
            )),
        }
    }

    fn clear_list(&mut self, name: &str, line: usize) -> Result<(), ArqonError> {
        let list = self.get(name)
            .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), line))?;
        match list {
            Value::List(_) => self.change(name, Value::List(Vec::new()), line),
            other => Err(error("Type Error", format!("clear expects a list, got {}", other.type_name()), line)),
        }
    }

    fn delete_list(&mut self, name: &str, index_expression: &Expr, line: usize) -> Result<(), ArqonError> {
        let index = expect_list_index(self.evaluate(index_expression)?, line)?;
        let list = self.get(name)
            .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), line))?;
        let mut items = match list {
            Value::List(items) => items,
            other => return Err(error("Type Error", format!("del expects a list, got {}", other.type_name()), line)),
        };
        if index >= items.len() {
            return Err(error("Index Error", format!("Index {index} is out of range. List contains {} elements", items.len()), line));
        }
        items.remove(index);
        self.change(name, Value::List(items), line)
    }

    fn execute_list_loop(
        &mut self,
        list_name: &str,
        item_name: &str,
        body: &[Stmt],
        line: usize,
    ) -> Result<Flow, ArqonError> {
        let list = self.get(list_name)
            .ok_or_else(|| error("Name Error", format!("Unknown name '{list_name}'"), line))?;
        let items = match list {
            Value::List(items) => items,
            other => return Err(error("Type Error", format!("lp expects a list, got {}", other.type_name()), line)),
        };

        self.active_list_loops.push(list_name.to_string());
        self.locals.push(HashMap::new());
        let mut loop_result = Ok(Flow::Normal);

        for item in items {
            if let Err(issue) = self.consume_loop_iteration(line) {
                loop_result = Err(issue);
                break;
            }

            if let Some(scope) = self.locals.last_mut() {
                scope.insert(item_name.to_string(), item);
            } else {
                loop_result = Err(error("Runtime Error", "List-loop scope is unavailable", line));
                break;
            }

            self.loop_depth += 1;
            let result = self.execute_block(body);
            self.loop_depth -= 1;

            match result {
                Ok(Flow::Normal) => {}
                Ok(Flow::Break) => break,
                Ok(Flow::Return(value)) => {
                    loop_result = Ok(Flow::Return(value));
                    break;
                }
                Err(issue) => {
                    loop_result = Err(issue);
                    break;
                }
            }
        }

        self.locals.pop();
        self.active_list_loops.pop();

        match loop_result? {
            Flow::Normal | Flow::Break => Ok(Flow::Normal),
            Flow::Return(value) => Ok(Flow::Return(value)),
        }
    }

    fn execute_block(&mut self, statements: &[Stmt]) -> Result<Flow, ArqonError> {
        for statement in statements {
            match self.execute(statement)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }

        Ok(Flow::Normal)
    }

    fn execute(&mut self, statement: &Stmt) -> Result<Flow, ArqonError> {
        match statement {
            Stmt::Let(name, expression, line) => {
                let value = self.evaluate(expression)?;
                self.declare(name.clone(), value, *line)?;
            }

            Stmt::Change(name, expression, line) => {
                let value = self.evaluate(expression)?;
                self.change(name, value, *line)?;
            }

            Stmt::ChangeList(name, index_expression, value_expression, line) => {
                let index = expect_list_index(self.evaluate(index_expression)?, *line)?;
                let value = self.evaluate(value_expression)?;
                let list_value = self.get(name)
                    .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), *line))?;
                let mut items = match list_value {
                    Value::List(items) => items,
                    other => return Err(error("Type Error", format!("Expected list, got {}", other.type_name()), *line)),
                };
                if index >= items.len() {
                    return Err(error("Index Error", format!("Index {index} is out of range. List contains {} elements", items.len()), *line));
                }
                let previous_size = items[index].estimated_size();
                let replacement_size = value.estimated_size();

                if replacement_size > previous_size {
                    let current_size = items.iter().fold(
                        std::mem::size_of::<Value>(),
                        |size, item| size.saturating_add(item.estimated_size()),
                    );
                    let updated_size = current_size
                        .saturating_sub(previous_size)
                        .saturating_add(replacement_size);

                    if updated_size > MAX_LIST_BYTES {
                        return Err(error(
                            "Resource Limit Error",
                            "List exceeds the maximum supported size",
                            *line,
                        ));
                    }
                }

                items[index] = value;
                self.change(name, Value::List(items), *line)?;
            }

            Stmt::Say(expressions, line) => {
                let mut line_output = String::new();

                for expression in expressions {
                    let part = self.evaluate(expression)?.display();
                    if self.output.len()
                        .saturating_add(line_output.len())
                        .saturating_add(part.len())
                        .saturating_add(1)
                        > MAX_OUTPUT_BYTES
                    {
                        return Err(error(
                            "Runtime Error",
                            "Maximum program output size exceeded",
                            *line,
                        ));
                    }
                    line_output.push_str(&part);
                }

                if self.output
                    .len()
                    .saturating_add(line_output.len())
                    .saturating_add(1)
                    > MAX_OUTPUT_BYTES
                {
                    return Err(error(
                        "Runtime Error",
                        "Maximum program output size exceeded",
                        *line,
                    ));
                }

                self.output.push_str(&line_output);
                self.output.push('\n');
                line_output.push('\n');
                (self.on_output)(&line_output);
            }

            Stmt::ClearList(name, line) => {
                self.clear_list(name, *line)?;
            }

            Stmt::DeleteList(name, index_expression, line) => {
                self.delete_list(name, index_expression, *line)?;
            }

            Stmt::Add(name, index, expression, line) => {
                let index = if let Some(index_expr) = index {
                    Some(expect_list_index(self.evaluate(index_expr)?, *line)?)
                } else {
                    None
                };
                let value = self.evaluate(expression)?;

                let list_value = self
                    .get(name)
                    .ok_or_else(|| error("Name Error", format!("Unknown name '{name}'"), *line))?;

                let mut items = match list_value {
                    Value::List(items) => items,
                    other => {
                        return Err(error(
                            "Type Error",
                            format!("add expects a list, got {}", other.type_name()),
                            *line,
                        ));
                    }
                };

                if let Some(index_number) = index {
                    if index_number > items.len() {
                        return Err(error("Index Error", format!(
                            "Insertion index {index_number} is out of range. List contains {} elements", items.len()
                        ), *line));
                    }
                }

                if items.len() >= MAX_LIST_ITEMS {
                    return Err(error(
                        "Resource Limit Error",
                        "List exceeds the maximum supported item count",
                        *line,
                    ));
                }
                let current_size = items.iter().fold(std::mem::size_of::<Value>(), |size, item| {
                    size.saturating_add(item.estimated_size())
                });
                if current_size.saturating_add(value.estimated_size()) > MAX_LIST_BYTES {
                    return Err(error(
                        "Resource Limit Error",
                        "List exceeds the maximum supported size",
                        *line,
                    ));
                }

                if let Some(index_number) = index {
                    items.insert(index_number, value);
                } else {
                    items.push(value);
                }

                self.change(name, Value::List(items), *line)?;
            }

            Stmt::ListLoop(list_name, item_name, body, line) => {
                return self.execute_list_loop(list_name, item_name, body, *line);
            }

            Stmt::Function(name, params, body, line) => {
                let current = match self.functions.last_mut() {
                    Some(current) => current,
                    None => {
                        return Err(error(
                            "Runtime Error",
                            "Function scope is unavailable",
                            *line,
                        ));
                    }
                };

                if current.contains_key(name) {
                    return Err(error(
                        "Name Error",
                        format!("Function '{name}' is already declared"),
                        *line,
                    ));
                }

                current.insert(
                    name.clone(),
                    Function {
                        params: params.clone(),
                        body: body.clone(),
                    },
                );
            }

            Stmt::Call(name, args, line) => {
                let values = self.evaluate_arguments(args, *line)?;
                self.call_function(name, values, *line)?;
            }

            Stmt::If(branches, line) => {
                for (condition, body) in branches {
                    let should_run = if let Some(condition) = condition {
                        expect_bool(self.evaluate(condition)?, *line)?
                    } else {
                        true
                    };

                    if should_run {
                        match self.execute_block(body)? {
                            Flow::Normal => {}
                            other => return Ok(other),
                        }
                        break;
                    }
                }
            }

            Stmt::While(condition, body, line) => {
                let mut iterations = 0usize;

                loop {
                    let value = self.evaluate(condition)?;
                    if !expect_bool(value, *line)? {
                        break;
                    }

                    self.consume_loop_iteration(*line)?;
                    iterations += 1;
                    if iterations > 1_000_000 {
                        return Err(error(
                            "Runtime Error",
                            "Maximum loop iteration limit exceeded",
                            *line,
                        ));
                    }

                    self.loop_depth += 1;
                    let body_result = self.execute_block(body);
                    self.loop_depth -= 1;
                    match body_result? {
                        Flow::Normal => {}
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                    }
                }
            }

            Stmt::Loop(count, body, line) => {
                let value = self.evaluate(count)?;
                let number = value
                    .number()
                    .ok_or_else(|| error("Type Error", "lp requires a number", *line))?;

                if number < 0.0 || number.fract() != 0.0 {
                    return Err(error(
                        "Value Error",
                        "lp requires a non-negative integer",
                        *line,
                    ));
                }

                if number > 1_000_000.0 {
                    return Err(error("Value Error", "lp count is too large", *line));
                }

                for _ in 0..(number as usize) {
                    self.consume_loop_iteration(*line)?;
                    self.loop_depth += 1;
                    let body_result = self.execute_block(body);
                    self.loop_depth -= 1;
                    match body_result? {
                        Flow::Normal => {}
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                    }
                }
            }

            Stmt::Break(line) => {
                if self.loop_depth == 0 {
                    return Err(error("Runtime Error", "break can only be used inside a loop", *line));
                }
                return Ok(Flow::Break);
            }

            Stmt::Return(expression, line) => {
                if self.call_depth == 0 {
                    return Err(error("Runtime Error", "ret can only be used inside a function", *line));
                }
                return Ok(Flow::Return(self.evaluate(expression)?));
            }
        }

        Ok(Flow::Normal)
    }
}

fn strict_value_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::FixedNumber(a, _), Value::FixedNumber(b, _)) => a == b,
        (Value::Number(a), Value::FixedNumber(b, _)) | (Value::FixedNumber(a, _), Value::Number(b)) => a == b,
        (Value::Text(a), Value::Text(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::List(a), Value::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| strict_value_equal(x, y)),
        _ => false,
    }
}

fn expect_bool(value: Value, line: usize) -> Result<bool, ArqonError> {
    match value {
        Value::Bool(value) => Ok(value),
        other => Err(error(
            "Type Error",
            format!("Expected boolean, got {}", other.type_name()),
            line,
        )),
    }
}

fn expect_list_index(value: Value, line: usize) -> Result<usize, ArqonError> {
    match value {
        Value::Number(number) | Value::FixedNumber(number, _) => {
            if !number.is_finite() || number < 0.0 || number.fract() != 0.0 || number > usize::MAX as f64 {
                return Err(error("Index Error", "List index must be a non-negative integer", line));
            }
            Ok(number as usize)
        }
        Value::Text(text) => text.parse::<usize>().map_err(|_| error(
            "Index Error", "List index input must be a non-negative whole number", line
        )),
        other => Err(error("Type Error", format!("List index must be a number or integer input, got {}", other.type_name()), line)),
    }
}

fn checked_add(
    left: f64,
    right: f64,
    precision: Option<usize>,
    line: usize,
) -> Result<Value, ArqonError> {
    let result = left + right;
    if !result.is_finite() {
        return Err(error("Overflow Error", "Numeric result is not finite", line));
    }

    Ok(match precision {
        Some(digits) => Value::FixedNumber(result, digits),
        None => Value::Number(result),
    })
}

fn list_values_equal(
    left: &[Value],
    right: &[Value],
    line: usize,
) -> Result<bool, ArqonError> {
    if left.len() != right.len() {
        return Ok(false);
    }

    for (a, b) in left.iter().zip(right) {
        let equal = match (a, b) {
            (Value::Number(x), Value::Number(y))
            | (Value::FixedNumber(x, _), Value::Number(y))
            | (Value::Number(x), Value::FixedNumber(y, _))
            | (Value::FixedNumber(x, _), Value::FixedNumber(y, _)) => x == y,
            (Value::Text(x), Value::Text(y)) => x == y,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::List(x), Value::List(y)) => list_values_equal(x, y, line)?,
            _ => {
                return Err(error(
                    "Type Error",
                    format!("Cannot compare {} and {}", a.type_name(), b.type_name()),
                    line,
                ));
            }
        };

        if !equal {
            return Ok(false);
        }
    }

    Ok(true)
}

fn evaluate_binary(
    left: Value,
    right: Value,
    operator: &str,
    line: usize,
) -> Result<Value, ArqonError> {
    match operator {
        "+" => match (left, right) {
            (Value::Number(a), Value::Number(b)) => checked_add(a, b, None, line),
            (Value::FixedNumber(a, p), Value::Number(b))
            | (Value::Number(a), Value::FixedNumber(b, p)) => checked_add(a, b, Some(p), line),
            (Value::FixedNumber(a, p), Value::FixedNumber(b, q)) => {
                checked_add(a, b, Some(p.max(q)), line)
            }
            (Value::Text(a), Value::Text(b)) => {
                if a.len().saturating_add(b.len()) > MAX_TEXT_BYTES {
                    return Err(error(
                        "Resource Limit Error",
                        "Maximum text value size exceeded",
                        line,
                    ));
                }
                Ok(Value::Text(a + &b))
            }
            (a, b) => Err(error(
                "Type Error",
                format!("Cannot add {} and {}", a.type_name(), b.type_name()),
                line,
            )),
        },

        "-" | "*" | "/" | "%" | "**" => {
            let a = left
                .number()
                .ok_or_else(|| error("Type Error", "Expected numbers", line))?;

            let b = right
                .number()
                .ok_or_else(|| error("Type Error", "Expected numbers", line))?;

            if (operator == "/" || operator == "%") && b == 0.0 {
                return Err(error("Zero Division Error", "Division by zero", line));
            }

            let result = match operator {
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                "%" => a % b,
                "**" => a.powf(b),
                _ => return Err(error("Syntax Error", "Unknown arithmetic operator", line)),
            };

            if !result.is_finite() {
                return Err(error(
                    "Overflow Error",
                    "Numeric result is not finite",
                    line,
                ));
            }

            Ok(Value::Number(result))
        }

        "==" | "!=" => {
            let equal = match (&left, &right) {
                (Value::Number(a), Value::Number(b)) => a == b,
                (Value::FixedNumber(a, _), Value::Number(b))
                | (Value::Number(a), Value::FixedNumber(b, _))
                | (Value::FixedNumber(a, _), Value::FixedNumber(b, _)) => a == b,
                (Value::Text(a), Value::Text(b)) => a == b,
                (Value::Bool(a), Value::Bool(b)) => a == b,
                (Value::List(a), Value::List(b)) => list_values_equal(a, b, line)?,
                _ => {
                    return Err(error(
                        "Type Error",
                        format!(
                            "Cannot compare {} and {}",
                            left.type_name(),
                            right.type_name()
                        ),
                        line,
                    ));
                }
            };

            Ok(Value::Bool(if operator == "==" { equal } else { !equal }))
        }

        ">" | "<" | ">=" | "<=" => {
            let ordering = match (&left, &right) {
                (Value::Number(a), Value::Number(b))
                | (Value::FixedNumber(a, _), Value::Number(b))
                | (Value::Number(a), Value::FixedNumber(b, _))
                | (Value::FixedNumber(a, _), Value::FixedNumber(b, _)) => Some(a.partial_cmp(b)),

                (Value::Text(a), Value::Text(b)) => Some(a.cmp(b).into()),

                (Value::Bool(_), Value::Bool(_)) => {
                    return Err(error(
                        "Type Error",
                        "Boolean values can only be compared using == and !=",
                        line,
                    ));
                }

                _ => {
                    return Err(error(
                        "Type Error",
                        format!(
                            "Cannot compare {} and {}",
                            left.type_name(),
                            right.type_name()
                        ),
                        line,
                    ));
                }
            };

            let ordering = ordering.ok_or_else(|| {
                error("Runtime Error", "Comparison result is unavailable", line)
            })?;
            let result = match ordering {
                Some(std::cmp::Ordering::Greater) => operator == ">" || operator == ">=",
                Some(std::cmp::Ordering::Less) => operator == "<" || operator == "<=",
                Some(std::cmp::Ordering::Equal) => operator == ">=" || operator == "<=",
                None => false,
            };

            Ok(Value::Bool(result))
        }

        _ => Err(error("Syntax Error", "Unknown operator", line)),
    }
}

fn random_value(values: Vec<Value>, line: usize, choice_mode: bool, deterministic_seed: Option<u64>) -> Result<Value, ArqonError> {
    if values.is_empty() {
        return Err(error("Argument Error", "random requires at least one argument", line));
    }
    let seed = if let Some(seed) = deterministic_seed {
        seed
    } else {
        #[cfg(target_arch = "wasm32")]
        let clock_seed = js_sys::Date::now() as u64;
        #[cfg(not(target_arch = "wasm32"))]
        let clock_seed =
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
        clock_seed ^ RANDOM_COUNTER.fetch_add(1, Ordering::Relaxed)
    };
    let mut state = seed.wrapping_add(0x9E3779B97F4A7C15);
    state ^= state >> 30;
    state = state.wrapping_mul(0xBF58476D1CE4E5B9);
    state ^= state >> 27;
    state = state.wrapping_mul(0x94D049BB133111EB);
    state ^= state >> 31;

    if choice_mode {
        if values.len() < 2 {
            return Err(error("Argument Error", "random choice requires at least two options", line));
        }
        return Ok(values[(state as usize) % values.len()].clone());
    }
    if values.len() != 2 {
        return Err(error("Argument Error", "random range requires exactly two numeric arguments", line));
    }
    let (min, max) = match (values[0].number(), values[1].number()) {
        (Some(min), Some(max)) => (min, max),
        _ => return Err(error("Type Error", "random range arguments must be numbers; use ';' to choose options", line)),
    };
    if min > max {
        return Err(error("Value Error", "random minimum cannot be greater than maximum", line));
    }
    let precision = match (&values[0], &values[1]) {
        (Value::FixedNumber(_, a), Value::FixedNumber(_, b)) => (*a).max(*b),
        (Value::FixedNumber(_, a), _) => *a,
        (_, Value::FixedNumber(_, b)) => *b,
        _ => 0,
    }.min(10);
    let scale = 10_f64.powi(precision as i32);
    let scaled_min = min * scale;
    let scaled_max = max * scale;
    let i64_min = i64::MIN as f64;
    let i64_max_exclusive = -(i64::MIN as f64);

    if !scaled_min.is_finite()
        || !scaled_max.is_finite()
        || scaled_min < i64_min
        || scaled_min >= i64_max_exclusive
        || scaled_max < i64_min
        || scaled_max >= i64_max_exclusive
    {
        return Err(error("Value Error", "Random range exceeds the supported numeric range", line));
    }

    let low_float = scaled_min.ceil();
    let high_float = scaled_max.floor();

    if low_float > high_float {
        return Err(error("Value Error", "No values fit the requested random precision", line));
    }

    if low_float < i64_min
        || low_float >= i64_max_exclusive
        || high_float < i64_min
        || high_float >= i64_max_exclusive
    {
        return Err(error("Value Error", "Random range exceeds the supported numeric range", line));
    }

    let low = low_float as i64;
    let high = high_float as i64;
    let range = (high as i128 - low as i128 + 1) as u128;
    let offset = (state as u128) % range;
    let result = (low as i128 + offset as i128) as i64;
    if precision == 0 { Ok(Value::Number(result as f64)) }
    else { Ok(Value::FixedNumber(result as f64 / scale, precision)) }
}

fn append_interpolated(
    output: &mut String,
    value: &str,
    line: usize,
) -> Result<(), ArqonError> {
    if output.len().saturating_add(value.len()) > MAX_TEXT_BYTES {
        return Err(error(
            "Resource Limit Error",
            "Maximum interpolated text size exceeded",
            line,
        ));
    }
    output.push_str(value);
    Ok(())
}

fn interpolate(text: &str, runtime: &Runtime<'_>, line: usize) -> Result<String, ArqonError> {
    let mut result = String::new();
    let mut chars = text.chars().peekable();

    while let Some(character) = chars.next() {
        if character == '{' {
            let mut name = String::new();
            let mut closed = false;

            while let Some(next) = chars.next() {
                if next == '}' {
                    closed = true;
                    break;
                }
                name.push(next);
            }

            if closed {
                if let Some(value) = runtime.get(&name) {
                    append_interpolated(&mut result, &value.display(), line)?;
                } else {
                    append_interpolated(&mut result, "{", line)?;
                    append_interpolated(&mut result, &name, line)?;
                    append_interpolated(&mut result, "}", line)?;
                }
            } else {
                append_interpolated(&mut result, "{", line)?;
                append_interpolated(&mut result, &name, line)?;
            }
        } else {
            let mut buffer = [0; 4];
            append_interpolated(&mut result, character.encode_utf8(&mut buffer), line)?;
        }
    }

    Ok(result)
}

/// Resolves leading `lib name` directives using the supplied library source map.
/// Directives are accepted before the program body; blank lines and // comments may appear between them.
fn split_library_directives(source: &str) -> Result<(Vec<(String, usize)>, usize), ArqonError> {
    let mut directives = Vec::new();
    let mut body_start = 0usize;

    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            body_start = index + 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("lib ") {
            let name = rest.trim();
            if name.is_empty()
                || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
                || name.starts_with('_')
                || name.ends_with('_')
            {
                return Err(error("Syntax Error", "Expected a valid library name after 'lib'", index + 1));
            }
            if directives.len() >= MAX_CONNECTED_LIBRARIES {
                return Err(error("Resource Limit Error", "Program connects more than 256 libraries", index + 1));
            }
            directives.push((name.to_string(), index + 1));
            body_start = index + 1;
            continue;
        }
        break;
    }

    Ok((directives, body_start))
}

#[derive(Clone)]
struct SourceLineOrigin {
    library: Option<String>,
    line: usize,
}

struct ResolvedSource {
    text: String,
    origins: Vec<SourceLineOrigin>,
}

fn append_library_source(
    name: &str,
    libraries: &HashMap<String, String>,
    visiting: &mut Vec<String>,
    loaded: &mut HashSet<String>,
    library_source_bytes: &mut usize,
    output: &mut String,
    origins: &mut Vec<SourceLineOrigin>,
) -> Result<(), ArqonError> {
    if loaded.contains(name) {
        return Ok(());
    }
    if loaded.len().saturating_add(visiting.len()) >= MAX_CONNECTED_LIBRARIES {
        return Err(error("Resource Limit Error", "Connected libraries exceed the 256 library limit", 1));
    }
    if visiting.len() >= MAX_LIBRARY_DEPENDENCY_DEPTH {
        return Err(error("Resource Limit Error", "Library dependency depth exceeds 64", 1));
    }
    if visiting.iter().any(|entry| entry == name) {
        let mut cycle = visiting.clone();
        cycle.push(name.to_string());
        return Err(error(
            "Library Error",
            format!("Circular library dependency: {}", cycle.join(" -> ")),
            1,
        ));
    }

    let source = libraries.get(name).ok_or_else(|| {
        error("Library Error", format!("Library '{name}' was not found"), 1)
    })?;
    *library_source_bytes = library_source_bytes.saturating_add(source.len());
    if *library_source_bytes > MAX_SOURCE_BYTES {
        return Err(error("Resource Limit Error", "Connected library source exceeds the 1 MiB source limit", 1));
    }
    let (dependencies, body_start) = split_library_directives(source).map_err(|mut issue| {
        issue.message = format!("In library '{name}': {}", issue.message);
        issue
    })?;

    let mut seen_dependencies = HashSet::new();
    for (dependency, line) in dependencies {
        if !seen_dependencies.insert(dependency.clone()) {
            return Err(error(
                "Library Error",
                format!("Library '{name}' connects dependency '{dependency}' more than once"),
                line,
            ));
        }
        visiting.push(name.to_string());
        let result = append_library_source(&dependency, libraries, visiting, loaded, library_source_bytes, output, origins);
        visiting.pop();
        result.map_err(|mut issue| {
            issue.message = format!("Dependency of library '{name}': {}", issue.message);
            issue
        })?;
    }

    for (line_index, line) in source.lines().enumerate().skip(body_start) {
        let extra = line.len().saturating_add(1);
        if extra > MAX_SOURCE_BYTES.saturating_sub(output.len()) {
            return Err(error(
                "Resource Limit Error",
                "Connected libraries exceed the maximum supported source size",
                line_index + 1,
            ));
        }
        output.push_str(line);
        output.push('\n');
        origins.push(SourceLineOrigin { library: Some(name.to_string()), line: line_index + 1 });
    }
    loaded.insert(name.to_string());
    Ok(())
}

fn resolve_library_source(
    source: &str,
    libraries: &HashMap<String, String>,
) -> Result<ResolvedSource, ArqonError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error("Resource Limit Error", "Program source exceeds the maximum supported size", 1));
    }

    let (directives, body_start) = split_library_directives(source)?;
    let mut resolved = String::new();
    let mut origins = Vec::new();

    if directives.is_empty() {
        for (line_index, line) in source.lines().enumerate() {
            resolved.push_str(line);
            resolved.push('\n');
            origins.push(SourceLineOrigin { library: None, line: line_index + 1 });
        }
        if !source.ends_with('\n') && !resolved.is_empty() {
            resolved.pop();
        }
        return Ok(ResolvedSource { text: resolved, origins });
    }

    let mut selected = HashSet::new();
    let mut loaded = HashSet::new();
    let mut visiting = Vec::new();
    let mut library_source_bytes = 0usize;

    for (name, line) in directives {
        if !selected.insert(name.clone()) {
            return Err(error(
                "Library Error",
                format!("Library '{name}' is already connected"),
                line,
            ));
        }
        if !libraries.contains_key(&name) {
            return Err(error("Library Error", format!("Library '{name}' was not found"), line));
        }
        append_library_source(
            &name,
            libraries,
            &mut visiting,
            &mut loaded,
            &mut library_source_bytes,
            &mut resolved,
            &mut origins,
        )?;
    }

    for (line_index, line) in source.lines().enumerate().skip(body_start) {
        let extra = line.len().saturating_add(1);
        if extra > MAX_SOURCE_BYTES.saturating_sub(resolved.len()) {
            return Err(error(
                "Resource Limit Error",
                "Program source with connected libraries exceeds the maximum supported size",
                line_index + 1,
            ));
        }
        resolved.push_str(line);
        resolved.push('\n');
        origins.push(SourceLineOrigin { library: None, line: line_index + 1 });
    }
    if !source.ends_with('\n') && !resolved.is_empty() {
        resolved.pop();
    }
    Ok(ResolvedSource { text: resolved, origins })
}

fn map_resolved_error(mut issue: ArqonError, origins: &[SourceLineOrigin]) -> ArqonError {
    if let Some(origin) = origins.get(issue.line.saturating_sub(1)) {
        issue.line = origin.line;
        if let Some(library) = &origin.library {
            issue.message = format!("In library '{library}': {}", issue.message);
        }
    }
    issue
}

pub fn run(source: &str) -> Result<String, String> {
    run_with_input(source, |_| {
        Err("Input is not available in this execution mode".into())
    })
    .map_err(|e| e.to_string())
}

pub fn run_with_input<F>(source: &str, input: F) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
{
    run_with_io(source, input, |_| {})
}

/// Executes Arqon and reports each completed say() line immediately.
/// The input callback is called at the exact point where inp() is evaluated.
pub fn run_with_io<F, O>(
    source: &str,
    input: F,
    on_output: O,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    run_with_libraries(source, &HashMap::new(), input, on_output)
}

/// Executes a program with explicitly supplied library sources.
/// A source-level `lib name` directive resolves only against this map.
pub fn run_with_libraries<F, O>(
    source: &str,
    libraries: &HashMap<String, String>,
    input: F,
    on_output: O,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    let resolved_source = resolve_library_source(source, libraries)?;
    run_with_io_seeded(&resolved_source.text, input, on_output, None)
        .map_err(|issue| map_resolved_error(issue, &resolved_source.origins))
}

/// Executes a library-backed program with host-provided native functions.
/// Native functions belong to the embedding application and do not change
/// Arqon Core syntax or add language-level built-ins.
pub fn run_with_libraries_and_native_functions<F, O, N>(
    source: &str,
    libraries: &HashMap<String, String>,
    input: F,
    on_output: O,
    mut native_function: N,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
    N: FnMut(&str, Vec<Value>) -> Option<Result<Value, String>>,
{
    let resolved_source = resolve_library_source(source, libraries)?;
    run_with_io_seeded_and_native(
        &resolved_source.text,
        input,
        on_output,
        None,
        &mut native_function,
    ).map_err(|issue| map_resolved_error(issue, &resolved_source.origins))
}

fn run_with_io_seeded<F, O>(
    source: &str,
    input: F,
    on_output: O,
    replay_seed: Option<u64>,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    let mut native_function = |_: &str, _: Vec<Value>| None;
    run_with_io_seeded_and_native(source, input, on_output, replay_seed, &mut native_function)
}

fn run_with_io_seeded_and_native<F, O>(
    source: &str,
    mut input: F,
    mut on_output: O,
    replay_seed: Option<u64>,
    native_function: &mut dyn FnMut(&str, Vec<Value>) -> Option<Result<Value, String>>,
) -> Result<String, ArqonError>
where
    F: FnMut(&str) -> Result<String, String>,
    O: FnMut(&str),
{
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error(
            "Resource Limit Error",
            "Program source exceeds the maximum supported size",
            1,
        ));
    }

    let tokens = tokenize(source)?;
    if tokens.len() > MAX_TOKEN_COUNT {
        return Err(error(
            "Resource Limit Error",
            "Program contains too many tokens",
            1,
        ));
    }

    let mut delimiter_depth = 0usize;
    for token in &tokens {
        match &token.kind {
            TokenKind::LeftParen | TokenKind::LeftBracket | TokenKind::LeftBrace => {
                delimiter_depth += 1;
                if delimiter_depth > MAX_DELIMITER_DEPTH {
                    return Err(error(
                        "Syntax Error",
                        "Maximum nesting depth exceeded",
                        token.line,
                    ));
                }
            }
            TokenKind::RightParen | TokenKind::RightBracket | TokenKind::RightBrace => {
                delimiter_depth = delimiter_depth.saturating_sub(1);
            }
            _ => {}
        }
    }

    let mut parser = Parser::new(tokens);
    let statements = parser.parse_program()?;

    let mut runtime = Runtime::new(&mut input, &mut on_output, native_function, replay_seed);
    runtime.execute_block(&statements)?;

    Ok(runtime.output)
}

/// Result of one browser-editor replay pass. When prompt is Some, collect
/// that input and call run_with_replay again with the full input list.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayOutcome {
    pub output: String,
    pub prompt: Option<String>,
}

const REPLAY_INPUT_REQUIRED: &str = "__ARQON_BROWSER_INPUT_REQUIRED__";
const REPLAY_INPUT_LIMIT: &str = "__ARQON_BROWSER_INPUT_LIMIT__";
const MAX_REPLAY_INPUTS: usize = 64;

fn validate_replay_inputs(inputs: &[String]) -> Result<(), ArqonError> {
    if inputs.len() > MAX_REPLAY_INPUTS {
        return Err(error("Resource Limit Error", "Browser execution supports at most 64 input prompts per run", 1));
    }
    let total_bytes = inputs.iter().fold(0usize, |total, value| total.saturating_add(value.len()));
    if total_bytes > MAX_TEXT_BYTES {
        return Err(error("Resource Limit Error", "Browser replay inputs exceed the 16 MiB total limit", 1));
    }
    Ok(())
}

/// Browser-only resumable execution. The source is replayed with previously
/// entered inputs; a fixed random seed keeps random() results stable.
pub fn run_with_replay(source: &str, inputs: &[String], seed: u64) -> Result<ReplayOutcome, ArqonError> {
    run_with_replay_and_libraries(source, &HashMap::new(), inputs, seed)
}

/// Browser replay execution with explicitly supplied library sources.
pub fn run_with_replay_and_libraries(
    source: &str,
    libraries: &HashMap<String, String>,
    inputs: &[String],
    seed: u64,
) -> Result<ReplayOutcome, ArqonError> {
    let resolved_source = resolve_library_source(source, libraries)?;
    let source = resolved_source.text.as_str();
    validate_replay_inputs(inputs)?;

    let mut input_index = 0usize;
    let mut pending_prompt = None;
    let mut output = String::new();

    let result = run_with_io_seeded(
        source,
        |message| {
            if let Some(value) = inputs.get(input_index) {
                input_index += 1;
                Ok(value.clone())
            } else if input_index >= MAX_REPLAY_INPUTS {
                Err(REPLAY_INPUT_LIMIT.to_string())
            } else {
                pending_prompt = Some(message.to_string());
                Err(REPLAY_INPUT_REQUIRED.to_string())
            }
        },
        |chunk| output.push_str(chunk),
        Some(seed),
    );

    match result {
        Ok(_) => Ok(ReplayOutcome { output, prompt: None }),
        Err(error_value) if error_value.kind == "Runtime Error" && error_value.message == REPLAY_INPUT_REQUIRED =>
            Ok(ReplayOutcome { output, prompt: pending_prompt }),
        Err(error_value)
            if error_value.kind == "Runtime Error" && error_value.message == REPLAY_INPUT_LIMIT =>
        {
            Err(error("Resource Limit Error", "Browser execution supports at most 64 input prompts per run", error_value.line))
        }
        Err(error_value) => Err(map_resolved_error(error_value, &resolved_source.origins)),
    }
}


/// Replays a browser program with host-provided native functions.
/// Native state is rebuilt deterministically whenever the browser resumes after input.
pub fn run_with_replay_and_libraries_and_native_functions<N>(
    source: &str,
    libraries: &HashMap<String, String>,
    inputs: &[String],
    seed: u64,
    mut native_function: N,
) -> Result<ReplayOutcome, ArqonError>
where
    N: FnMut(&str, Vec<Value>) -> Option<Result<Value, String>>,
{
    let resolved_source = resolve_library_source(source, libraries)?;
    let source = resolved_source.text.as_str();
    if inputs.len() > MAX_REPLAY_INPUTS {
        return Err(error("Resource Limit Error", "Browser execution supports at most 64 input prompts per run", 1));
    }

    let mut input_index = 0usize;
    let mut pending_prompt = None;
    let mut output = String::new();

    let result = run_with_io_seeded_and_native(
        source,
        |message| {
            if let Some(value) = inputs.get(input_index) {
                input_index += 1;
                Ok(value.clone())
            } else if input_index >= MAX_REPLAY_INPUTS {
                Err(REPLAY_INPUT_LIMIT.to_string())
            } else {
                pending_prompt = Some(message.to_string());
                Err(REPLAY_INPUT_REQUIRED.to_string())
            }
        },
        |chunk| output.push_str(chunk),
        Some(seed),
        &mut native_function,
    );

    match result {
        Ok(_) => Ok(ReplayOutcome { output, prompt: None }),
        Err(issue) if issue.kind == "Runtime Error" && issue.message == REPLAY_INPUT_REQUIRED =>
            Ok(ReplayOutcome { output, prompt: pending_prompt }),
        Err(issue) if issue.kind == "Runtime Error" && issue.message == REPLAY_INPUT_LIMIT =>
            Err(error("Resource Limit Error", "Browser execution supports at most 64 input prompts per run", issue.line)),
        Err(issue) => Err(map_resolved_error(issue, &resolved_source.origins)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_execution_supports_native_host_functions() {
        let outcome = run_with_replay_and_libraries_and_native_functions(
            r#"let echoed = call native_echo("Arqon")
say(echoed)"#,
            &HashMap::new(),
            &[],
            17,
            |name, args| {
                if name == "native_echo" {
                    Some(Ok(args.into_iter().next().unwrap_or(Value::Bool(false))))
                } else {
                    None
                }
            },
        ).unwrap();
        assert_eq!(outcome.output, "Arqon\n");
        assert!(outcome.prompt.is_none());
    }


    #[test]
    fn version_exists() {
        assert_eq!(VERSION, "1.1.0");
    }

    #[test]
    fn prints_text() {
        assert_eq!(run("say(\"Hello\")").unwrap(), "Hello\n");
    }

    #[test]
    fn calculates_numbers() {
        assert_eq!(run("say(5 + 3)").unwrap(), "8\n");
    }

    #[test]
    fn concatenates_strings() {
        assert_eq!(run("say(\"ABV\" + \"BGDE\")").unwrap(), "ABVBGDE\n");
    }

    #[test]
    fn str_converts_values_to_text() {
        assert_eq!(
            run("say(str(12.5), str(True), str(\"Arqon\"))").unwrap(),
            "12.5TrueArqon\n"
        );
    }

    #[test]
    fn num_converts_text_to_number() {
        assert_eq!(
            run("say(num(\"  12.5  \"), num(\"-3\"))").unwrap(),
            "12.5-3\n"
        );
    }

    #[test]
    fn num_rejects_invalid_text() {
        let error = run("say(num(\"Arqon\"))").unwrap_err();
        assert!(error.contains("Value Error"));
    }

    #[test]
    fn num_rejects_non_text_values() {
        let error = run("say(num(12))").unwrap_err();
        assert!(error.contains("Type Error"));
    }

    #[test]
    fn variables_work() {
        let program = r#"
let name = "Alex"
say("Hello, {name}!")
"#;
        assert_eq!(run(program).unwrap(), "Hello, Alex!\n");
    }

    #[test]
    fn output_is_emitted_in_execution_order_around_multiple_inputs() {
        use std::cell::RefCell;

        let events = RefCell::new(Vec::<String>::new());
        let program = r#"
say("Before first input")
let first = inp("First: ")
say("After first: {first}")
let second = inp("Second: ")
say("After second: {second}")
"#;

        let result = run_with_io(
            program,
            |prompt| {
                events.borrow_mut().push(format!("input:{prompt}"));
                Ok(if prompt == "First: " { "A" } else { "B" }.into())
            },
            |chunk| events.borrow_mut().push(format!("output:{}", chunk.trim_end())),
        ).unwrap();

        assert_eq!(result, "Before first input\nAfter first: A\nAfter second: B\n");
        assert_eq!(
            *events.borrow(),
            vec![
                "output:Before first input",
                "input:First: ",
                "output:After first: A",
                "input:Second: ",
                "output:After second: B",
            ].into_iter().map(str::to_string).collect::<Vec<_>>()
        );
    }

    #[test]
    fn input_callback_is_called() {
        let mut received = String::new();

        run_with_input(
            r#"let name = inp("Name: ")
say(name)"#,
            |prompt| {
                received = prompt.to_string();
                Ok("Alex".into())
            },
        )
        .unwrap();

        assert_eq!(received, "Name: ");
    }

    #[test]
    fn lists_work() {
        let program = r#"
let mods = ["Iris", "Sodium", "OptiFine"]
say(mods)
say(mods 0)
"#;

        assert_eq!(run(program).unwrap(), "Iris, Sodium, OptiFine\nIris\n");
    }

    #[test]
    fn list_add_works() {
        let program = r#"
let mods = ["Iris", "Sodium"]
add mods "OptiFine"
add mods 1 "Lithium"
say(mods)
"#;

        assert_eq!(run(program).unwrap(), "Iris, Lithium, Sodium, OptiFine\n");
    }

    #[test]
    fn if_works() {
        let program = r#"
let age = 20
if age >= 18: {
    say("Adult")
else:
    say("Child")
}
"#;

        assert_eq!(run(program).unwrap(), "Adult\n");
    }

    #[test]
    fn while_works() {
        let program = r#"
let age = 15
while age < 18: {
    ch age = age + 1
}
say(age)
"#;

        assert_eq!(run(program).unwrap(), "18\n");
    }

    #[test]
    fn lp_works() {
        let program = r#"
lp 3: {
    say("Hi")
}
"#;

        assert_eq!(run(program).unwrap(), "Hi\nHi\nHi\n");
    }

    #[test]
    fn functions_and_return_work() {
        let program = r#"
fn double(num): {
    let result = num * 2
    ret result
}
let answer = call double(5)
say(answer)
"#;

        assert_eq!(run(program).unwrap(), "10\n");
    }

    #[test]
    fn local_variable_shadows_global() {
        let program = r#"
let a = 20
fn test(): {
    let a = 15
    say(a)
}
say(a)
call test()
say(a)
"#;

        assert_eq!(run(program).unwrap(), "20\n15\n20\n");
    }

    #[test]
    fn inline_separator_works() {
        assert_eq!(
            run(r#"let a = 5 :: let b = 10 :: say(a + b)"#).unwrap(),
            "15\n"
        );
    }

    #[test]
    fn logical_operators_work() {
        let program = r#"
let age = 20
if age >= 18 and age < 30: {
    say("OK")
else:
    say("No")
}
"#;

        assert_eq!(run(program).unwrap(), "OK\n");
    }

    #[test]
    fn builtins_work() {
        let program = r#"
say(len("Arqon"))
say(cnt("Hello Arqon", "Arqon"))
say(round(3.14159, 2))
"#;
        assert_eq!(run(program).unwrap(), "5\nTrue\n3.14\n");
    }

    #[test]
    fn v11_builtins_work() {
        let program = r#"
say(abs(-15))
say(abs(-2.50))
say(min(8, 3))
say(min(15, 4, 9))
say(max(8, 3))
say(max(15, 4, 9))
say(up("Hello"))
say(low("HELLO"))
say(type(15))
say(type("Hello"))
say(type(True))
say(type([1, 2]))
"#;
        assert_eq!(
            run(program).unwrap(),
            "15\n2.50\n3\n4\n8\n15\nHELLO\nhello\nNumber\nText\nBoolean\nList\n"
        );
    }

    #[test]
    fn root_flr_and_cel_work() {
        let program = r#"
say(root(81))
say(root(0))
say(root(2.25))
say(flr(3.9))
say(flr(-3.2))
say(flr(0))
say(cel(3.2))
say(cel(-3.2))
say(cel(0))
"#;
        assert_eq!(run(program).unwrap(), "9\n0\n1.5\n3\n-4\n0\n4\n-3\n0\n");
    }

    #[test]
    fn root_flr_and_cel_reject_invalid_arguments() {
        assert!(run("say(root())").unwrap_err().contains("Argument Error"));
        assert!(run("say(flr(1, 2))").unwrap_err().contains("Argument Error"));
        assert!(run("say(cel(\"x\"))").unwrap_err().contains("Type Error"));
        assert!(run("say(root(\"x\"))").unwrap_err().contains("Type Error"));
        assert!(run("say(root(-1))").unwrap_err().contains("Value Error"));
    }

    #[test]
    fn v11_nested_text_function_can_transform_input() {
        let program = r#"let name = low(inp("Введите имя"))
say(name)"#;
        assert_eq!(
            run_with_input(program, |_| Ok("MAKAR".into())).unwrap(),
            "makar\n"
        );
    }

    #[test]
    fn v11_numeric_functions_reject_wrong_arguments() {
        assert!(run("say(abs(\"x\"))").unwrap_err().contains("Type Error"));
        assert!(run("say(min(1))").unwrap_err().contains("Argument Error"));
        assert!(run("say(max(1, \"x\"))").unwrap_err().contains("Type Error"));
    }

    #[test]
    fn v11_text_functions_reject_wrong_arguments() {
        assert!(run("say(up(10))").unwrap_err().contains("Type Error"));
        assert!(run("say(low())").unwrap_err().contains("Argument Error"));
        assert!(run("say(type())").unwrap_err().contains("Argument Error"));
    }

    #[test]
    fn clear_and_delete_lists_work() {
        let program = r#"
let mods = ["Iris", "Sodium", "OptiFine"]
del mods 1
say(mods)
clear mods
say(mods nm)
"#;
        assert_eq!(run(program).unwrap(), "Iris, OptiFine\n0\n");
    }

    #[test]
    fn clear_and_delete_validate_types_and_indices() {
        assert!(run("let x = 1 :: clear x").unwrap_err().contains("Type Error"));
        assert!(run("let x = [1] :: del x 2").unwrap_err().contains("Index Error"));
        assert!(run("let x = [1] :: del missing 0").unwrap_err().contains("Name Error"));
    }

    #[test]
    fn has_checks_strict_membership() {
        let program = r#"
let values = [16, "16", True, [1]]
say(has(values, 16))
say(has(values, "16"))
say(has(values, False))
say(has(values, [1]))
"#;
        assert_eq!(run(program).unwrap(), "True\nTrue\nFalse\nTrue\n");
        assert!(run("say(has([1], 1))").unwrap_err().contains("Type Error"));
        assert!(run("let x = 1 :: say(has(x, 1))").unwrap_err().contains("Type Error"));
        assert!(run("let x = [1] :: say(has(x))").unwrap_err().contains("Argument Error"));
    }

    #[test]
    fn cln_deep_copies_lists() {
        let program = r#"
let original = [1, [2, "x"]]
let copied = cln(original)
ch original nm 1 = [3]
say(copied)
say(original)
"#;
        assert_eq!(run(program).unwrap(), "1, 2, x\n1, 3\n");
        assert!(run("say(cln())").unwrap_err().contains("Argument Error"));
        assert!(run("say(cln(1, 2))").unwrap_err().contains("Argument Error"));
        assert!(run("say(cln(missing))").unwrap_err().contains("Name Error"));
    }

    #[test]
    fn list_loop_iterates_and_restores_shadowed_item() {
        let program = r#"
let item = "outside"
let values = [1, "two", True]
lp values as item:
{
    say(type(item), ":", item)
}
say(item)
"#;
        assert_eq!(run(program).unwrap(), "Number:1\nText:two\nBoolean:True\noutside\n");
    }

    #[test]
    fn list_loop_rejects_invalid_sources_and_all_mutation_paths() {
        assert!(run("let value = 3 :: lp value as item: { say(item) }").unwrap_err().contains("Type Error"));
        assert!(run("lp missing as item: { say(item) }").unwrap_err().contains("Name Error"));
        assert!(run("let values = [1] :: lp values as item: { ch values nm 0 = 2 }").unwrap_err().contains("Runtime Error"));
        assert!(run("let values = [1] :: lp values as item: { ch values = [2] }").unwrap_err().contains("Runtime Error"));
        let through_function = r#"
let values = [1]
fn mutate(): {
    clear values
}
lp values as item: {
    call mutate()
}
"#;
        assert!(run(through_function).unwrap_err().contains("Runtime Error"));
        assert_eq!(run("let values = [1] :: let result = [] :: lp values as item: { add result item } :: say(result)").unwrap(), "1\n");
    }

    #[test]
    fn list_loop_handles_empty_lists_and_blocks_mutation() {
        assert_eq!(run("let values = [] :: lp values as item: { say(item) } :: say(\"done\")").unwrap(), "done\n");
        assert!(run("let values = [1] :: lp values as item: { add values 2 }").unwrap_err().contains("Runtime Error"));
        assert!(run("let values = [1] :: lp values as item: { del values 0 }").unwrap_err().contains("Runtime Error"));
        assert!(run("let values = [1] :: lp values as item: { clear values }").unwrap_err().contains("Runtime Error"));
    }

    #[test]
    fn lists_accept_variables_and_function_calls_as_elements() {
        let program = r#"
let name = "Arqon"
let count = 15
fn get_name(): {
    ret "Engine"
}
let values = [name, count, call get_name(), inp()]
say(type(values nm 0), ":", values nm 0)
say(type(values nm 1), ":", values nm 1)
say(type(values nm 2), ":", values nm 2)
say(type(values nm 3), ":", values nm 3)
"#;
        let output = run_with_input(program, |_| Ok("input, with commas".into())).unwrap();
        assert_eq!(output, "Text:Arqon\nNumber:15\nText:Engine\nText:input, with commas\n");
    }

    #[test]
    fn list_loop_preserves_the_existing_counting_loop() {
        assert_eq!(run("lp 3: { say(\"old\") }").unwrap(), "old\nold\nold\n");
    }

    #[test]
    fn aligned_multiline_braces_are_valid_and_misalignment_is_rejected() {
        assert_eq!(run("if True:\n{\n    say(\"ok\")\n}").unwrap(), "ok\n");
        assert!(run("if True:\n    {\n        say(\"bad\")\n    }").unwrap_err().contains("Syntax Error"));
        assert!(run("if True:\n{\n    say(\"bad\")\n    }").unwrap_err().contains("Syntax Error"));
        assert!(run("if True:\n\t{\n    say(\"bad\")\n}").unwrap_err().contains("Syntax Error"));
    }

    #[test]
    fn aligned_multiline_blocks_work_for_functions_conditions_and_loops() {
        let program = r#"
fn answer():
{
    ret 7
}
if False:
{
    say("wrong")
elif True:
    say("correct")
else:
    say("wrong")
}
while False:
{
    say("wrong")
}
lp 0:
{
    say("wrong")
}
say(call answer())
"#;
        assert_eq!(run(program).unwrap(), "correct\n7\n");
        assert!(run("say(\n 1,\n 2\n)").unwrap_err().contains("Syntax Error"));
    }

    #[test]
    fn list_nm_size_and_index_work() {
        let p = r#"let mods = ["Fabric", "OptiFine", "Sodium"]
say(mods nm)
say(mods nm 1)"#;
        assert_eq!(run(p).unwrap(), "3\nOptiFine\n");
    }

    #[test]
    fn list_change_with_nm_works() {
        let p = r#"let mods = ["Fabric", "OptiFine", "Sodium"]
ch mods nm 1 = "Iris"
say(mods)"#;
        assert_eq!(run(p).unwrap(), "Fabric, Iris, Sodium\n");
    }

    #[test]
    fn add_accepts_variable_index_and_value() {
        let p = r#"let mods = ["Fabric", "OptiFine", "Sodium"]
let position = 1
let new_mod = "Iris"
add mods position new_mod
say(mods)"#;
        assert_eq!(run(p).unwrap(), "Fabric, Iris, OptiFine, Sodium\n");
    }

    #[test]
    fn inp_text_can_be_used_as_list_index() {
        let p = r#"let mods = ["Fabric", "OptiFine"]
let position = inp()
say(mods nm position)"#;
        let output = run_with_input(p, |_| Ok("1".into())).unwrap();
        assert_eq!(output, "OptiFine\n");
    }

    #[test]
    fn exponentiation_precedes_unary_minus() {
        assert_eq!(run("say(-2 ** 2)").unwrap(), "-4\n");
    }

    #[test]
    fn random_semicolon_choice_works() {
        let result = run(r#"say(random("A"; "B"; "C"))"#).unwrap();
        assert!(["A\n", "B\n", "C\n"].contains(&result.as_str()));
    }

    #[test]
    fn random_rejects_mixed_separators() {
        assert!(run("say(random(1, 2; 3))").is_err());
    }

    #[test]
    fn addition_overflow_returns_error() {
        let result = run("say(10 ** 308 + 10 ** 308)");
        assert!(result.unwrap_err().contains("Overflow Error"));
    }

    #[test]
    fn fixed_number_addition_overflow_returns_error() {
        let result = run("say(10 ** 308 + 0.0 + 10 ** 308)");
        assert!(result.unwrap_err().contains("Overflow Error"));
    }

    #[test]
    fn round_overflow_returns_error() {
        let result = run("say(round(10 ** 308, 15))");
        assert!(result.unwrap_err().contains("Overflow Error"));
    }

    #[test]
    fn random_rejects_unrepresentable_range_without_panicking() {
        let result = std::panic::catch_unwind(|| {
            run("say(random(-9223372036854775808, 9223372036854775807))")
        });
        assert!(result.is_ok());
        assert!(result.unwrap().is_err());
    }

    #[test]
    fn random_rejects_scaled_overflow_without_panicking() {
        let result = std::panic::catch_unwind(|| {
            run("say(random(10 ** 308, 10 ** 308))")
        });
        assert!(result.is_ok());
        assert!(result.unwrap().is_err());
    }

    #[test]
    fn numeric_values_inside_lists_compare_by_value() {
        assert_eq!(run("let a = [1] :: let b = [1.0] :: say(a == b)").unwrap(), "True\n");
    }

    #[test]
    fn nested_list_numeric_values_compare_by_value() {
        assert_eq!(
            run("let a = [[1]] :: let b = [[1.0]] :: say(a == b)").unwrap(),
            "True\n"
        );
    }

    #[test]
    fn add_evaluates_index_before_value() {
        let program = r#"
let order = 0
fn index(): {
    ch order = order * 10 + 1
    ret 0
}
fn value(): {
    ch order = order * 10 + 2
    ret "X"
}
let items = ["A"]
add items call index() call value()
say(order)
"#;
        assert_eq!(run(program).unwrap(), "12\n");
    }

    #[test]
    fn list_equality_rejects_incompatible_element_types() {
        let result = run(r#"let a = [1] :: let b = ["1"] :: say(a == b)"#);
        assert!(result.unwrap_err().contains("Type Error"));
    }

    #[test]
    fn nested_list_equality_rejects_incompatible_element_types() {
        let result = run("let a = [[True]] :: let b = [[1]] :: say(a == b)");
        assert!(result.unwrap_err().contains("Type Error"));
    }

    #[test]
    fn lists_with_different_lengths_are_not_equal() {
        assert_eq!(
            run("let a = [1, 2] :: let b = [1] :: say(a == b)").unwrap(),
            "False\n"
        );
    }

    #[test]
    fn excessive_delimiter_nesting_returns_error() {
        let source = format!("say({}1{})", "(".repeat(200), ")".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum nesting depth"));
    }

    #[test]
    fn excessive_unary_nesting_returns_error() {
        let source = format!("say({}1)", "-".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum unary operator"));
    }

    #[test]
    fn excessive_operator_chain_returns_error() {
        let source = format!("say({}1)", "1 + ".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum operator chain length"));
    }

    #[test]
    fn excessive_power_nesting_returns_error() {
        let source = format!("say({}1)", "1 ** ".repeat(200));
        assert!(run(&source).unwrap_err().contains("Maximum exponentiation"));
    }

    #[test]
    fn oversized_source_returns_error() {
        let source = " ".repeat(MAX_SOURCE_BYTES + 1);
        assert!(run(&source).unwrap_err().contains("Resource Limit Error"));
    }

    #[test]
    fn nested_loops_obey_global_iteration_budget() {
        let source = "lp 1001: { lp 1001: {} }";
        assert!(run(source).unwrap_err().contains("Maximum total loop iteration"));
    }

    #[test]
    fn text_concatenation_obeys_size_limit() {
        let source = r#"
let text = "x"
let counter = 0
while counter < 25: {
    ch text = text + text
    ch counter = counter + 1
}
say(text)
"#;
        assert!(run(source).unwrap_err().contains("Maximum text value size"));
    }

    #[test]
    fn oversized_input_text_returns_error() {
        let result = run_with_input("say(inp())", |_| Ok("x".repeat(MAX_TEXT_BYTES + 1)));
        assert!(result.unwrap_err().message.contains("Maximum text value size"));
    }

    #[test]
    fn interpolation_expansion_obeys_size_limit() {
        let result = run_with_input(
            "let text = inp() :: say(\"{text}{text}\")",
            |_| Ok("x".repeat(MAX_TEXT_BYTES)),
        );
        assert!(result.unwrap_err().message.contains("Maximum interpolated text size"));
    }

    #[test]
    fn list_item_count_limit_is_enforced() {
        let items = std::iter::repeat("0")
            .take(MAX_LIST_ITEMS + 1)
            .collect::<Vec<_>>()
            .join(",");
        let source = format!("let items = [{items}]");
        assert!(run(&source).unwrap_err().contains("List exceeds the maximum supported"));
    }

    #[test]
    fn fixed_number_precision_counts_toward_list_size_limit() {
        let precision = "1".repeat(900_000);
        let literal = format!("0.{precision}");
        let elements = std::iter::repeat("value")
            .take(19)
            .collect::<Vec<_>>()
            .join(", ");
        let source = format!("\nlet value = {literal} :: let values = [{elements}]");
        let error = run_with_input(&source, |_| Ok(String::new())).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("List exceeds the maximum supported size"));
    }

    #[test]
    fn list_total_size_limit_is_enforced() {
        let chunk = "x".repeat(MAX_LIST_BYTES / 2 + 1);
        let result = run_with_input(
            "let items = [inp()] :: add items inp()",
            |_| Ok(chunk.clone()),
        );
        assert!(result.unwrap_err().message.contains("List exceeds the maximum supported size"));
    }

    #[test]
    fn oversized_output_returns_error() {
        let text = "x".repeat(200);
        let source = format!("let text = \"{text}\" :: lp 100000: {{ say(text) }}");
        assert!(run(&source).unwrap_err().contains("Maximum program output size"));
    }

    #[test]
    fn excessive_token_count_returns_error() {
        let source = "say(0)::".repeat(MAX_TOKEN_COUNT / 5 + 1);
        assert!(run(&source).unwrap_err().contains("too many tokens"));
    }

    #[test]
    fn recursive_function_depth_returns_error() {
        let source = r#"
fn recurse(n): {
    ret call recurse(n + 1)
}
say(call recurse(0))
"#;
        let result = std::panic::catch_unwind(|| run(source));
        assert!(result.is_ok());
        assert!(result.unwrap().unwrap_err().contains("Maximum function call depth"));
    }

    #[test]
    fn interpolation_size_error_reports_the_literal_line() {
        let chunk = "x".repeat(MAX_TEXT_BYTES / 2 + 1);
        let program = r#"let big = inp()
say("{big}{big}")"#;
        let error = run_with_input(program, |_| Ok(chunk.clone())).unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("Maximum interpolated text size"));
    }

    #[test]
    fn say_checks_output_limit_while_building_the_line() {
        let chunk = "x".repeat(MAX_OUTPUT_BYTES / 2 + 1);
        let result = run_with_input(
            "let text = inp() :: say(text, text)",
            |_| Ok(chunk.clone()),
        );
        assert!(result.unwrap_err().message.contains("Maximum program output size"));
    }

    #[test]
    fn empty_say_cannot_exceed_output_limit() {
        let text = "x".repeat(MAX_OUTPUT_BYTES - 1);
        let result = run_with_input(
            "let text = inp() :: say(text) :: say()",
            |_| Ok(text.clone()),
        );
        assert!(result.unwrap_err().message.contains("Maximum program output size"));
    }

    #[test]
    fn function_arguments_obey_aggregate_memory_limit() {
        let chunk = "x".repeat(MAX_LIST_BYTES / 2 + 1);
        let program = r#"
let text = inp()
fn consume(first, second): {
    say("unreachable")
}
call consume(text, text)
"#;
        let result = run_with_input(program, |_| Ok(chunk.clone()));
        assert!(result.unwrap_err().message.contains("Argument values exceed"));
    }

    #[test]
    fn random_choice_arguments_obey_aggregate_memory_limit() {
        let chunk = "x".repeat(MAX_LIST_BYTES / 2 + 1);
        let result = run_with_input(
            "let text = inp() :: say(random(text; text; text))",
            |_| Ok(chunk.clone()),
        );
        assert!(result.unwrap_err().message.contains("Argument values exceed"));
    }

    #[test]
    fn common_user_errors_return_controlled_arqon_errors() {
        let cases = [
            ("say(missing)", "Name Error"),
            ("say(1 / 0)", "Zero Division Error"),
            ("say(1 % 0)", "Zero Division Error"),
            ("say(1 + True)", "Type Error"),
            ("say(-True)", "Type Error"),
            ("say(not 1)", "Type Error"),
            ("say(True < False)", "Type Error"),
            ("if 1: {}", "Type Error"),
            ("break", "Runtime Error"),
            ("ret 1", "Runtime Error"),
            ("let x = 1 :: let x = 2", "Name Error"),
            ("let x = [1] :: say(x nm -1)", "Index Error"),
            ("let x = [1] :: say(x nm 1)", "Index Error"),
            ("let x = [1] :: add x 3 \"x\"", "Index Error"),
            ("let x = 1 :: ch x nm 0 = 2", "Type Error"),
            ("let x = 1 :: add x \"x\"", "Type Error"),
            ("lp -1: {}", "Value Error"),
            ("lp 1.5: {}", "Value Error"),
            ("fn f(a): { ret a } :: call f()", "Argument Error"),
            ("fn f(a): { ret a } :: call f(1, 2)", "Argument Error"),
            ("fn f(a, a): { ret a }", "Name Error"),
            ("say(random(5, 1))", "Value Error"),
            ("say(random(\"A\"))", "Argument Error"),
            ("say(len(True))", "Type Error"),
            ("say(cnt(\"x\", 1))", "Type Error"),
            ("say(round(1, 16))", "Argument Error"),
            ("say(inp(1))", "Type Error"),
            ("say(1, )", "Syntax Error"),
        ];

        for (program, expected_kind) in cases {
            let result = run(program);
            assert!(
                result.as_ref().is_err_and(|message| message.contains(expected_kind)),
                "Expected {expected_kind} for {program:?}, got {result:?}"
            );
        }
    }

    #[test]
    fn logical_operators_short_circuit() {
        assert_eq!(
            run("say(False and missing) :: say(True or missing)").unwrap(),
            "False\nTrue\n"
        );
    }

    #[test]
    fn runtime_errors_report_the_source_line() {
        let error = run_with_input("let value = 1\nsay(missing)", |_| Ok(String::new()))
            .unwrap_err();
        assert_eq!(error.line, 2);
    }

    #[test]
    fn randomized_source_corpus_never_panics() {
        let alphabet = [
            'a', 'Z', '0', '9', '_', ' ', '\n', '\r', '\t', '"', '\\', '/',
            '+', '-', '*', '%', '=', '!', '<', '>', '(', ')', '[', ']', '{', '}',
            ',', ';', ':', '.', 'и', '🙂',
        ];
        let mut state = 0xA7C3_91E5_D42B_680Fu64;

        for case in 0..2_048 {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let length = (state as usize) % 128;
            let mut source = String::with_capacity(length * 4);

            for _ in 0..length {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                source.push(alphabet[(state as usize) % alphabet.len()]);
            }

            let result = std::panic::catch_unwind(|| run(&source));
            assert!(result.is_ok(), "Engine panicked on randomized case {case}: {source:?}");
        }
    }

    #[test]
    fn invalid_programs_never_panic_for_token_triples() {
        let tokens = [
            "let", "say", "if", "fn", "call", "ret", "break", "add", "ch",
            "[", "]", "(", ")", "{", "}", ":", "::", ",", ";", "+",
            "-", "*", "/", "%", "**", "==", "!=", ">", "<", "and",
            "or", "not", "True", "False", "0", "1.2", r#""x""#, "_bad", "bad_",
        ];

        for first in tokens {
            for second in tokens {
                for third in tokens {
                    let source = format!("{first} {second} {third}");
                    let result = std::panic::catch_unwind(|| run(&source));
                    assert!(result.is_ok(), "Engine panicked on: {source}");
                }
            }
        }
    }
    #[test]
    fn browser_replay_pauses_and_resumes_at_each_input_in_order() {
        let program = r#"say("Before first")
let first = inp("First: ")
say("After first: {first}")
let second = inp("Second: ")
say("After second: {second}")"#;

        let first = run_with_replay(program, &[], 123).unwrap();
        assert_eq!(first.output, "Before first\n");
        assert_eq!(first.prompt.as_deref(), Some("First: "));

        let second = run_with_replay(program, &["A".into()], 123).unwrap();
        assert_eq!(second.output, "Before first\nAfter first: A\n");
        assert_eq!(second.prompt.as_deref(), Some("Second: "));

        let complete = run_with_replay(program, &["A".into(), "B".into()], 123).unwrap();
        assert_eq!(complete.output, "Before first\nAfter first: A\nAfter second: B\n");
        assert_eq!(complete.prompt, None);
    }

    #[test]
    fn browser_replay_keeps_random_values_stable_between_passes() {
        let program = r#"let value = random(1, 100000)
say(value)
let answer = inp("Answer: ")
say(value)"#;

        let before_input = run_with_replay(program, &[], 987654).unwrap();
        let after_input = run_with_replay(program, &["ok".into()], 987654).unwrap();

        assert_eq!(before_input.prompt.as_deref(), Some("Answer: "));
        assert_eq!(after_input.prompt, None);
        assert!(after_input.output.starts_with(&before_input.output));
        let lines: Vec<&str> = after_input.output.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], lines[1]);
    }

    #[test]
    fn browser_replay_rejects_excessive_input_count() {
        let inputs = vec![String::new(); MAX_REPLAY_INPUTS];
        let program = (0..=MAX_REPLAY_INPUTS)
            .map(|index| format!("let value{index} = inp()"))
            .collect::<Vec<_>>()
            .join("\n");
        let result = run_with_replay(&program, &inputs, 1);
        assert_eq!(result.unwrap_err().kind, "Resource Limit Error");
    }

}

#[cfg(test)]
mod library_resource_limit_tests {
    use super::*;

    #[test]
    fn dependency_chains_are_rejected_before_they_can_overflow_the_stack() {
        let mut libraries = HashMap::new();
        for index in 0..=MAX_LIBRARY_DEPENDENCY_DEPTH {
            let source = if index == MAX_LIBRARY_DEPENDENCY_DEPTH {
                "say(\"leaf\")".to_string()
            } else {
                format!("lib library{}\nsay(\"node\")", index + 1)
            };
            libraries.insert(format!("library{index}"), source);
        }
        let result = resolve_library_source("lib library0\nsay(\"main\")", &libraries);
        match result {
            Err(error) => assert!(error.to_string().contains("dependency depth exceeds 64")),
            Ok(_) => panic!("dependency chain limit was not enforced"),
        }
    }

    #[test]
    fn too_many_top_level_libraries_are_rejected() {
        let mut libraries = HashMap::new();
        let mut source = String::new();
        for index in 0..=MAX_CONNECTED_LIBRARIES {
            let name = format!("library{index}");
            source.push_str(&format!("lib {name}\n"));
            libraries.insert(name, "say(\"lib\")".to_string());
        }
        source.push_str("say(\"main\")");
        assert!(resolve_library_source(&source, &libraries).is_err());
    }

    #[test]
    fn total_library_source_bytes_are_bounded() {
        let mut libraries = HashMap::new();
        libraries.insert("large".to_string(), format!("say(\"{}\")", "x".repeat(MAX_SOURCE_BYTES)));
        assert!(resolve_library_source("lib large\nsay(\"main\")", &libraries).is_err());
    }
}


#[cfg(test)]
mod replay_input_budget_tests {
    use super::*;

    #[test]
    fn replay_inputs_have_a_total_byte_budget() {
        let inputs = vec![
            "a".repeat(MAX_TEXT_BYTES / 2 + 1),
            "b".repeat(MAX_TEXT_BYTES / 2 + 1),
        ];
        assert!(validate_replay_inputs(&inputs).is_err());
        assert!(run_with_replay("say(\"ok\")", &inputs, 1).is_err());
    }
}


#[cfg(test)]
mod parser_panic_resistance_tests {
    use super::*;

    #[test]
    fn arbitrary_short_utf8_programs_never_panic() {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        for _ in 0..2_048 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let length = (state as usize) % 256;
            let mut bytes = Vec::with_capacity(length);
            for _ in 0..length {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push((state & 0xff) as u8);
            }
            let source = String::from_utf8_lossy(&bytes).into_owned();
            assert!(std::panic::catch_unwind(|| run(&source)).is_ok(), "parser panicked for generated input");
        }
    }
}
