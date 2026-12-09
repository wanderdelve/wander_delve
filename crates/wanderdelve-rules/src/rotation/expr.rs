//! Conditions: short expressions, read once and evaluated each time the bot picks what to use.
//! They're numbers, names and calls joined by operators, as rotation write-ups put it:
//!
//! ```text
//! momentum >= 3 && !target.has(judged)
//! target.refreshable(rend) || enemies(8) >= 3
//! (energy.deficit < 20 || ready(fury)) && time > 2
//! ```
//!
//! Operators, loosest first: ||, &&, then == != < <= > >=, then + -, then * /, then ! and -
//! before a value. A comparison or ! gives 1 for true and 0 for false, and anything other than 0
//! is true. Names are dotted, like target.health; a call is a name with arguments in brackets,
//! each a number or a bare word, like an ability or status id. What each name and call means is
//! the Env's (names.rs lists them).

use std::fmt;

use crate::{Error, Result, bail};

/// A condition read from its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    text: String,
    root: Node,
}

/// The condition as it was written.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Expr {
    /// The condition's value in env.
    pub fn eval(&self, env: &dyn Env) -> Result<f64> {
        self.root.eval(env)
    }

    /// Whether the condition holds in env.
    pub fn is_true(&self, env: &dyn Env) -> Result<bool> {
        Ok(self.eval(env)? != 0.0)
    }

    /// Calls f with each name and call the condition asks for, to check them before it's run.
    pub fn uses(&self, mut f: impl FnMut(&str, &[Arg], bool)) {
        self.root.walk(&mut |n| match n {
            Node::Name(name) => f(name, &[], false),
            Node::Call(name, args) => f(name, args, true),
            _ => {}
        });
    }
}

/// A call's argument: a number, or a bare word.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arg {
    pub word: String,
    pub number: f64,
}

/// What names and calls are worth. value is a dotted name's, as "target.health"; call is a call's,
/// as "target.remains" with [rend].
pub trait Env {
    fn value(&self, name: &str) -> Result<f64>;
    fn call(&self, name: &str, args: &[Arg]) -> Result<f64>;
}

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Number(f64),
    Name(String),
    Call(String, Vec<Arg>),
    Unary(&'static str, Box<Node>),
    Binary(&'static str, Box<Node>, Box<Node>),
}

impl Node {
    fn eval(&self, env: &dyn Env) -> Result<f64> {
        match self {
            Node::Number(n) => Ok(*n),
            Node::Name(n) => env.value(n),
            Node::Call(n, args) => env.call(n, args),
            Node::Unary(op, of) => {
                let v = of.eval(env)?;
                if *op == "!" {
                    return Ok(truth(v == 0.0));
                }
                Ok(-v)
            }
            Node::Binary(op, left, right) => {
                let l = left.eval(env)?;
                // && and || stop early, so a call that can't be answered on the other side isn't
                // asked.
                match *op {
                    "&&" if l == 0.0 => return Ok(0.0),
                    "||" if l != 0.0 => return Ok(1.0),
                    _ => {}
                }
                let r = right.eval(env)?;
                match *op {
                    "&&" | "||" => Ok(truth(r != 0.0)),
                    "==" => Ok(truth(l == r)),
                    "!=" => Ok(truth(l != r)),
                    "<" => Ok(truth(l < r)),
                    "<=" => Ok(truth(l <= r)),
                    ">" => Ok(truth(l > r)),
                    ">=" => Ok(truth(l >= r)),
                    "+" => Ok(l + r),
                    "-" => Ok(l - r),
                    "*" => Ok(l * r),
                    "/" => {
                        if r == 0.0 {
                            return Ok(f64::INFINITY.copysign(l));
                        }
                        Ok(l / r)
                    }
                    _ => bail!("no operator {op:?}"),
                }
            }
        }
    }

    fn walk(&self, f: &mut dyn FnMut(&Node)) {
        f(self);
        match self {
            Node::Unary(_, of) => of.walk(f),
            Node::Binary(_, left, right) => {
                left.walk(f);
                right.walk(f);
            }
            _ => {}
        }
    }
}

fn truth(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// Reads a condition, or says where it's wrong.
pub fn parse(text: &str) -> Result<Expr> {
    let tokens = lex(text).map_err(|e| e.context(format!("{text:?}")))?;
    let mut p = Parser { tokens, at: 0 };
    let mut root = p.or();
    if root.is_ok() && p.at < p.tokens.len() {
        root = Err(Error::new(format!(
            "{:?} after the end of the condition",
            p.tokens[p.at].text
        )));
    }
    let root = root.map_err(|e| e.context(format!("{text:?}")))?;
    Ok(Expr {
        text: text.to_string(),
        root,
    })
}

/// parse for conditions known to be right, as in tests.
pub fn must_parse(text: &str) -> Expr {
    parse(text).unwrap_or_else(|e| panic!("{e}"))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Past the last token.
    End,
    Num,
    Word,
    Op,
    Open,
    Close,
    Comma,
}

#[derive(Debug, Clone)]
struct Token {
    kind: Kind,
    text: String,
}

const OPS: &[&str] = &[
    "&&", "||", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "!",
];

fn lex(text: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let rs: Vec<char> = text.chars().collect();
    let digit = |i: usize| i < rs.len() && rs[i].is_numeric();
    let letter = |i: usize| i < rs.len() && rs[i].is_alphabetic();
    let mut i = 0;
    while i < rs.len() {
        let r = rs[i];
        if r.is_whitespace() {
            i += 1;
        } else if r == '(' || r == ')' || r == ',' {
            let kind = match r {
                '(' => Kind::Open,
                ')' => Kind::Close,
                _ => Kind::Comma,
            };
            out.push(Token {
                kind,
                text: r.to_string(),
            });
            i += 1;
        } else if digit(i) || r == '.' && digit(i + 1) {
            let mut j = i;
            while digit(j) || j < rs.len() && rs[j] == '.' {
                j += 1;
            }
            out.push(Token {
                kind: Kind::Num,
                text: rs[i..j].iter().collect(),
            });
            i = j;
        } else if r.is_alphabetic() || r == '_' {
            let mut j = i;
            while letter(j)
                || digit(j)
                || j < rs.len() && matches!(rs[j], '_' | '.' | '/')
                || j < rs.len() && rs[j] == '-' && letter(j + 1)
            {
                j += 1;
            }
            let word: String = rs[i..j].iter().collect();
            out.push(Token {
                kind: Kind::Word,
                text: word.trim_end_matches('.').to_string(),
            });
            i = j;
        } else {
            let rest: String = rs[i..].iter().collect();
            let Some(found) = OPS.iter().find(|op| rest.starts_with(**op)) else {
                bail!("{:?} isn't part of a condition", r.to_string());
            };
            out.push(Token {
                kind: Kind::Op,
                text: found.to_string(),
            });
            i += found.chars().count();
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Token {
        self.tokens.get(self.at).cloned().unwrap_or(Token {
            kind: Kind::End,
            text: String::new(),
        })
    }

    /// Takes the next token if it's of kind and, given texts, one of them.
    fn take(&mut self, kind: Kind, texts: &[&'static str]) -> Option<&'static str> {
        let t = self.peek();
        if t.kind != kind {
            return None;
        }
        let found = if texts.is_empty() {
            ""
        } else {
            *texts.iter().find(|s| t.text == **s)?
        };
        self.at += 1;
        Some(found)
    }

    /// Reads operands joined by any of `here`, each operand read by next.
    fn level(&mut self, next: fn(&mut Parser) -> Result<Node>, here: &[&'static str]) -> Result<Node> {
        let mut left = next(self)?;
        loop {
            let Some(op) = self.take(Kind::Op, here) else {
                return Ok(left);
            };
            let right = next(self)?;
            left = Node::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn or(&mut self) -> Result<Node> {
        self.level(Parser::and, &["||"])
    }

    fn and(&mut self) -> Result<Node> {
        self.level(Parser::compare, &["&&"])
    }

    fn compare(&mut self) -> Result<Node> {
        self.level(Parser::sum, &["==", "!=", "<=", ">=", "<", ">"])
    }

    fn sum(&mut self) -> Result<Node> {
        self.level(Parser::product, &["+", "-"])
    }

    fn product(&mut self) -> Result<Node> {
        self.level(Parser::prefix, &["*", "/"])
    }

    fn prefix(&mut self) -> Result<Node> {
        if let Some(op) = self.take(Kind::Op, &["!", "-"]) {
            let of = self.prefix()?;
            return Ok(Node::Unary(op, Box::new(of)));
        }
        self.value()
    }

    fn value(&mut self) -> Result<Node> {
        let t = self.peek();
        match t.kind {
            Kind::Num => {
                self.at += 1;
                Ok(Node::Number(number(&t.text)?))
            }
            Kind::Open => {
                self.at += 1;
                let inner = self.or()?;
                if self.take(Kind::Close, &[]).is_none() {
                    bail!("a ( with no )");
                }
                Ok(inner)
            }
            Kind::Word => {
                self.at += 1;
                if self.take(Kind::Open, &[]).is_none() {
                    return Ok(Node::Name(t.text));
                }
                let mut args = Vec::new();
                loop {
                    if self.take(Kind::Close, &[]).is_some() {
                        return Ok(Node::Call(t.text, args));
                    }
                    if !args.is_empty() && self.take(Kind::Comma, &[]).is_none() {
                        bail!("{}'s arguments need commas between them", t.text);
                    }
                    let a = self.peek();
                    match a.kind {
                        Kind::Num => args.push(Arg {
                            number: number(&a.text)?,
                            ..Arg::default()
                        }),
                        Kind::Word => args.push(Arg {
                            word: a.text,
                            ..Arg::default()
                        }),
                        _ => bail!("{}'s arguments are numbers or words, not {:?}", t.text, a.text),
                    }
                    self.at += 1;
                }
            }
            Kind::End => bail!("it ends where a value should be"),
            _ => bail!("{:?} where a value should be", t.text),
        }
    }
}

/// A number token's value, as Go's strconv.ParseFloat reads it.
fn number(text: &str) -> Result<f64> {
    text.parse()
        .map_err(|_| Error::new(format!("{text:?} isn't a number")))
}
