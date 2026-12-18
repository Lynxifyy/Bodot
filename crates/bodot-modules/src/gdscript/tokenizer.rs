//! GDScript 2.0 tokenizer, ported from `modules/gdscript/gdscript_tokenizer.cpp`.
//!
//! The tokenizer works on `char32_t` in upstream; here the source is a
//! `Vec<char>` so every column/index is a Unicode code point, like Godot's
//! `String`. Indentation, line continuations, multiline (expression) mode and
//! the paren stack follow the upstream state machine token for token.

use bodot_core::node_path::NodePath;
use bodot_core::string::GString;
use bodot_core::string_name::StringName;
use bodot_core::variant::Variant;
use std::collections::VecDeque;

/// Token types, in the exact order of `GDScriptTokenizer::Token::Type`
/// (the order matters: the parser's rule table is indexed by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenType {
    Empty,
    // Basic
    Annotation,
    Identifier,
    Literal,
    // Comparison
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    EqualEqual,
    BangEqual,
    // Logical
    And,
    Or,
    Not,
    AmpersandAmpersand,
    PipePipe,
    Bang,
    // Bitwise
    Ampersand,
    Pipe,
    Tilde,
    Caret,
    LessLess,
    GreaterGreater,
    // Math
    Plus,
    Minus,
    Star,
    StarStar,
    Slash,
    Percent,
    // Assignment
    Equal,
    PlusEqual,
    MinusEqual,
    StarEqual,
    StarStarEqual,
    SlashEqual,
    PercentEqual,
    LessLessEqual,
    GreaterGreaterEqual,
    AmpersandEqual,
    PipeEqual,
    CaretEqual,
    // Control flow
    If,
    Elif,
    Else,
    For,
    While,
    Break,
    Continue,
    Pass,
    Return,
    Match,
    When,
    // Keywords
    As,
    Assert,
    Await,
    Breakpoint,
    Class,
    ClassName,
    TkConst,
    Enum,
    Extends,
    Func,
    TkIn,
    Is,
    Namespace,
    Preload,
    Self_,
    Signal,
    Static,
    Super,
    Trait,
    Var,
    TkVoid,
    Yield,
    // Punctuation
    BracketOpen,
    BracketClose,
    BraceOpen,
    BraceClose,
    ParenthesisOpen,
    ParenthesisClose,
    Comma,
    Semicolon,
    Period,
    PeriodPeriod,
    PeriodPeriodPeriod,
    Colon,
    Dollar,
    ForwardArrow,
    Underscore,
    // Whitespace
    Newline,
    Indent,
    Dedent,
    // Constants
    ConstPi,
    ConstTau,
    ConstInf,
    ConstNan,
    // Error message improvement
    VcsConflictMarker,
    Backtick,
    QuestionMark,
    // Special
    Error,
    TkEof,
}

pub const TK_MAX: usize = 100;

pub const TOKEN_NAMES: [&str; TK_MAX] = [
    "Empty",
    "Annotation",
    "Identifier",
    "Literal",
    "<",
    "<=",
    ">",
    ">=",
    "==",
    "!=",
    "and",
    "or",
    "not",
    "&&",
    "||",
    "!",
    "&",
    "|",
    "~",
    "^",
    "<<",
    ">>",
    "+",
    "-",
    "*",
    "**",
    "/",
    "%",
    "=",
    "+=",
    "-=",
    "*=",
    "**=",
    "/=",
    "%=",
    "<<=",
    ">>=",
    "&=",
    "|=",
    "^=",
    "if",
    "elif",
    "else",
    "for",
    "while",
    "break",
    "continue",
    "pass",
    "return",
    "match",
    "when",
    "as",
    "assert",
    "await",
    "breakpoint",
    "class",
    "class_name",
    "const",
    "enum",
    "extends",
    "func",
    "in",
    "is",
    "namespace",
    "preload",
    "self",
    "signal",
    "static",
    "super",
    "trait",
    "var",
    "void",
    "yield",
    "[",
    "]",
    "{",
    "}",
    "(",
    ")",
    ",",
    ";",
    ".",
    "..",
    "...",
    ":",
    "$",
    "->",
    "_",
    "Newline",
    "Indent",
    "Dedent",
    "PI",
    "TAU",
    "INF",
    "NaN",
    "VCS conflict marker",
    "`",
    "?",
    "Error",
    "End of file",
];

#[derive(Clone, Debug)]
pub struct Token {
    pub type_: TokenType,
    pub literal: Option<Variant>,
    pub start_line: i32,
    pub start_column: i32,
    pub end_line: i32,
    pub end_column: i32,
    pub source: String,
}

impl Token {
    pub fn new(type_: TokenType) -> Self {
        Self {
            type_,
            literal: None,
            start_line: 1,
            start_column: 1,
            end_line: 1,
            end_column: 1,
            source: String::new(),
        }
    }

    pub fn name(&self) -> &'static str {
        TOKEN_NAMES[self.type_ as usize]
    }

    pub fn debug_name(&self) -> String {
        match self.type_ {
            TokenType::Identifier => format!("identifier \"{}\"", self.source),
            _ => format!("\"{}\"", self.name()),
        }
    }

    pub fn can_precede_bin_op(&self) -> bool {
        matches!(
            self.type_,
            TokenType::Identifier
                | TokenType::Literal
                | TokenType::Self_
                | TokenType::BracketClose
                | TokenType::BraceClose
                | TokenType::ParenthesisClose
                | TokenType::ConstPi
                | TokenType::ConstTau
                | TokenType::ConstInf
                | TokenType::ConstNan
        )
    }

    /// Keywords that are allowed where an identifier is expected (engine API
    /// names like `String.match`), plus the built-in constants.
    pub fn is_identifier(&self) -> bool {
        matches!(
            self.type_,
            TokenType::Identifier
                | TokenType::Match
                | TokenType::When
                | TokenType::ConstPi
                | TokenType::ConstInf
                | TokenType::ConstNan
                | TokenType::ConstTau
        )
    }

    /// Keywords allowed after `$` in a node path.
    pub fn is_node_name(&self) -> bool {
        matches!(
            self.type_,
            TokenType::Identifier
                | TokenType::And
                | TokenType::As
                | TokenType::Assert
                | TokenType::Await
                | TokenType::Break
                | TokenType::Breakpoint
                | TokenType::ClassName
                | TokenType::Class
                | TokenType::TkConst
                | TokenType::ConstPi
                | TokenType::ConstInf
                | TokenType::ConstNan
                | TokenType::ConstTau
                | TokenType::Continue
                | TokenType::Elif
                | TokenType::Else
                | TokenType::Enum
                | TokenType::Extends
                | TokenType::For
                | TokenType::Func
                | TokenType::If
                | TokenType::TkIn
                | TokenType::Is
                | TokenType::Match
                | TokenType::Namespace
                | TokenType::Not
                | TokenType::Or
                | TokenType::Pass
                | TokenType::Preload
                | TokenType::Return
                | TokenType::Self_
                | TokenType::Signal
                | TokenType::Static
                | TokenType::Super
                | TokenType::Trait
                | TokenType::Underscore
                | TokenType::Var
                | TokenType::TkVoid
                | TokenType::While
                | TokenType::When
                | TokenType::Yield
        )
    }

    pub fn identifier(&self) -> &str {
        match &self.literal {
            Some(Variant::StringName(n)) => n.as_str(),
            Some(Variant::String(s)) => s.as_str(),
            _ => "",
        }
    }

    pub fn literal_string(&self) -> Option<&str> {
        match &self.literal {
            Some(Variant::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_hex_digit(c: char) -> bool {
    c.is_ascii_hexdigit()
}

fn is_binary_digit(c: char) -> bool {
    c == '0' || c == '1'
}

fn is_underscore(c: char) -> bool {
    c == '_'
}

/// Converts a digit string to `i64`, saturating at the type bounds like
/// `String::to_int` / `hex_to_int` / `bin_to_int` do upstream.
fn parse_int_saturating(digits: &str, base: u32, negative: bool) -> i64 {
    let limit: i128 = if negative {
        i64::MAX as i128 + 1
    } else {
        i64::MAX as i128
    };
    let mut value: i128 = 0;
    for ch in digits.chars() {
        let digit = ch.to_digit(base).unwrap_or(0) as i128;
        value = value * base as i128 + digit;
        if value > limit {
            return if negative { i64::MIN } else { i64::MAX };
        }
    }
    if negative {
        if value == i64::MAX as i128 + 1 {
            i64::MIN
        } else {
            -(value as i64)
        }
    } else {
        value as i64
    }
}

fn is_unicode_identifier_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_unicode_identifier_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn is_whitespace(c: char) -> bool {
    c.is_whitespace() && c != '\n' && c != '\r'
}

const KEYWORDS: &[(&str, TokenType)] = &[
    ("as", TokenType::As),
    ("and", TokenType::And),
    ("assert", TokenType::Assert),
    ("await", TokenType::Await),
    ("break", TokenType::Break),
    ("breakpoint", TokenType::Breakpoint),
    ("class", TokenType::Class),
    ("class_name", TokenType::ClassName),
    ("const", TokenType::TkConst),
    ("continue", TokenType::Continue),
    ("elif", TokenType::Elif),
    ("else", TokenType::Else),
    ("enum", TokenType::Enum),
    ("extends", TokenType::Extends),
    ("for", TokenType::For),
    ("func", TokenType::Func),
    ("if", TokenType::If),
    ("in", TokenType::TkIn),
    ("is", TokenType::Is),
    ("match", TokenType::Match),
    ("namespace", TokenType::Namespace),
    ("not", TokenType::Not),
    ("or", TokenType::Or),
    ("pass", TokenType::Pass),
    ("preload", TokenType::Preload),
    ("return", TokenType::Return),
    ("self", TokenType::Self_),
    ("signal", TokenType::Signal),
    ("static", TokenType::Static),
    ("super", TokenType::Super),
    ("trait", TokenType::Trait),
    ("var", TokenType::Var),
    ("void", TokenType::TkVoid),
    ("while", TokenType::While),
    ("when", TokenType::When),
    ("yield", TokenType::Yield),
    ("INF", TokenType::ConstInf),
    ("NAN", TokenType::ConstNan),
    ("PI", TokenType::ConstPi),
    ("TAU", TokenType::ConstTau),
];

const MIN_KEYWORD_LENGTH: usize = 2;
const MAX_KEYWORD_LENGTH: usize = 10;

pub struct Tokenizer {
    source: Vec<char>,
    pos: usize,
    line: i32,
    column: i32,

    start: usize,
    start_line: i32,
    start_column: i32,

    line_continuation: bool,
    multiline_mode: bool,
    error_stack: VecDeque<Token>,
    pending_newline: bool,
    last_token: Token,
    last_newline: Token,
    pending_indents: i32,
    indent_stack: Vec<i32>,
    indent_stack_stack: Vec<Vec<i32>>,
    paren_stack: Vec<char>,
    indent_char: char,
    tab_size: i32,

    pub continuation_lines: Vec<i32>,
}

impl Tokenizer {
    pub fn new() -> Self {
        Self {
            source: Vec::new(),
            pos: 0,
            line: 1,
            column: 1,
            start: 0,
            start_line: 1,
            start_column: 1,
            line_continuation: false,
            multiline_mode: false,
            error_stack: VecDeque::new(),
            pending_newline: false,
            last_token: Token::new(TokenType::Empty),
            last_newline: Token::new(TokenType::Empty),
            pending_indents: 0,
            indent_stack: Vec::new(),
            indent_stack_stack: Vec::new(),
            paren_stack: Vec::new(),
            indent_char: '\0',
            tab_size: 4,
            continuation_lines: Vec::new(),
        }
    }

    pub fn set_source_code(&mut self, source: &str) {
        self.source = source.chars().collect();
        self.pos = 0;
        self.line = 1;
        self.column = 1;
        self.start = 0;
    }

    pub fn set_multiline_mode(&mut self, state: bool) {
        self.multiline_mode = state;
    }

    pub fn push_expression_indented_block(&mut self) {
        self.indent_stack_stack.push(self.indent_stack.clone());
    }

    pub fn pop_expression_indented_block(&mut self) {
        if let Some(stack) = self.indent_stack_stack.pop() {
            self.indent_stack = stack;
        }
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.source.len()
    }

    fn peek(&self, offset: isize) -> char {
        let idx = self.pos as isize + offset;
        if idx >= 0 && (idx as usize) < self.source.len() {
            self.source[idx as usize]
        } else {
            '\0'
        }
    }

    fn indent_level(&self) -> i32 {
        self.indent_stack.len() as i32
    }

    fn has_error(&self) -> bool {
        !self.error_stack.is_empty()
    }

    fn pop_error(&mut self) -> Token {
        self.error_stack
            .pop_back()
            .unwrap_or_else(|| Token::new(TokenType::Error))
    }

    fn advance_char(&mut self) -> char {
        if self.is_at_end() {
            return '\0';
        }
        let c = self.source[self.pos];
        self.pos += 1;
        self.column += 1;
        if self.is_at_end() {
            // Add an extra newline even if it's not there, so the parser sees a
            // statement end, and emit the pending dedents.
            self.newline(true);
            self.check_indent();
        }
        c
    }

    fn push_paren(&mut self, c: char) {
        self.paren_stack.push(c);
    }

    fn pop_paren(&mut self, expected: char) -> bool {
        match self.paren_stack.pop() {
            Some(actual) => actual == expected,
            None => false,
        }
    }

    fn make_token(&mut self, type_: TokenType) -> Token {
        let mut token = Token::new(type_);
        token.start_line = self.start_line;
        token.end_line = self.line;
        token.start_column = self.start_column;
        token.end_column = self.column;
        token.source = self.source[self.start.min(self.pos)..self.pos]
            .iter()
            .collect();
        self.last_token = token.clone();
        token
    }

    fn make_literal(&mut self, literal: Variant) -> Token {
        let mut token = self.make_token(TokenType::Literal);
        token.literal = Some(literal);
        token
    }

    fn make_identifier(&mut self, identifier: String) -> Token {
        let mut token = self.make_token(TokenType::Identifier);
        token.literal = Some(Variant::StringName(StringName::new(&identifier)));
        token
    }

    fn make_error(&mut self, message: &str) -> Token {
        let mut error = self.make_token(TokenType::Error);
        error.literal = Some(Variant::String(GString::from_utf8(message)));
        error
    }

    fn push_error(&mut self, message: &str) {
        let error = self.make_error(message);
        self.error_stack.push_back(error);
    }

    fn push_error_token(&mut self, error: Token) {
        self.error_stack.push_back(error);
    }

    fn make_paren_error(&mut self, paren: char) -> Token {
        if self.paren_stack.is_empty() {
            return self.make_error(&format!(
                "Closing \"{}\" doesn't have an opening counterpart.",
                paren
            ));
        }
        let opening = *self.paren_stack.last().unwrap();
        let error = self.make_error(&format!(
            "Closing \"{}\" doesn't match the opening \"{}\".",
            paren, opening
        ));
        self.paren_stack.pop();
        error
    }

    fn check_vcs_marker(&mut self, test: char, double_type: TokenType) -> Token {
        let mut next = self.pos + 1;
        let mut chars = 2;
        while next < self.source.len() && self.source[next] == test {
            chars += 1;
            next += 1;
        }
        if chars >= 7 {
            while chars > 1 {
                self.advance_char();
                chars -= 1;
            }
            self.make_token(TokenType::VcsConflictMarker)
        } else {
            self.advance_char();
            self.make_token(double_type)
        }
    }

    fn annotation(&mut self) -> Token {
        if is_unicode_identifier_start(self.peek(0)) {
            self.advance_char();
        } else {
            self.push_error("Expected annotation identifier after \"@\".");
        }
        while is_unicode_identifier_continue(self.peek(0)) {
            self.advance_char();
        }
        let mut annotation = self.make_token(TokenType::Annotation);
        annotation.literal = Some(Variant::StringName(StringName::new(&annotation.source)));
        annotation
    }

    fn potential_identifier(&mut self) -> Token {
        let mut only_ascii = self.peek(-1) < '\u{80}';

        while is_unicode_identifier_continue(self.peek(0)) {
            let c = self.advance_char();
            only_ascii = only_ascii && c < '\u{80}';
        }

        let len = self.pos - self.start;

        if len == 1 && self.peek(-1) == '_' {
            let mut token = self.make_token(TokenType::Underscore);
            token.literal = Some(Variant::String(GString::from_utf8("_")));
            return token;
        }

        let name: String = self.source[self.start..self.pos].iter().collect();
        if !(MIN_KEYWORD_LENGTH..=MAX_KEYWORD_LENGTH).contains(&len) || !only_ascii {
            return self.make_identifier(name);
        }

        for (keyword, token_type) in KEYWORDS {
            if *keyword == name {
                let mut kw = self.make_token(*token_type);
                kw.literal = Some(Variant::StringName(StringName::new(&name)));
                return kw;
            }
        }

        match name.as_str() {
            "true" => return self.make_literal(Variant::Bool(true)),
            "false" => return self.make_literal(Variant::Bool(false)),
            "null" => return self.make_literal(Variant::Nil),
            _ => {}
        }

        self.make_identifier(name)
    }

    fn newline(&mut self, make_token: bool) {
        if make_token && !self.pending_newline && !self.line_continuation {
            let mut newline = Token::new(TokenType::Newline);
            newline.start_line = self.line;
            newline.end_line = self.line;
            newline.start_column = self.column - 1;
            newline.end_column = self.column;
            self.pending_newline = true;
            self.last_token = newline.clone();
            self.last_newline = newline;
        }

        self.line += 1;
        self.column = 1;
    }

    fn number(&mut self) -> Token {
        let mut base = 10;
        let mut has_decimal = false;
        let mut has_exponent = false;
        let mut has_error = false;
        let mut need_digits = false;
        let mut digit_check: fn(char) -> bool = is_digit;

        // Sign before a hexadecimal or binary literal.
        if (self.peek(-1) == '+' || self.peek(-1) == '-') && self.peek(0) == '0' {
            self.advance_char();
        }

        if self.peek(-1) == '.' {
            has_decimal = true;
        } else if self.peek(-1) == '0' {
            if self.peek(0) == 'x' || self.peek(0) == 'X' {
                base = 16;
                digit_check = is_hex_digit;
                need_digits = true;
                self.advance_char();
            } else if self.peek(0) == 'b' || self.peek(0) == 'B' {
                base = 2;
                digit_check = is_binary_digit;
                need_digits = true;
                self.advance_char();
            }
        }

        if base != 10 && is_underscore(self.peek(0)) {
            let mut error = self.make_error(&format!(
                "Unexpected underscore after \"0{}\".",
                self.peek(-1)
            ));
            error.start_column = self.column;
            error.end_column = self.column + 1;
            self.push_error_token(error);
            has_error = true;
        }
        let mut previous_was_underscore = false;
        while digit_check(self.peek(0)) || is_underscore(self.peek(0)) {
            if is_underscore(self.peek(0)) {
                if previous_was_underscore {
                    let mut error = self.make_error(
                        "Multiple underscores cannot be adjacent in a numeric literal.",
                    );
                    error.start_column = self.column;
                    error.end_column = self.column + 1;
                    self.push_error_token(error);
                }
                previous_was_underscore = true;
            } else {
                need_digits = false;
                previous_was_underscore = false;
            }
            self.advance_char();
        }

        // A `..` is a range operator, not a decimal point.
        if self.peek(0) == '.' && self.peek(1) != '.' {
            if base == 10 && !has_decimal {
                has_decimal = true;
            } else if base == 10 {
                let mut error = self.make_error("Cannot use a decimal point twice in a number.");
                error.start_column = self.column;
                error.end_column = self.column + 1;
                self.push_error_token(error);
                has_error = true;
            } else if base == 16 {
                let mut error =
                    self.make_error("Cannot use a decimal point in a hexadecimal number.");
                error.start_column = self.column;
                error.end_column = self.column + 1;
                self.push_error_token(error);
                has_error = true;
            } else {
                let mut error = self.make_error("Cannot use a decimal point in a binary number.");
                error.start_column = self.column;
                error.end_column = self.column + 1;
                self.push_error_token(error);
                has_error = true;
            }
            if !has_error {
                self.advance_char();

                if is_underscore(self.peek(0)) {
                    let mut error = self.make_error("Unexpected underscore after decimal point.");
                    error.start_column = self.column;
                    error.end_column = self.column + 1;
                    self.push_error_token(error);
                    has_error = true;
                }
                previous_was_underscore = false;
                while is_digit(self.peek(0)) || is_underscore(self.peek(0)) {
                    if is_underscore(self.peek(0)) {
                        if previous_was_underscore {
                            let mut error = self.make_error(
                                "Multiple underscores cannot be adjacent in a numeric literal.",
                            );
                            error.start_column = self.column;
                            error.end_column = self.column + 1;
                            self.push_error_token(error);
                        }
                        previous_was_underscore = true;
                    } else {
                        previous_was_underscore = false;
                    }
                    self.advance_char();
                }
            }
        }
        if base == 10 && (self.peek(0) == 'e' || self.peek(0) == 'E') {
            has_exponent = true;
            self.advance_char();
            if self.peek(0) == '+' || self.peek(0) == '-' {
                self.advance_char();
            }
            if !is_digit(self.peek(0)) {
                let mut error = self.make_error("Expected exponent value after \"e\".");
                error.start_column = self.column;
                error.end_column = self.column + 1;
                self.push_error_token(error);
            }
            previous_was_underscore = false;
            while is_digit(self.peek(0)) || is_underscore(self.peek(0)) {
                if is_underscore(self.peek(0)) {
                    if previous_was_underscore {
                        let mut error = self.make_error(
                            "Multiple underscores cannot be adjacent in a numeric literal.",
                        );
                        error.start_column = self.column;
                        error.end_column = self.column + 1;
                        self.push_error_token(error);
                    }
                    previous_was_underscore = true;
                } else {
                    previous_was_underscore = false;
                }
                self.advance_char();
            }
        }

        if need_digits {
            let mut error = self.make_error(&format!(
                "Expected {} digit after \"0{}\".",
                if base == 16 { "hexadecimal" } else { "binary" },
                if base == 16 { 'x' } else { 'b' }
            ));
            error.start_column = self.column;
            error.end_column = self.column + 1;
            return error;
        }

        if !has_error && has_decimal && self.peek(0) == '.' && self.peek(1) != '.' {
            let mut error = self.make_error("Cannot use a decimal point twice in a number.");
            error.start_column = self.column;
            error.end_column = self.column + 1;
            self.push_error_token(error);
        } else if is_unicode_identifier_start(self.peek(0))
            || is_unicode_identifier_continue(self.peek(0))
        {
            self.push_error("Invalid numeric notation.");
        }

        let number: String = self.source[self.start..self.pos]
            .iter()
            .filter(|c| **c != '_')
            .collect();

        if base == 16 {
            let negative = number.starts_with('-');
            let digits = number
                .trim_start_matches(['+', '-'])
                .trim_start_matches(['0', 'x', 'X']);
            let value = parse_int_saturating(digits, 16, negative);
            self.make_literal(Variant::Int(value))
        } else if base == 2 {
            let negative = number.starts_with('-');
            let digits = number
                .trim_start_matches(['+', '-'])
                .trim_start_matches(['0', 'b', 'B']);
            let value = parse_int_saturating(digits, 2, negative);
            self.make_literal(Variant::Int(value))
        } else if has_decimal || has_exponent {
            self.make_literal(Variant::Float(number.parse::<f64>().unwrap_or(0.0)))
        } else {
            // A leading sign is folded into the token when the number follows an
            // operator, so it must reach the parser intact.
            let negative = number.starts_with('-');
            let digits = number.trim_start_matches(['+', '-']);
            self.make_literal(Variant::Int(parse_int_saturating(digits, 10, negative)))
        }
    }

    fn string(&mut self) -> Token {
        #[derive(PartialEq)]
        enum StringKind {
            Regular,
            Name,
            NodePath,
        }

        let mut is_raw = false;
        let mut is_multiline = false;
        let mut kind = StringKind::Regular;

        match self.peek(-1) {
            'r' => {
                is_raw = true;
                self.advance_char();
            }
            '&' => {
                kind = StringKind::Name;
                self.advance_char();
            }
            '^' => {
                kind = StringKind::NodePath;
                self.advance_char();
            }
            _ => {}
        }

        let quote_char = self.peek(-1);

        if self.peek(0) == quote_char && self.peek(1) == quote_char {
            is_multiline = true;
            self.advance_char();
            self.advance_char();
        }

        let mut result = String::new();
        let mut prev: u32 = 0;
        let mut prev_pos = 0;
        let mut prev_line = 0;

        loop {
            if self.is_at_end() {
                return self.make_error("Unterminated string.");
            }

            let ch = self.peek(0);

            if ch == '\u{200e}'
                || ch == '\u{200f}'
                || ('\u{202a}'..='\u{202e}').contains(&ch)
                || ('\u{2066}'..='\u{2069}').contains(&ch)
            {
                let mut error = if is_raw {
                    self.make_error("Invisible text direction control character present in the string, use regular string literal instead of r-string.")
                } else {
                    self.make_error(&format!(
                        "Invisible text direction control character present in the string, escape it (\"\\u{:x}\") to avoid confusion.",
                        ch as u32
                    ))
                };
                error.start_line = self.line;
                error.start_column = self.column;
                error.end_column = self.column + 1;
                self.push_error_token(error);
            }

            if ch == '\\' {
                self.advance_char();
                if self.is_at_end() {
                    return self.make_error("Unterminated string.");
                }

                if is_raw {
                    if self.peek(0) == quote_char {
                        self.advance_char();
                        if self.is_at_end() {
                            return self.make_error("Unterminated string.");
                        }
                        result.push('\\');
                        result.push(quote_char);
                    } else if self.peek(0) == '\\' {
                        self.advance_char();
                        if self.is_at_end() {
                            return self.make_error("Unterminated string.");
                        }
                        result.push('\\');
                        result.push('\\');
                    } else {
                        result.push('\\');
                    }
                } else {
                    let code = self.peek(0);
                    self.advance_char();
                    if self.is_at_end() {
                        return self.make_error("Unterminated string.");
                    }

                    let mut escaped: u32 = 0;
                    let mut valid_escape = true;

                    match code {
                        'a' => escaped = 0x07,
                        'b' => escaped = 0x08,
                        'f' => escaped = 0x0c,
                        'n' => escaped = b'\n' as u32,
                        'r' => escaped = b'\r' as u32,
                        't' => escaped = b'\t' as u32,
                        'v' => escaped = 0x0b,
                        '\'' => escaped = '\'' as u32,
                        '"' => escaped = '"' as u32,
                        '\\' => escaped = '\\' as u32,
                        'U' | 'u' => {
                            let hex_len = if code == 'U' { 6 } else { 4 };
                            for _ in 0..hex_len {
                                if self.is_at_end() {
                                    return self.make_error("Unterminated string.");
                                }
                                let digit = self.peek(0);
                                let value = if is_digit(digit) {
                                    digit as u32 - '0' as u32
                                } else if ('a'..='f').contains(&digit) {
                                    digit as u32 - 'a' as u32 + 10
                                } else if ('A'..='F').contains(&digit) {
                                    digit as u32 - 'A' as u32 + 10
                                } else {
                                    let mut error = self.make_error(
                                        "Invalid hexadecimal digit in unicode escape sequence.",
                                    );
                                    error.start_line = self.line;
                                    error.start_column = self.column;
                                    error.end_column = self.column + 1;
                                    self.push_error_token(error);
                                    valid_escape = false;
                                    break;
                                };
                                escaped <<= 4;
                                escaped |= value;
                                self.advance_char();
                            }
                        }
                        '\r' => {
                            if self.peek(0) != '\n' {
                                result.push(ch);
                                self.advance_char();
                            } else {
                                self.advance_char();
                                self.newline(false);
                                valid_escape = false;
                            }
                        }
                        '\n' => {
                            self.advance_char();
                            self.newline(false);
                            valid_escape = false;
                        }
                        _ => {
                            let mut error = self.make_error("Invalid escape in string.");
                            error.start_line = self.line;
                            error.start_column = self.column - 2;
                            self.push_error_token(error);
                            valid_escape = false;
                        }
                    }

                    if valid_escape {
                        // Combine UTF-16 surrogate pairs.
                        if (escaped & 0xfffffc00) == 0xd800 {
                            if prev == 0 {
                                prev = escaped;
                                prev_pos = self.column - 2;
                                prev_line = self.line;
                                continue;
                            } else {
                                let mut error = self.make_error(
                                    "Invalid UTF-16 sequence in string, unpaired lead surrogate.",
                                );
                                error.start_line = self.line;
                                error.start_column = self.column - 2;
                                self.push_error_token(error);
                                valid_escape = false;
                                prev = 0;
                            }
                        } else if (escaped & 0xfffffc00) == 0xdc00 {
                            if prev == 0 {
                                let mut error = self.make_error(
                                    "Invalid UTF-16 sequence in string, unpaired trail surrogate.",
                                );
                                error.start_line = self.line;
                                error.start_column = self.column - 2;
                                self.push_error_token(error);
                                valid_escape = false;
                            } else {
                                escaped =
                                    (prev << 10) + escaped - ((0xd800 << 10) + 0xdc00 - 0x10000);
                                prev = 0;
                            }
                        }
                        if prev != 0 {
                            let mut error = self.make_error(
                                "Invalid UTF-16 sequence in string, unpaired lead surrogate.",
                            );
                            error.start_line = prev_line;
                            error.start_column = prev_pos;
                            error.end_line = prev_line;
                            error.end_column = prev_pos + 2;
                            self.push_error_token(error);
                            prev = 0;
                        }
                    }

                    if valid_escape {
                        if let Some(c) = char::from_u32(escaped) {
                            result.push(c);
                        }
                    }
                }
            } else if ch == quote_char {
                if prev != 0 {
                    let mut error = self
                        .make_error("Invalid UTF-16 sequence in string, unpaired lead surrogate");
                    error.start_line = prev_line;
                    error.start_column = prev_pos;
                    error.end_line = prev_line;
                    error.end_column = prev_pos + 2;
                    self.push_error_token(error);
                    prev = 0;
                }
                self.advance_char();
                if is_multiline {
                    if self.peek(0) == quote_char && self.peek(1) == quote_char {
                        self.advance_char();
                        self.advance_char();
                        break;
                    } else {
                        result.push(quote_char);
                    }
                } else {
                    break;
                }
            } else {
                if prev != 0 {
                    let mut error = self
                        .make_error("Invalid UTF-16 sequence in string, unpaired lead surrogate");
                    error.start_line = prev_line;
                    error.start_column = prev_pos;
                    error.end_line = prev_line;
                    error.end_column = prev_pos + 2;
                    self.push_error_token(error);
                    prev = 0;
                }
                result.push(ch);
                self.advance_char();
                if ch == '\n' {
                    self.newline(false);
                }
            }
        }

        if prev != 0 {
            let mut error =
                self.make_error("Invalid UTF-16 sequence in string, unpaired lead surrogate");
            error.start_line = prev_line;
            error.start_column = prev_pos;
            error.end_line = prev_line;
            error.end_column = prev_pos + 2;
            self.push_error_token(error);
        }

        match kind {
            StringKind::Name => self.make_literal(Variant::StringName(StringName::new(&result))),
            StringKind::NodePath => self.make_literal(Variant::NodePath(NodePath::new(&result))),
            StringKind::Regular => self.make_literal(Variant::String(GString::from_utf8(&result))),
        }
    }

    fn check_indent(&mut self) {
        if self.column != 1 {
            return;
        }

        if self.is_at_end() {
            self.pending_indents -= self.indent_level();
            self.indent_stack.clear();
            return;
        }

        loop {
            let current_indent_char = self.peek(0);
            let mut indent_count = 0;

            if current_indent_char != ' '
                && current_indent_char != '\t'
                && current_indent_char != '\r'
                && current_indent_char != '\n'
                && current_indent_char != '#'
            {
                if self.line_continuation || self.multiline_mode {
                    return;
                }
                self.pending_indents -= self.indent_level();
                self.indent_stack.clear();
                return;
            }

            if self.peek(0) == '\r' {
                self.advance_char();
                if self.peek(0) != '\n' {
                    self.push_error("Stray carriage return character in source code.");
                }
            }
            if self.peek(0) == '\n' {
                self.advance_char();
                self.newline(false);
                continue;
            }

            let mut mixed = false;
            while !self.is_at_end() {
                let space = self.peek(0);
                if space == '\t' {
                    indent_count += self.tab_size;
                } else if space == ' ' {
                    indent_count += 1;
                } else {
                    break;
                }
                mixed = mixed || space != current_indent_char;
                self.advance_char();
            }

            if self.is_at_end() {
                self.pending_indents -= self.indent_level();
                self.indent_stack.clear();
                return;
            }

            if self.peek(0) == '\r' {
                self.advance_char();
                if self.peek(0) != '\n' {
                    self.push_error("Stray carriage return character in source code.");
                }
            }
            if self.peek(0) == '\n' {
                self.advance_char();
                self.newline(false);
                continue;
            }
            if self.peek(0) == '#' {
                while self.peek(0) != '\n' && !self.is_at_end() {
                    self.advance_char();
                }
                if self.is_at_end() {
                    self.pending_indents -= self.indent_level();
                    self.indent_stack.clear();
                    return;
                }
                self.advance_char();
                self.newline(false);
                continue;
            }

            if mixed && !self.line_continuation && !self.multiline_mode {
                let mut error = self.make_error("Mixed use of tabs and spaces for indentation.");
                error.start_line = self.line;
                error.start_column = 1;
                self.push_error_token(error);
            }

            if self.line_continuation || self.multiline_mode {
                return;
            }

            if self.indent_char == '\0' {
                self.indent_char = current_indent_char;
            } else if current_indent_char != self.indent_char {
                let mut error =
                    self.make_error(&format!(
                    "Used {} character for indentation instead of {} as used before in the file.",
                    if current_indent_char == ' ' { "space" } else { "tab" },
                    if self.indent_char == ' ' { "space" } else { "tab" }
                ));
                error.start_line = self.line;
                error.start_column = 1;
                self.push_error_token(error);
            }

            let previous_indent = if self.indent_level() > 0 {
                *self.indent_stack.last().unwrap()
            } else {
                0
            };
            if indent_count == previous_indent {
                return;
            }
            if indent_count > previous_indent {
                self.indent_stack.push(indent_count);
                self.pending_indents += 1;
            } else {
                if self.indent_level() == 0 {
                    self.push_error("Tokenizer bug: trying to dedent without previous indent.");
                    return;
                }
                while self.indent_level() > 0 && *self.indent_stack.last().unwrap() > indent_count {
                    self.indent_stack.pop();
                    self.pending_indents -= 1;
                }
                if (self.indent_level() > 0 && *self.indent_stack.last().unwrap() != indent_count)
                    || (self.indent_level() == 0 && indent_count != 0)
                {
                    let mut error =
                        self.make_error("Unindent doesn't match the previous indentation level.");
                    error.start_line = self.line;
                    error.start_column = 1;
                    error.end_column = self.column + 1;
                    self.push_error_token(error);
                    self.indent_stack.push(indent_count);
                }
            }
            break;
        }
    }

    fn skip_whitespace(&mut self) {
        if self.pending_indents != 0 {
            return;
        }

        let is_bol = self.column == 1;

        if is_bol {
            self.check_indent();
            return;
        }

        loop {
            match self.peek(0) {
                ' ' | '\t' => {
                    self.advance_char();
                }
                '\r' => {
                    self.advance_char();
                    if self.peek(0) != '\n' {
                        self.push_error("Stray carriage return character in source code.");
                        return;
                    }
                }
                '\n' => {
                    self.advance_char();
                    self.newline(!is_bol);
                    self.check_indent();
                }
                '#' => {
                    while self.peek(0) != '\n' && !self.is_at_end() {
                        self.advance_char();
                    }
                    if self.is_at_end() {
                        return;
                    }
                    self.advance_char();
                    self.newline(!is_bol);
                    self.check_indent();
                }
                _ => return,
            }
        }
    }

    pub fn scan(&mut self) -> Token {
        if self.has_error() {
            return self.pop_error();
        }

        self.skip_whitespace();

        if self.pending_newline {
            self.pending_newline = false;
            if !self.multiline_mode {
                return self.last_newline.clone();
            }
        }

        if self.has_error() {
            return self.pop_error();
        }

        self.start = self.pos;
        self.start_line = self.line;
        self.start_column = self.column;

        if self.pending_indents != 0 {
            // Position the synthetic token at the start of the indentation.
            self.start = self
                .start
                .saturating_sub((self.start_column - 1).max(0) as usize);
            self.start_column = 1;
            if self.pending_indents > 0 {
                self.pending_indents -= 1;
                return self.make_token(TokenType::Indent);
            } else {
                self.pending_indents += 1;
                let mut dedent = self.make_token(TokenType::Dedent);
                dedent.end_column += 1;
                return dedent;
            }
        }

        if self.is_at_end() {
            return self.make_token(TokenType::TkEof);
        }

        let c = self.advance_char();

        if c == '\\' {
            if self.peek(0) == '\r' {
                if self.peek(1) != '\n' {
                    return self.make_error("Unexpected carriage return character.");
                }
                self.advance_char();
            }
            if self.peek(0) != '\n' {
                return self.make_error("Expected new line after \"\\\".");
            }
            self.advance_char();
            self.newline(false);
            self.line_continuation = true;
            self.skip_whitespace();
            self.continuation_lines.push(self.line);
            return self.scan();
        }

        self.line_continuation = false;

        if is_digit(c) {
            return self.number();
        } else if c == 'r' && (self.peek(0) == '"' || self.peek(0) == '\'') {
            return self.string();
        } else if is_unicode_identifier_start(c) {
            return self.potential_identifier();
        }

        match c {
            '"' | '\'' => self.string(),
            '@' => self.annotation(),
            '~' => self.make_token(TokenType::Tilde),
            ',' => self.make_token(TokenType::Comma),
            ':' => self.make_token(TokenType::Colon),
            ';' => self.make_token(TokenType::Semicolon),
            '$' => self.make_token(TokenType::Dollar),
            '?' => self.make_token(TokenType::QuestionMark),
            '`' => self.make_token(TokenType::Backtick),
            '(' => {
                self.push_paren('(');
                self.make_token(TokenType::ParenthesisOpen)
            }
            '[' => {
                self.push_paren('[');
                self.make_token(TokenType::BracketOpen)
            }
            '{' => {
                self.push_paren('{');
                self.make_token(TokenType::BraceOpen)
            }
            ')' => {
                if !self.pop_paren('(') {
                    return self.make_paren_error(c);
                }
                self.make_token(TokenType::ParenthesisClose)
            }
            ']' => {
                if !self.pop_paren('[') {
                    return self.make_paren_error(c);
                }
                self.make_token(TokenType::BracketClose)
            }
            '}' => {
                if !self.pop_paren('{') {
                    return self.make_paren_error(c);
                }
                self.make_token(TokenType::BraceClose)
            }
            '!' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::BangEqual)
                } else {
                    self.make_token(TokenType::Bang)
                }
            }
            '.' => {
                if self.peek(0) == '.' {
                    self.advance_char();
                    if self.peek(0) == '.' {
                        self.advance_char();
                        self.make_token(TokenType::PeriodPeriodPeriod)
                    } else {
                        self.make_token(TokenType::PeriodPeriod)
                    }
                } else if is_digit(self.peek(0)) {
                    self.number()
                } else {
                    self.make_token(TokenType::Period)
                }
            }
            '+' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::PlusEqual)
                } else if is_digit(self.peek(0)) && !self.last_token.can_precede_bin_op() {
                    self.number()
                } else {
                    self.make_token(TokenType::Plus)
                }
            }
            '-' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::MinusEqual)
                } else if is_digit(self.peek(0)) && !self.last_token.can_precede_bin_op() {
                    self.number()
                } else if self.peek(0) == '>' {
                    self.advance_char();
                    self.make_token(TokenType::ForwardArrow)
                } else {
                    self.make_token(TokenType::Minus)
                }
            }
            '*' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::StarEqual)
                } else if self.peek(0) == '*' {
                    if self.peek(1) == '=' {
                        self.advance_char();
                        self.advance_char();
                        self.make_token(TokenType::StarStarEqual)
                    } else {
                        self.advance_char();
                        self.make_token(TokenType::StarStar)
                    }
                } else {
                    self.make_token(TokenType::Star)
                }
            }
            '/' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::SlashEqual)
                } else {
                    self.make_token(TokenType::Slash)
                }
            }
            '%' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::PercentEqual)
                } else {
                    self.make_token(TokenType::Percent)
                }
            }
            '^' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::CaretEqual)
                } else if self.peek(0) == '"' || self.peek(0) == '\'' {
                    self.string()
                } else {
                    self.make_token(TokenType::Caret)
                }
            }
            '&' => {
                if self.peek(0) == '&' {
                    self.advance_char();
                    self.make_token(TokenType::AmpersandAmpersand)
                } else if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::AmpersandEqual)
                } else if self.peek(0) == '"' || self.peek(0) == '\'' {
                    self.string()
                } else {
                    self.make_token(TokenType::Ampersand)
                }
            }
            '|' => {
                if self.peek(0) == '|' {
                    self.advance_char();
                    self.make_token(TokenType::PipePipe)
                } else if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::PipeEqual)
                } else {
                    self.make_token(TokenType::Pipe)
                }
            }
            '=' => {
                if self.peek(0) == '=' {
                    self.check_vcs_marker('=', TokenType::EqualEqual)
                } else {
                    self.make_token(TokenType::Equal)
                }
            }
            '<' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::LessEqual)
                } else if self.peek(0) == '<' {
                    if self.peek(1) == '=' {
                        self.advance_char();
                        self.advance_char();
                        self.make_token(TokenType::LessLessEqual)
                    } else {
                        self.check_vcs_marker('<', TokenType::LessLess)
                    }
                } else {
                    self.make_token(TokenType::Less)
                }
            }
            '>' => {
                if self.peek(0) == '=' {
                    self.advance_char();
                    self.make_token(TokenType::GreaterEqual)
                } else if self.peek(0) == '>' {
                    if self.peek(1) == '=' {
                        self.advance_char();
                        self.advance_char();
                        self.make_token(TokenType::GreaterGreaterEqual)
                    } else {
                        self.check_vcs_marker('>', TokenType::GreaterGreater)
                    }
                } else {
                    self.make_token(TokenType::Greater)
                }
            }
            _ => {
                if is_whitespace(c) {
                    self.make_error(&format!(
                        "Invalid white space character U+{:04X}.",
                        c as u32
                    ))
                } else {
                    self.make_error(&format!(
                        "Invalid character \"{}\" (U+{:04X}).",
                        c, c as u32
                    ))
                }
            }
        }
    }
}

impl Default for Tokenizer {
    fn default() -> Self {
        Self::new()
    }
}
