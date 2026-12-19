//! `Expression`, mirroring `core/math/expression.cpp` (tokenizer, the flat
//! node list + priority reduction parser, and the evaluator).

use std::sync::OnceLock;

use crate::error::Error;
use crate::math::{Vector2, Vector3};
use crate::object::{class_db, method, method_with_defaults, register_class, ClassInfo, Object};
use crate::string::GString;
use crate::variant::{evaluate, Array, Dictionary, PackedStringArray, Variant, VariantOperator, VariantType};

const PI: f64 = std::f64::consts::PI;
const TAU: f64 = std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokKind {
    CurlyOpen,
    CurlyClose,
    BracketOpen,
    BracketClose,
    ParenOpen,
    ParenClose,
    Identifier,
    BuiltinFunc,
    SelfTok,
    Constant,
    Colon,
    Comma,
    Period,
    OpIn,
    OpEqual,
    OpNotEqual,
    OpLess,
    OpLessEqual,
    OpGreater,
    OpGreaterEqual,
    OpAnd,
    OpOr,
    OpNot,
    OpAdd,
    OpSub,
    OpMul,
    OpDiv,
    OpMod,
    OpPow,
    OpShiftLeft,
    OpShiftRight,
    OpBitAnd,
    OpBitOr,
    OpBitXor,
    OpBitInvert,
    OpInput,
    Eof,
    Error,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokKind,
    value: Option<Variant>,
    text: String,
    index: usize,
}

#[derive(Clone, Debug)]
#[allow(clippy::enum_variant_names)]
enum Node {
    Constant(Variant),
    Input(usize),
    SelfNode,
    Operator {
        op: VariantOperator,
        a: Box<Node>,
        b: Option<Box<Node>>,
    },
    Call {
        base: Box<Node>,
        method: String,
        args: Vec<Node>,
    },
    NamedIndex {
        base: Box<Node>,
        name: String,
    },
    Index {
        base: Box<Node>,
        index: Box<Node>,
    },
    ArrayNode(Vec<Node>),
    DictionaryNode(Vec<Node>),
}

#[derive(Clone, Debug)]
enum Entry {
    Op(VariantOperator),
    Node(Node),
}

#[derive(Default)]
pub struct Expression {
    expression: Vec<char>,
    str_ofs: usize,
    error_set: bool,
    error_str: String,
    root: Option<Node>,
    input_names: Vec<String>,
    execute_failed: bool,
}

impl Expression {
    fn set_error(&mut self, message: &str) {
        if !self.error_set {
            self.error_set = true;
            self.error_str = message.to_string();
        }
    }

    fn char_at(&self, index: usize) -> char {
        self.expression.get(index).copied().unwrap_or('\0')
    }

    fn get_char(&mut self) -> char {
        let c = self.char_at(self.str_ofs);
        if c != '\0' {
            self.str_ofs += 1;
        }
        c
    }

    fn peek_char(&self) -> char {
        self.char_at(self.str_ofs)
    }

    /// `Expression::_get_token`, including the numeric state machine and the keyword
    /// table. `Err` means a parse error was recorded.
    fn next_token(&mut self) -> Result<Token, String> {
        loop {
            let c = self.get_char();
            let mut token = Token {
                kind: TokKind::Eof,
                value: None,
                text: String::new(),
                index: self.str_ofs.saturating_sub(1),
            };
            match c {
                '\0' => {
                    token.kind = TokKind::Eof;
                    return Ok(token);
                }
                '{' => token.kind = TokKind::CurlyOpen,
                '}' => token.kind = TokKind::CurlyClose,
                '[' => token.kind = TokKind::BracketOpen,
                ']' => token.kind = TokKind::BracketClose,
                '(' => token.kind = TokKind::ParenOpen,
                ')' => token.kind = TokKind::ParenClose,
                ',' => token.kind = TokKind::Comma,
                ':' => token.kind = TokKind::Colon,
                '$' => {
                    token.kind = TokKind::OpInput;
                    let mut index: i64 = 0;
                    let mut digits = 0;
                    loop {
                        let digit = self.peek_char();
                        if !digit.is_ascii_digit() {
                            if digits == 0 {
                                self.set_error("Expected number after '$'");
                                token.kind = TokKind::Error;
                                return Err(self.error_str.clone());
                            }
                            break;
                        }
                        self.str_ofs += 1;
                        digits += 1;
                        index = index * 10 + (digit as i64 - '0' as i64);
                    }
                    token.value = Some(Variant::Int(index));
                }
                '=' => {
                    if self.peek_char() == '=' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpEqual;
                    } else {
                        self.set_error("Expected '='");
                        token.kind = TokKind::Error;
                        return Err(self.error_str.clone());
                    }
                }
                '!' => {
                    if self.peek_char() == '=' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpNotEqual;
                    } else {
                        token.kind = TokKind::OpNot;
                    }
                }
                '>' => {
                    if self.peek_char() == '=' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpGreaterEqual;
                    } else if self.peek_char() == '>' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpShiftRight;
                    } else {
                        token.kind = TokKind::OpGreater;
                    }
                }
                '<' => {
                    if self.peek_char() == '=' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpLessEqual;
                    } else if self.peek_char() == '<' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpShiftLeft;
                    } else {
                        token.kind = TokKind::OpLess;
                    }
                }
                '+' => token.kind = TokKind::OpAdd,
                '-' => token.kind = TokKind::OpSub,
                '/' => token.kind = TokKind::OpDiv,
                '*' => {
                    if self.peek_char() == '*' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpPow;
                    } else {
                        token.kind = TokKind::OpMul;
                    }
                }
                '%' => token.kind = TokKind::OpMod,
                '&' => {
                    if self.peek_char() == '&' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpAnd;
                    } else {
                        token.kind = TokKind::OpBitAnd;
                    }
                }
                '|' => {
                    if self.peek_char() == '|' {
                        self.str_ofs += 1;
                        token.kind = TokKind::OpOr;
                    } else {
                        token.kind = TokKind::OpBitOr;
                    }
                }
                '^' => token.kind = TokKind::OpBitXor,
                '~' => token.kind = TokKind::OpBitInvert,
                '\'' | '"' => {
                    let quote = c;
                    let mut out = String::new();
                    loop {
                        let ch = self.get_char();
                        if ch == '\0' {
                            self.set_error("Unterminated String");
                            token.kind = TokKind::Error;
                            return Err(self.error_str.clone());
                        }
                        if ch == quote {
                            break;
                        }
                        if ch == '\\' {
                            let next = self.get_char();
                            if next == '\0' {
                                self.set_error("Unterminated String");
                                token.kind = TokKind::Error;
                                return Err(self.error_str.clone());
                            }
                            let decoded = match next {
                                'b' => '\u{8}',
                                't' => '\t',
                                'n' => '\n',
                                'f' => '\u{c}',
                                'r' => '\r',
                                'u' | 'U' => {
                                    let hex_len = if next == 'U' { 6 } else { 4 };
                                    let mut code: u32 = 0;
                                    for _ in 0..hex_len {
                                        let hex = self.get_char();
                                        let Some(digit) = hex.to_digit(16) else {
                                            self.set_error("Malformed hex constant in string");
                                            token.kind = TokKind::Error;
                                            return Err(self.error_str.clone());
                                        };
                                        code = (code << 4) | digit;
                                    }
                                    char::from_u32(code).unwrap_or('\u{fffd}')
                                }
                                other => other,
                            };
                            out.push(decoded);
                        } else {
                            out.push(ch);
                        }
                    }
                    token.kind = TokKind::Constant;
                    token.value = Some(Variant::String(GString::from(out.as_str())));
                }
                _ => {
                    if (c as u32) <= 32 {
                        continue;
                    }
                    let next = self.peek_char();
                    if c.is_ascii_digit() || (c == '.' && next.is_ascii_digit()) {
                        token = self.read_number(c)?;
                    } else if is_identifier_start(c) {
                        let mut id = String::new();
                        id.push(c);
                        loop {
                            let ch = self.peek_char();
                            if !is_identifier_continue(ch) {
                                break;
                            }
                            id.push(ch);
                            self.str_ofs += 1;
                        }
                        match id.as_str() {
                            "in" => token.kind = TokKind::OpIn,
                            "null" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Nil);
                            }
                            "true" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Bool(true));
                            }
                            "false" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Bool(false));
                            }
                            "PI" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Float(PI));
                            }
                            "TAU" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Float(TAU));
                            }
                            "INF" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Float(f64::INFINITY));
                            }
                            "NAN" => {
                                token.kind = TokKind::Constant;
                                token.value = Some(Variant::Float(f64::NAN));
                            }
                            "not" => token.kind = TokKind::OpNot,
                            "or" => token.kind = TokKind::OpOr,
                            "and" => token.kind = TokKind::OpAnd,
                            "self" => token.kind = TokKind::SelfTok,
                            _ => {
                                if is_utility_function(&id) {
                                    token.kind = TokKind::BuiltinFunc;
                                    token.value = Some(Variant::String(GString::from(id.as_str())));
                                } else {
                                    token.kind = TokKind::Identifier;
                                    token.value = Some(Variant::String(GString::from(id.as_str())));
                                }
                            }
                        }
                        token.text = id;
                    } else if c == '.' {
                        token.kind = TokKind::Period;
                    } else {
                        self.set_error("Unexpected character.");
                        token.kind = TokKind::Error;
                        return Err(self.error_str.clone());
                    }
                }
            }
            token.index = self.str_ofs.saturating_sub(1);
            return Ok(token);
        }
    }

    fn read_number(&mut self, first: char) -> Result<Token, String> {
        #[derive(PartialEq)]
        enum Reading {
            Int,
            Bin,
            Hex,
            Dec,
            Exp,
            Done,
        }
        let mut reading = Reading::Int;
        let mut c = first;
        let mut num = String::new();
        let mut exp_sign = false;
        let mut exp_beg = false;
        let mut bin_beg = false;
        let mut hex_beg = false;
        let mut is_float = false;
        let mut is_first_char = true;
        loop {
            match reading {
                Reading::Int => {
                    if c.is_ascii_digit() {
                        if is_first_char && c == '0' {
                            let next = self.peek_char();
                            if next == 'b' || next == 'B' {
                                reading = Reading::Bin;
                            } else if next == 'x' || next == 'X' {
                                reading = Reading::Hex;
                            }
                        }
                    } else if c == '.' {
                        reading = Reading::Dec;
                        is_float = true;
                    } else if c == 'e' || c == 'E' {
                        reading = Reading::Exp;
                        is_float = true;
                    } else {
                        reading = Reading::Done;
                    }
                }
                Reading::Bin => {
                    if bin_beg && !matches!(c, '0' | '1') {
                        reading = Reading::Done;
                    } else if c == 'b' || c == 'B' {
                        bin_beg = true;
                    }
                }
                Reading::Hex => {
                    if hex_beg && !c.is_ascii_hexdigit() {
                        reading = Reading::Done;
                    } else if c == 'x' || c == 'X' {
                        hex_beg = true;
                    }
                }
                Reading::Dec => {
                    if c.is_ascii_digit() {
                    } else if c == 'e' || c == 'E' {
                        reading = Reading::Exp;
                    } else {
                        reading = Reading::Done;
                    }
                }
                Reading::Exp => {
                    if c.is_ascii_digit() {
                        exp_beg = true;
                    } else if (c == '-' || c == '+') && !exp_sign && !exp_beg {
                        exp_sign = true;
                    } else {
                        reading = Reading::Done;
                    }
                }
                Reading::Done => break,
            }
            if reading == Reading::Done {
                break;
            }
            num.push(c);
            c = self.get_char();
            is_first_char = false;
        }
        if c != '\0' {
            self.str_ofs -= 1;
        }
        let value = if is_float {
            Variant::Float(num.parse::<f64>().unwrap_or(0.0))
        } else if bin_beg {
            Variant::Int(i64::from_str_radix(num.trim_start_matches(['0', 'b', 'B']), 2).unwrap_or(0))
        } else if hex_beg {
            Variant::Int(i64::from_str_radix(num.trim_start_matches(['0', 'x', 'X']), 16).unwrap_or(0))
        } else {
            Variant::Int(num.parse::<i64>().unwrap_or(0))
        };
        Ok(Token {
            kind: TokKind::Constant,
            value: Some(value),
            text: num,
            index: self.str_ofs,
        })
    }

    fn parse_expression(&mut self) -> Result<Node, String> {
        let mut nodes: Vec<Entry> = Vec::new();
        loop {
            let tk = self.next_token()?;
            let node = match tk.kind {
                TokKind::CurlyOpen => {
                    let mut pairs = Vec::new();
                    loop {
                        let saved = self.str_ofs;
                        let probe = self.next_token()?;
                        if probe.kind == TokKind::CurlyClose {
                            break;
                        }
                        self.str_ofs = saved;
                        pairs.push(self.parse_expression()?);
                        let colon = self.next_token()?;
                        if colon.kind != TokKind::Colon {
                            self.set_error("Expected ':'");
                            return Err(self.error_str.clone());
                        }
                        pairs.push(self.parse_expression()?);
                        let saved = self.str_ofs;
                        let sep = self.next_token()?;
                        if sep.kind == TokKind::Comma {
                            continue;
                        }
                        if sep.kind == TokKind::CurlyClose {
                            break;
                        }
                        self.str_ofs = saved;
                        self.set_error("Expected ',' or '}'");
                        return Err(self.error_str.clone());
                    }
                    Node::DictionaryNode(pairs)
                }
                TokKind::BracketOpen => {
                    let mut items = Vec::new();
                    loop {
                        let saved = self.str_ofs;
                        let probe = self.next_token()?;
                        if probe.kind == TokKind::BracketClose {
                            break;
                        }
                        self.str_ofs = saved;
                        items.push(self.parse_expression()?);
                        let saved = self.str_ofs;
                        let sep = self.next_token()?;
                        if sep.kind == TokKind::Comma {
                            continue;
                        }
                        if sep.kind == TokKind::BracketClose {
                            break;
                        }
                        self.str_ofs = saved;
                        self.set_error("Expected ',' or ']'");
                        return Err(self.error_str.clone());
                    }
                    Node::ArrayNode(items)
                }
                TokKind::ParenOpen => {
                    let inner = self.parse_expression()?;
                    let close = self.next_token()?;
                    if close.kind != TokKind::ParenClose {
                        self.set_error("Expected ')'");
                        return Err(self.error_str.clone());
                    }
                    inner
                }
                TokKind::Identifier | TokKind::BuiltinFunc => {
                    let name = token_text(&tk);
                    let saved = self.str_ofs;
                    let probe = self.next_token()?;
                    if probe.kind != TokKind::ParenOpen {
                        self.str_ofs = saved;
                        self.set_error("Expected '(' after identifier");
                        return Err(self.error_str.clone());
                    }
                    let args = self.parse_arguments()?;
                    Node::Call {
                        base: Box::new(Node::SelfNode),
                        method: name,
                        args,
                    }
                }
                TokKind::Constant => Node::Constant(tk.value.clone().unwrap_or(Variant::Nil)),
                TokKind::OpInput => Node::Input(
                    tk.value
                        .as_ref()
                        .map(|v| v.as_int() as usize)
                        .unwrap_or(0),
                ),
                TokKind::SelfTok => Node::SelfNode,
                TokKind::OpSub => {
                    nodes.push(Entry::Op(VariantOperator::Negate));
                    continue;
                }
                TokKind::OpNot => {
                    nodes.push(Entry::Op(VariantOperator::Not));
                    continue;
                }
                TokKind::OpBitInvert => {
                    nodes.push(Entry::Op(VariantOperator::BitNegate));
                    continue;
                }
                TokKind::OpAdd => {
                    nodes.push(Entry::Op(VariantOperator::Positive));
                    continue;
                }
                _ => {
                    self.set_error("Expected expression.");
                    return Err(self.error_str.clone());
                }
            };

            let mut node = node;
            loop {
                let saved = self.str_ofs;
                let tk = self.next_token()?;
                match tk.kind {
                    TokKind::BracketOpen => {
                        let index = self.parse_expression()?;
                        let close = self.next_token()?;
                        if close.kind != TokKind::BracketClose {
                            self.set_error("Expected ']' at end of index.");
                            return Err(self.error_str.clone());
                        }
                        node = Node::Index {
                            base: Box::new(node),
                            index: Box::new(index),
                        };
                    }
                    TokKind::Period => {
                        let name_tk = self.next_token()?;
                        if name_tk.kind != TokKind::Identifier && name_tk.kind != TokKind::BuiltinFunc
                        {
                            self.set_error("Expected identifier after '.'");
                            return Err(self.error_str.clone());
                        }
                        let name = token_text(&name_tk);
                        let saved = self.str_ofs;
                        let probe = self.next_token()?;
                        if probe.kind == TokKind::ParenOpen {
                            let args = self.parse_arguments()?;
                            node = Node::Call {
                                base: Box::new(node),
                                method: name,
                                args,
                            };
                        } else {
                            self.str_ofs = saved;
                            node = Node::NamedIndex {
                                base: Box::new(node),
                                name,
                            };
                        }
                    }
                    _ => {
                        self.str_ofs = saved;
                        break;
                    }
                }
            }
            nodes.push(Entry::Node(node));

            let saved = self.str_ofs;
            let tk = self.next_token()?;
            let op = match tk.kind {
                TokKind::OpIn => Some(VariantOperator::In),
                TokKind::OpEqual => Some(VariantOperator::Equal),
                TokKind::OpNotEqual => Some(VariantOperator::NotEqual),
                TokKind::OpLess => Some(VariantOperator::Less),
                TokKind::OpLessEqual => Some(VariantOperator::LessEqual),
                TokKind::OpGreater => Some(VariantOperator::Greater),
                TokKind::OpGreaterEqual => Some(VariantOperator::GreaterEqual),
                TokKind::OpAnd => Some(VariantOperator::And),
                TokKind::OpOr => Some(VariantOperator::Or),
                TokKind::OpNot => Some(VariantOperator::Not),
                TokKind::OpAdd => Some(VariantOperator::Add),
                TokKind::OpSub => Some(VariantOperator::Subtract),
                TokKind::OpMul => Some(VariantOperator::Multiply),
                TokKind::OpDiv => Some(VariantOperator::Divide),
                TokKind::OpMod => Some(VariantOperator::Module),
                TokKind::OpPow => Some(VariantOperator::Power),
                TokKind::OpShiftLeft => Some(VariantOperator::ShiftLeft),
                TokKind::OpShiftRight => Some(VariantOperator::ShiftRight),
                TokKind::OpBitAnd => Some(VariantOperator::BitAnd),
                TokKind::OpBitOr => Some(VariantOperator::BitOr),
                TokKind::OpBitXor => Some(VariantOperator::BitXor),
                TokKind::OpBitInvert => Some(VariantOperator::BitNegate),
                _ => None,
            };
            match op {
                Some(op) => nodes.push(Entry::Op(op)),
                None => {
                    self.str_ofs = saved;
                    break;
                }
            }
        }
        reduce(&mut nodes).ok_or_else(|| {
            self.error_str = "Parser bug.".to_string();
            self.error_set = true;
            self.error_str.clone()
        })
    }

    fn parse_arguments(&mut self) -> Result<Vec<Node>, String> {
        let mut args = Vec::new();
        loop {
            let saved = self.str_ofs;
            let tk = self.next_token()?;
            if tk.kind == TokKind::ParenClose {
                break;
            }
            self.str_ofs = saved;
            args.push(self.parse_expression()?);
            let saved = self.str_ofs;
            let sep = self.next_token()?;
            if sep.kind == TokKind::Comma {
                continue;
            }
            if sep.kind == TokKind::ParenClose {
                break;
            }
            self.str_ofs = saved;
            self.set_error("Expected ',' or ')'");
            return Err(self.error_str.clone());
        }
        Ok(args)
    }

    pub fn parse(&mut self, expression: &str, input_names: &[String]) -> Error {
        self.expression = expression.chars().collect();
        self.str_ofs = 0;
        self.error_set = false;
        self.error_str.clear();
        self.root = None;
        self.input_names = input_names.to_vec();
        if self.expression.is_empty() {
            self.set_error("Expression is empty.");
            return Error::ParseError;
        }
        match self.parse_expression() {
            Ok(node) => {
                self.root = Some(node);
                Error::Ok
            }
            Err(_) => Error::ParseError,
        }
    }

    pub fn execute(&mut self, inputs: &[Variant], base: &Variant) -> Result<Variant, String> {
        let Some(root) = self.root.clone() else {
            self.execute_failed = true;
            return Err("Expression was not parsed.".to_string());
        };
        match eval(&root, inputs, base) {
            Ok(value) => Ok(value),
            Err(err) => {
                self.execute_failed = true;
                self.set_error(&err);
                Err(err)
            }
        }
    }

    pub fn has_execute_failed(&self) -> bool {
        self.execute_failed
    }

    pub fn error_text(&self) -> &str {
        &self.error_str
    }

    pub fn input_count(&self) -> usize {
        self.input_names.len()
    }

    pub fn input_names(&self) -> &[String] {
        &self.input_names
    }
}

fn token_text(token: &Token) -> String {
    if !token.text.is_empty() {
        return token.text.clone();
    }
    match &token.value {
        Some(Variant::String(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn is_identifier_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_identifier_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn priority(op: VariantOperator) -> Option<(i32, bool)> {
    let value = match op {
        VariantOperator::Power => (0, false),
        VariantOperator::BitNegate => (1, true),
        VariantOperator::Negate | VariantOperator::Positive => (2, true),
        VariantOperator::Multiply | VariantOperator::Divide | VariantOperator::Module => (3, false),
        VariantOperator::Add | VariantOperator::Subtract => (4, false),
        VariantOperator::ShiftLeft | VariantOperator::ShiftRight => (5, false),
        VariantOperator::BitAnd => (6, false),
        VariantOperator::BitXor => (7, false),
        VariantOperator::BitOr => (8, false),
        VariantOperator::Less
        | VariantOperator::LessEqual
        | VariantOperator::Greater
        | VariantOperator::GreaterEqual
        | VariantOperator::Equal
        | VariantOperator::NotEqual => (9, false),
        VariantOperator::In => (11, false),
        VariantOperator::Not => (12, true),
        VariantOperator::And => (13, false),
        VariantOperator::Or => (14, false),
        _ => return None,
    };
    Some(value)
}

/// `Expression::_parse_expression`'s reduction loop: repeatedly collapse the lowest
/// priority operator, leftmost first (left associative), with unary chains collapsed
/// right to left.
fn reduce(nodes: &mut Vec<Entry>) -> Option<Node> {
    while nodes.len() > 1 {
        let mut next_op: Option<usize> = None;
        let mut min_priority = i32::MAX;
        let mut unary = false;
        for (i, entry) in nodes.iter().enumerate() {
            let Entry::Op(op) = entry else { continue };
            let (p, is_unary) = priority(*op)?;
            if p < min_priority {
                next_op = Some(i);
                min_priority = p;
                unary = is_unary;
            }
        }
        let next_op = next_op?;
        if unary {
            let mut expr_pos = next_op;
            while matches!(nodes.get(expr_pos), Some(Entry::Op(_))) {
                expr_pos += 1;
                if expr_pos == nodes.len() {
                    return None;
                }
            }
            for i in (next_op..expr_pos).rev() {
                let op = match &nodes[i] {
                    Entry::Op(op) => *op,
                    Entry::Node(_) => return None,
                };
                let Entry::Node(operand) = nodes[i + 1].clone() else {
                    return None;
                };
                nodes[i] = Entry::Node(Node::Operator {
                    op,
                    a: Box::new(operand),
                    b: None,
                });
                nodes.remove(i + 1);
            }
        } else {
            if next_op < 1 || next_op + 1 >= nodes.len() {
                return None;
            }
            let op = match &nodes[next_op] {
                Entry::Op(op) => *op,
                Entry::Node(_) => return None,
            };
            if matches!(nodes[next_op - 1], Entry::Op(_))
                || matches!(nodes[next_op + 1], Entry::Op(_))
            {
                return None;
            }
            let Entry::Node(left) = nodes[next_op - 1].clone() else {
                return None;
            };
            let Entry::Node(right) = nodes[next_op + 1].clone() else {
                return None;
            };
            nodes[next_op - 1] = Entry::Node(Node::Operator {
                op,
                a: Box::new(left),
                b: Some(Box::new(right)),
            });
            nodes.remove(next_op + 1);
            nodes.remove(next_op);
        }
    }
    match nodes.pop() {
        Some(Entry::Node(node)) => Some(node),
        _ => None,
    }
}

fn eval(node: &Node, inputs: &[Variant], base: &Variant) -> Result<Variant, String> {
    match node {
        Node::Constant(value) => Ok(value.clone()),
        Node::Input(index) => inputs
            .get(*index)
            .cloned()
            .ok_or_else(|| format!("Invalid input index {index}.")),
        Node::SelfNode => Ok(base.clone()),
        Node::Operator { op, a, b } => {
            let left = eval(a, inputs, base)?;
            match b {
                Some(b) => {
                    let right = eval(b, inputs, base)?;
                    evaluate(*op, &left, &right)
                }
                None => evaluate(*op, &left, &Variant::Nil),
            }
        }
        Node::ArrayNode(items) => {
            let array = Array::new();
            for item in items {
                array.push_back(eval(item, inputs, base)?);
            }
            Ok(Variant::Array(array))
        }
        Node::DictionaryNode(pairs) => {
            let dict = Dictionary::new();
            for pair in pairs.chunks(2) {
                if pair.len() != 2 {
                    return Err("Malformed dictionary literal.".to_string());
                }
                let key = eval(&pair[0], inputs, base)?;
                let value = eval(&pair[1], inputs, base)?;
                dict.insert(key, value);
            }
            Ok(Variant::Dictionary(dict))
        }
        Node::Index { base: target, index } => {
            let target = eval(target, inputs, base)?;
            let index = eval(index, inputs, base)?;
            index_variant(&target, &index)
        }
        Node::NamedIndex { base: target, name } => {
            let target = eval(target, inputs, base)?;
            match &target {
                Variant::Dictionary(dict) => dict
                    .get(&Variant::String(GString::from(name.as_str())))
                    .ok_or_else(|| format!("Invalid key '{name}'.")),
                Variant::Object(_) => Err(format!(
                    "Invalid get index '{name}' (object properties are not wired yet)."
                )),
                other => Err(format!("Cannot index {other:?} by name.")),
            }
        }
        Node::Call { base: target, method, args } => {
            let target = eval(target, inputs, base)?;
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(eval(arg, inputs, base)?);
            }
            if matches!(target, Variant::Nil) {
                call_utility(method, &values)
            } else {
                match &target {
                    Variant::Object(id) => {
                        let handle =
                            crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(*id))
                            .ok_or_else(|| "Invalid instance.".to_string())?;
                        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
                        object.call(method, &values)
                    }
                    other => call_builtin_method(other, method, &values),
                }
            }
        }
    }
}

fn index_variant(target: &Variant, index: &Variant) -> Result<Variant, String> {
    match target {
        Variant::Array(array) => {
            let i = index.as_int();
            if i < 0 || i as usize >= array.size() {
                return Err(format!("Array index {i} out of bounds."));
            }
            array
                .get(i as usize)
                .ok_or_else(|| format!("Array index {i} out of bounds."))
        }
        Variant::Dictionary(dict) => dict
            .get(index)
            .ok_or_else(|| "Invalid key.".to_string()),
        Variant::String(s) => {
            let chars: Vec<char> = s.to_string().chars().collect();
            let i = index.as_int();
            if i < 0 || i as usize >= chars.len() {
                return Err(format!("String index {i} out of bounds."));
            }
            Ok(Variant::String(GString::from(chars[i as usize].to_string().as_str())))
        }
        other => Err(format!("Cannot index {other:?}.")),
    }
}

/// Built-in method calls on values (`"abc".length()`, `vec.length()`).
fn call_builtin_method(target: &Variant, method: &str, _args: &[Variant]) -> Result<Variant, String> {
    match (target, method) {
        (Variant::String(s), "length") => Ok(Variant::Int(s.to_string().chars().count() as i64)),
        (Variant::String(s), "to_upper") => {
            Ok(Variant::String(GString::from(s.to_string().to_uppercase().as_str())))
        }
        (Variant::String(s), "to_lower") => {
            Ok(Variant::String(GString::from(s.to_string().to_lowercase().as_str())))
        }
        (Variant::Array(a), "size") => Ok(Variant::Int(a.size() as i64)),
        (Variant::Array(a), "is_empty") => Ok(Variant::Bool(a.size() == 0)),
        (Variant::Vector2(v), "length") => Ok(Variant::Float(v.length() as f64)),
        (Variant::Vector2(v), "normalized") => Ok(Variant::Vector2(v.normalized())),
        (Variant::Vector3(v), "length") => Ok(Variant::Float(v.length() as f64)),
        (Variant::Vector3(v), "normalized") => Ok(Variant::Vector3(v.normalized())),
        _ => Err(format!(
            "Invalid call. Nonexistent function '{method}' in base {target:?}."
        )),
    }
}

fn is_utility_function(name: &str) -> bool {
    UTILITY_FUNCTIONS.contains(&name)
}

const UTILITY_FUNCTIONS: &[&str] = &[
    "abs", "absf", "absi", "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "ceil",
    "ceilf", "ceili", "clamp", "clampf", "clampi", "cos", "cosh", "deg_to_rad", "exp", "floor",
    "floorf", "floori", "fmod", "fposmod", "inverse_lerp", "is_equal_approx", "is_inf", "is_nan",
    "is_zero_approx", "lerp", "lerpf", "lerp_angle", "log", "max", "maxf", "maxi", "min", "minf",
    "mini", "move_toward", "pow", "rad_to_deg", "remap", "round", "roundf", "roundi", "sign",
    "signf", "signi", "sin", "sinh", "smoothstep", "snapped", "snappedf", "sqrt", "tan", "tanh",
    "wrap", "wrapf", "int", "float", "bool", "str", "Vector2", "Vector3", "Color", "print",
    "push_error", "push_warning", "range",
];

fn f64_arg(args: &[Variant], index: usize) -> f64 {
    args.get(index).map(|v| v.as_float()).unwrap_or(0.0)
}

fn i64_arg(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|v| v.as_int()).unwrap_or(0)
}

/// The subset of `Variant::call_utility_function` that the expression evaluator needs
/// today; the full table lands with the utility-function registry.
fn call_utility(name: &str, args: &[Variant]) -> Result<Variant, String> {
    let f = |value: f64| Ok(Variant::Float(value));
    let i = |value: i64| Ok(Variant::Int(value));
    match name {
        "abs" | "absf" => f(f64_arg(args, 0).abs()),
        "absi" => i(i64_arg(args, 0).abs()),
        "acos" => f(f64_arg(args, 0).acos()),
        "acosh" => f(f64_arg(args, 0).acosh()),
        "asin" => f(f64_arg(args, 0).asin()),
        "asinh" => f(f64_arg(args, 0).asinh()),
        "atan" => f(f64_arg(args, 0).atan()),
        "atan2" => f(f64_arg(args, 0).atan2(f64_arg(args, 1))),
        "atanh" => f(f64_arg(args, 0).atanh()),
        "ceil" | "ceilf" => f(f64_arg(args, 0).ceil()),
        "ceili" => i(f64_arg(args, 0).ceil() as i64),
        "clamp" | "clampf" => {
            let value = f64_arg(args, 0);
            let min = f64_arg(args, 1);
            let max = f64_arg(args, 2);
            f(value.max(min).min(max))
        }
        "clampi" => {
            let value = i64_arg(args, 0);
            let min = i64_arg(args, 1);
            let max = i64_arg(args, 2);
            i(value.max(min).min(max))
        }
        "cos" => f(f64_arg(args, 0).cos()),
        "cosh" => f(f64_arg(args, 0).cosh()),
        "deg_to_rad" => f(f64_arg(args, 0).to_radians()),
        "rad_to_deg" => f(f64_arg(args, 0).to_degrees()),
        "exp" => f(f64_arg(args, 0).exp()),
        "floor" | "floorf" => f(f64_arg(args, 0).floor()),
        "floori" => i(f64_arg(args, 0).floor() as i64),
        "fmod" => f(f64_arg(args, 0) % f64_arg(args, 1)),
        "fposmod" => {
            let a = f64_arg(args, 0);
            let b = f64_arg(args, 1);
            f(((a % b) + b) % b)
        }
        "inverse_lerp" => {
            let from = f64_arg(args, 0);
            let to = f64_arg(args, 1);
            let value = f64_arg(args, 2);
            f((value - from) / (to - from))
        }
        "is_equal_approx" => Ok(Variant::Bool(
            (f64_arg(args, 0) - f64_arg(args, 1)).abs()
                <= f64::EPSILON * 4.0 * f64_arg(args, 0).abs().max(f64_arg(args, 1).abs()),
        )),
        "is_inf" => Ok(Variant::Bool(f64_arg(args, 0).is_infinite())),
        "is_nan" => Ok(Variant::Bool(f64_arg(args, 0).is_nan())),
        "is_zero_approx" => Ok(Variant::Bool(f64_arg(args, 0).abs() <= f64::EPSILON * 4.0)),
        "lerp" | "lerpf" => {
            let a = f64_arg(args, 0);
            let b = f64_arg(args, 1);
            f(a + (b - a) * f64_arg(args, 2))
        }
        "lerp_angle" => {
            let from = f64_arg(args, 0);
            let to = f64_arg(args, 1);
            let weight = f64_arg(args, 2);
            let difference = (to - from) % TAU;
            let distance = (2.0 * difference) % TAU - difference;
            f(from + distance * weight)
        }
        "log" => f(f64_arg(args, 0).ln()),
        "max" | "maxf" => f(f64_arg(args, 0).max(f64_arg(args, 1))),
        "maxi" => i(i64_arg(args, 0).max(i64_arg(args, 1))),
        "min" | "minf" => f(f64_arg(args, 0).min(f64_arg(args, 1))),
        "mini" => i(i64_arg(args, 0).min(i64_arg(args, 1))),
        "move_toward" => {
            let from = f64_arg(args, 0);
            let to = f64_arg(args, 1);
            let delta = f64_arg(args, 2).abs();
            let diff = to - from;
            if diff.abs() <= delta {
                f(to)
            } else {
                f(from + delta * diff.signum())
            }
        }
        "pow" => f(f64_arg(args, 0).powf(f64_arg(args, 1))),
        "remap" => {
            let value = f64_arg(args, 0);
            let in_low = f64_arg(args, 1);
            let in_high = f64_arg(args, 2);
            let out_low = f64_arg(args, 3);
            let out_high = f64_arg(args, 4);
            f(out_low + (value - in_low) * (out_high - out_low) / (in_high - in_low))
        }
        "round" | "roundf" => f(f64_arg(args, 0).round()),
        "roundi" => i(f64_arg(args, 0).round() as i64),
        "sign" | "signf" => f(f64_arg(args, 0).signum()),
        "signi" => i(i64_arg(args, 0).signum()),
        "sin" => f(f64_arg(args, 0).sin()),
        "sinh" => f(f64_arg(args, 0).sinh()),
        "smoothstep" => {
            let from = f64_arg(args, 0);
            let to = f64_arg(args, 1);
            let value = f64_arg(args, 2);
            let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
            f(t * t * (3.0 - 2.0 * t))
        }
        "snapped" | "snappedf" => {
            let step = f64_arg(args, 1);
            f((f64_arg(args, 0) / step).round() * step)
        }
        "sqrt" => f(f64_arg(args, 0).sqrt()),
        "tan" => f(f64_arg(args, 0).tan()),
        "tanh" => f(f64_arg(args, 0).tanh()),
        "wrap" | "wrapf" => {
            let value = f64_arg(args, 0);
            let min = f64_arg(args, 1);
            let max = f64_arg(args, 2);
            let range = max - min;
            f(min + (value - min).rem_euclid(range))
        }
        "int" => Ok(Variant::Int(args.first().map(|v| v.as_int()).unwrap_or(0))),
        "float" => Ok(Variant::Float(f64_arg(args, 0))),
        "bool" => Ok(Variant::Bool(args.first().map(|v| v.as_bool()).unwrap_or(false))),
        "str" => Ok(Variant::String(GString::from(
            args.first().map(|v| v.stringify(true)).unwrap_or_default().as_str(),
        ))),
        "Vector2" => Ok(Variant::Vector2(Vector2::new(
            f64_arg(args, 0) as f32,
            f64_arg(args, 1) as f32,
        ))),
        "Vector3" => Ok(Variant::Vector3(Vector3::new(
            f64_arg(args, 0) as f32,
            f64_arg(args, 1) as f32,
            f64_arg(args, 2) as f32,
        ))),
        "print" | "push_error" | "push_warning" => Ok(Variant::Nil),
        "range" => {
            let values = Array::new();
            let count = i64_arg(args, 0);
            for value in 0..count.max(0) {
                values.push_back(Variant::Int(value));
            }
            Ok(Variant::Array(values))
        }
        _ => Err(format!(
            "Invalid call. Nonexistent function '{name}' in base 'Nil'."
        )),
    }
}

pub fn init_expression_class() {
    crate::object::init_object_classes();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("Expression") {
            return;
        }
        let builder = ClassInfo::new("Expression", Some("RefCounted"))
            .constructor(|| Box::new(Expression::default()))
            .refcounted(true)
            .method(method_with_defaults(
                "parse",
                &[
                    ("expression", VariantType::String),
                    ("input_names", VariantType::PackedStringArray),
                ],
                &[Variant::PackedStringArray(PackedStringArray::new())],
                VariantType::Int,
                m_parse,
            ))
            .method(method_with_defaults(
                "execute",
                &[
                    ("inputs", VariantType::Array),
                    ("base_instance", VariantType::Nil),
                    ("show_error", VariantType::Bool),
                    ("const_calls_only", VariantType::Bool),
                ],
                &[
                    Variant::Array(Array::new()),
                    Variant::Nil,
                    Variant::Bool(true),
                    Variant::Bool(false),
                ],
                VariantType::Nil,
                m_execute,
            ))
            .method(method(
                "has_execute_failed",
                &[],
                VariantType::Bool,
                m_has_execute_failed,
            ))
            .method(method("get_error_text", &[], VariantType::String, m_error_text))
            .method(method("get_input_count", &[], VariantType::Int, m_input_count))
            .method(method(
                "get_input_names",
                &[],
                VariantType::PackedStringArray,
                m_input_names,
            ));
        register_class(builder).unwrap();
    });
}

fn expression(object: &mut Object) -> Result<&mut Expression, String> {
    object
        .state_mut::<Expression>()
        .ok_or_else(|| "Expression state missing".to_string())
}

fn m_parse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = match args.first() {
        Some(Variant::String(s)) => s.to_string(),
        _ => return Err("parse: expected an expression string".to_string()),
    };
    let names: Vec<String> = match args.get(1) {
        Some(Variant::PackedStringArray(names)) => {
            names.0.iter().map(|name| name.to_string()).collect()
        }
        _ => Vec::new(),
    };
    Ok(Variant::Int(expression(object)?.parse(&source, &names) as i32 as i64))
}

fn m_execute(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let inputs: Vec<Variant> = match args.first() {
        Some(Variant::Array(array)) => (0..array.size()).map(|i| array.get(i).unwrap()).collect(),
        _ => Vec::new(),
    };
    let base = args.get(1).cloned().unwrap_or(Variant::Nil);
    expression(object)?.execute(&inputs, &base)
}

fn m_has_execute_failed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(expression(object)?.has_execute_failed()))
}

fn m_error_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(GString::from(
        expression(object)?.error_text(),
    )))
}

fn m_input_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(expression(object)?.input_count() as i64))
}

fn m_input_names(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let names: Vec<GString> = expression(object)?
        .input_names()
        .iter()
        .map(|name| GString::from(name.as_str()))
        .collect();
    Ok(Variant::PackedStringArray(PackedStringArray(names)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval_str(source: &str) -> Variant {
        let mut expression = Expression::default();
        assert_eq!(expression.parse(source, &[]), Error::Ok, "parse {source}");
        match expression.execute(&[], &Variant::Nil) {
            Ok(value) => value,
            Err(err) => panic!("execute {source}: {err} ({})", expression.error_text()),
        }
    }

    fn as_f64(value: Variant) -> f64 {
        value.as_float()
    }

    #[test]
    fn operator_precedence_matches_upstream() {
        assert_eq!(as_f64(eval_str("2 + 3 * 4")), 14.0);
        assert_eq!(as_f64(eval_str("(2 + 3) * 4")), 20.0);
        // The reduction loop picks the leftmost lowest-priority operator, so power is
        // left associative in upstream too.
        assert_eq!(as_f64(eval_str("2 ** 3 ** 2")), 64.0);
        assert_eq!(as_f64(eval_str("-2 + 3")), 1.0);
        assert_eq!(as_f64(eval_str("2 * -3")), -6.0);
        assert_eq!(as_f64(eval_str("10 % 4")), 2.0);
        assert_eq!(as_f64(eval_str("1 + 2 << 1")), 6.0);
        assert_eq!(eval_str("1 + 2 == 3"), Variant::Bool(true));
        assert_eq!(eval_str("not true"), Variant::Bool(false));
        assert_eq!(eval_str("1 < 2 and 2 < 3"), Variant::Bool(true));
        assert_eq!(eval_str("3 in [1, 2, 3]"), Variant::Bool(true));
        assert_eq!(as_f64(eval_str("PI")), PI);
    }

    #[test]
    fn strings_arrays_dictionaries_and_methods() {
        assert_eq!(
            eval_str(r#""a" + "b""#).as_string().to_string(),
            "ab".to_string()
        );
        assert_eq!(as_f64(eval_str("[1, 2, 3][1]")), 2.0);
        assert_eq!(as_f64(eval_str("{'a': 5}['a']")), 5.0);
        assert_eq!(as_f64(eval_str("[1, 2].size()")), 2.0);
        assert_eq!(
            eval_str(r#""abc".length()"#).as_int(),
            3
        );
    }

    #[test]
    fn inputs_and_builtin_functions() {
        let mut expression = Expression::default();
        let names = vec!["a".to_string(), "b".to_string()];
        assert_eq!(expression.parse("$0 + $1 * 2", &names), Error::Ok);
        assert_eq!(expression.input_count(), 2);
        assert_eq!(expression.input_names()[0], "a");
        let value = expression
            .execute(&[Variant::Int(1), Variant::Int(2)], &Variant::Nil)
            .unwrap();
        assert_eq!(value.as_int(), 5);

        assert_eq!(as_f64(eval_str("clamp(5, 0, 3)")), 3.0);
        assert_eq!(as_f64(eval_str("pow(2, 10)")), 1024.0);
        assert_eq!(as_f64(eval_str("max(1, 2)")), 2.0);
        assert_eq!(as_f64(eval_str("sqrt(9)")), 3.0);
        assert_eq!(as_f64(eval_str("lerp(0, 10, 0.5)")), 5.0);
        assert_eq!(as_f64(eval_str("abs(-4)")), 4.0);
        let length = as_f64(eval_str("Vector2(3, 4).length()"));
        assert!((length - 5.0).abs() < 1e-5, "got {length}");
    }

    #[test]
    fn parse_and_execution_errors_are_reported() {
        let mut expression = Expression::default();
        assert_eq!(expression.parse("1 +", &[]), Error::ParseError);
        assert!(!expression.error_text().is_empty());

        let mut missing = Expression::default();
        assert_eq!(missing.parse("nope_fn(1)", &[]), Error::Ok);
        assert!(missing.execute(&[], &Variant::Nil).is_err());
        assert!(missing.has_execute_failed());
        assert!(missing.error_text().contains("nope_fn"));

        let mut empty = Expression::default();
        assert_eq!(empty.parse("", &[]), Error::ParseError);
    }
}
