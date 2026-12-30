//! The expressions of SugarCube and Harlowe.
use crate::{MigrationRemedy, guidance::Advice};
use std::borrow::Cow;

use super::builtin::{HarloweMacro, harlowe};
use super::format::Format;
use super::scan::{arguments, name_len, quoted, unescaped};
use super::story::Story;
use super::syntax::Asks;
use super::{FUNCTIONS, SUGARCUBE, TWEE};
use crate::VariableAccess as Access;
use crate::script::Tool;
use crate::script::expression::{self, Assignment, Expression, Literal, Question, Token};
use crate::script::syntax::{Args, Effect, StatementKind};

/// What `print` shows, once it's read.
pub(super) enum Shown<'a> {
    Text(Cow<'a, str>),
    Variable(Cow<'a, str>),
}

/// The parts of `source`, with each name as it's written.
pub(super) fn tokens(source: &str) -> Result<Vec<Token<'_>>, String> {
    const SYMBOLS: [(&str, &str); 12] = [
        ("===", "=="),
        ("!==", "!="),
        ("==", "=="),
        ("!=", "!="),
        ("&&", "&&"),
        ("||", "||"),
        ("<=", "<="),
        (">=", ">="),
        ("+=", "+="),
        ("-=", "-="),
        ("++", "++"),
        ("--", "--"),
    ];
    let mut tokens = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let (token, len) = if matches!(first, '"' | '\'') {
            let Some((text, after)) = quoted(rest) else {
                return Err(format!("This text has no closing `{first}`."));
            };
            (Token::Text(unescaped(text)), rest.len() - after.len())
        } else if first == '$' {
            let Some((name, len)) = variable(rest)? else {
                return Err("This `$` has no name after it.".to_owned());
            };
            (Token::Variable(name), len)
        } else if first == '_' {
            let len = rest.find(char::is_whitespace).unwrap_or(rest.len());
            return Err(format!(
                "Recite has no temporary variables. Start the name of `{}` with `$` instead.",
                &rest[..len]
            ));
        } else if first.is_ascii_digit() {
            let is_number = |character: char| character == '.' || character.is_ascii_digit();
            let len = rest.find(|character| !is_number(character));
            let len = len.unwrap_or(rest.len());
            (Token::Number(&rest[..len]), len)
        } else if let Some(len) = path_len(rest) {
            (Token::Name(&rest[..len]), len)
        } else if let Some((written, symbol)) = SYMBOLS
            .iter()
            .find(|(written, _)| rest.starts_with(written))
        {
            (Token::Symbol(symbol), written.len())
        } else {
            let len = first.len_utf8();
            (Token::Symbol(&rest[..len]), len)
        };
        rest = rest[len..].trim_start();
        // `is not` is one comparison.
        if token == Token::Name("isnot") || token == Token::Name("is") && is_not(rest) {
            rest = rest.trim_prefix("not").trim_start();
            tokens.push(Token::Symbol("!="));
        } else {
            tokens.push(token);
        }
    }
    Ok(tokens)
}

fn is_not(rest: &str) -> bool {
    rest.strip_prefix("not")
        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

/// How long the name at the start of `text` is, with the objects that it's in.
fn path_len(text: &str) -> Option<usize> {
    let mut len = name_len(text)?;
    while let Some(property) = text[len..].strip_prefix('.')
        && let Some(property_len) = name_len(property)
    {
        len += 1 + property_len;
    }
    Some(len)
}

/// The variable at the start of `text`, named after its properties too, and how long it is.
fn variable(text: &str) -> Result<Option<(Cow<'_, str>, usize)>, String> {
    let Some(len) = name_len(&text[1..]) else {
        return Ok(None);
    };
    let mut end = 1 + len;
    let mut name = Cow::Borrowed(&text[1..end]);
    loop {
        let rest = &text[end..];
        let Some(property) = rest.strip_prefix('.').or_else(|| rest.strip_prefix("'s ")) else {
            break;
        };
        let start = end + rest.len() - property.len();
        let len = name_len(property).filter(|len| {
            let is_call = property[*len..].starts_with('(');
            property[..*len] != *"length" && !is_call
        });
        let Some(len) = len else {
            return Err(inside(&text[..end]));
        };
        name = format!("{name}.{}", &property[..len]).into();
        end = start + len;
    }
    if text[end..].starts_with('[') {
        return Err(inside(&text[..end]));
    }
    Ok(Some((name, end)))
}

fn inside(variable: &str) -> String {
    format!(
        "Recite can't read or change what's inside `{variable}`. Do this in your game, with a \
         condition such as `has_item(\"lantern\")` or an effect such as `give(\"lantern\")`."
    )
}

/// `tokens` with what Harlowe leaves out written in full: `it`, and the variable of a second
/// comparison, as in `$gold > 3 and < 9`.
fn in_full(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let mut full: Vec<Token<'_>> = Vec::with_capacity(tokens.len());
    let mut variable = None;
    for token in tokens {
        let is_order = matches!(token, Token::Symbol("<" | ">" | "<=" | ">=" | "==" | "!="))
            || token == Token::Name("is");
        let is_after_word = matches!(full.last(), Some(Token::Name("and" | "or")));
        let is_it = token == Token::Name("it");
        if let Some(variable) = &variable
            && (is_it || is_order && is_after_word)
        {
            full.push(Token::clone(variable));
        }
        if matches!(token, Token::Variable(_)) {
            variable = Some(token.clone());
        }
        if !is_it || variable.is_none() {
            full.push(token);
        }
    }
    full
}

/// `5 into $gold` as `$gold = 5`.
fn put(mut tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    if let [.., Token::Name("into"), Token::Variable(_)] = tokens.as_slice()
        && let Some(variable) = tokens.pop()
    {
        tokens.pop();
        tokens.splice(0..0, [variable, Token::Symbol("=")]);
    }
    tokens
}

/// What a set or put does to its variable, when Recite can do it.
pub(super) fn assigned(source: &str) -> Option<(Cow<'_, str>, Assignment<'_>)> {
    expression::assignment(&in_full(put(tokens(source).ok()?)))
}

impl<'a> Story<'a> {
    /// The parts of `source` in the passage called `title`, where each question about a visit is
    /// about the variable that remembers it.
    fn tokens(&self, title: &str, source: &'a str) -> Result<Vec<Token<'a>>, Advice> {
        let written = tokens(source).map_err(Advice::calculation)?;
        let tokens = in_full(self.visits.replace(title, written));
        for (index, token) in tokens.iter().enumerate() {
            if let (Token::Name(name), Some(Token::Symbol(":"))) = (token, tokens.get(index + 1)) {
                let detail =
                    format!("Recite has no `({name}:)`. Use a function in your game instead.");
                let remedy = if self.format == Format::Harlowe
                    && tokens[..index].last() == Some(&Token::Symbol("("))
                    && let Some(HarloweMacro::Unsupported(advice)) =
                        harlowe(&name.to_ascii_lowercase())
                {
                    advice.remedy
                } else {
                    None
                };
                return Err(Advice::with(
                    detail,
                    remedy.unwrap_or(MigrationRemedy::Calculation),
                ));
            }
        }
        Ok(tokens)
    }

    const fn tool(&self) -> &'static Tool {
        match self.format {
            // An export has brackets wherever they matter.
            Format::Harlowe | Format::Recite => &TWEE,
            Format::SugarCube | Format::Other => &SUGARCUBE,
        }
    }

    pub(super) fn condition(&self, title: &str, asks: Asks<'a>) -> Result<Expression<'a>, Advice> {
        match asks {
            Asks::Condition(source) => self.truth(&self.tokens(title, source)?),
            Asks::Not(source) => Ok(self.truth(&self.tokens(title, source)?)?.negated()),
            Asks::Case { subject, values } => self.case(title, subject, values),
            Asks::Exported(source) => exported(source).map_err(Advice::calculation),
            Asks::Nothing => Err(Advice::with(
                "This condition is empty.",
                MigrationRemedy::Calculation,
            )),
        }
    }

    fn truth(&self, tokens: &[Token<'a>]) -> Result<Expression<'a>, Advice> {
        let advise = |detail| Advice::with(detail, remedy(tokens));
        let condition = expression::condition(self.tool(), &called(tokens)).map_err(advise)?;
        let mut unknown = None;
        condition.visit(&mut |part| {
            if let Expression::Call(call) | Expression::Equals(call, _) = part
                && FUNCTIONS.contains(&call.function)
            {
                unknown.get_or_insert(call.function);
            }
        });
        if let Some(function) = unknown {
            return Err(advise(no_function(function)));
        }
        condition
            .with_truth(&|variable| self.kind(variable), &|variable| {
                let asks = expression::Asks::Compares(Access::Is, Literal::Text("".into()));
                Ok(Expression::Variable(Question { variable, asks }).negated())
            })
            .map_err(advise)
    }

    fn case(
        &self,
        title: &str,
        subject: &'a str,
        values: &'a str,
    ) -> Result<Expression<'a>, Advice> {
        let subject = self.tokens(title, subject)?;
        let mut tokens = Vec::new();
        for value in arguments(values) {
            if !tokens.is_empty() {
                tokens.push(Token::Symbol("||"));
            }
            tokens.extend(subject.iter().cloned());
            tokens.push(Token::Symbol("=="));
            tokens.extend(value.tokens().map_err(Advice::calculation)?);
        }
        self.truth(&tokens)
    }

    /// What `source` shows.
    pub(super) fn shown(&self, title: &str, source: &'a str) -> Result<Shown<'a>, Advice> {
        let tokens = self.tokens(title, source)?;
        if let [Token::Variable(variable)] = tokens.as_slice() {
            return Ok(Shown::Variable(variable.clone()));
        }
        Ok(Shown::Text(match expression::literal(&tokens) {
            Some(Literal::Text(text)) => text,
            Some(Literal::Number(number)) => number.into(),
            Some(Literal::Boolean(value)) => value.to_string().into(),
            None => {
                let detail = format!(
                    "Recite can only show a variable here. Work out `{source}` in your game."
                );
                return Err(Advice::with(detail, remedy(&tokens)));
            }
        }))
    }

    /// What `source` changes or calls.
    pub(super) fn logic(&self, title: &str, source: &'a str) -> StatementKind<'a> {
        let tokens = match self.tokens(title, source) {
            Ok(tokens) => put(tokens),
            Err(detail) => return StatementKind::Set(Err(detail)),
        };
        if let [Token::Name(function), Token::Symbol("("), ..] = tokens.as_slice() {
            return StatementKind::Effect(self.call(function, &tokens));
        }
        if let Some(assignment) = expression::assignment(&tokens) {
            return StatementKind::Set(Ok(assignment));
        }
        let detail = format!(
            "Recite can only set a variable, add to it or subtract from it. Do `{source}` in \
             your game."
        );
        StatementKind::Unsupported {
            detail: Advice::with(detail, remedy(&tokens)),
            ends: false,
        }
    }

    fn call(&self, function: &'a str, tokens: &[Token<'a>]) -> Effect<'a> {
        let args = if FUNCTIONS.contains(&own_name(function)) {
            Err(no_function(function))
        } else {
            match expression::condition(self.tool(), &called(tokens)) {
                Ok(Expression::Call(call)) => Ok(Args::Values(call.args)),
                Ok(_) => Err("Put only one function call here.".to_owned()),
                Err(detail) => Err(detail),
            }
        };
        Effect {
            function: own_name(function).into(),
            args,
        }
    }

    /// The first value of a variable, from a passage that plays before the story starts.
    pub(super) fn declaration(
        &self,
        title: &str,
        source: &'a str,
    ) -> Result<(Cow<'a, str>, Literal<'a>), String> {
        let tokens = put(self.tokens(title, source).unwrap_or_default());
        match expression::assignment(&tokens) {
            Some((variable, Assignment::Set(value))) => Ok((variable, value)),
            _ => Err(format!(
                "Recite can't convert `{source}`. Set it in your game before the dialogue starts."
            )),
        }
    }
}

fn remedy(tokens: &[Token<'_>]) -> MigrationRemedy {
    if tokens.windows(2).any(|pair| {
        matches!(
            pair,
            [
                Token::Name("either" | "random" | "randomFloat"),
                Token::Symbol("(")
            ]
        )
    }) {
        MigrationRemedy::Random
    } else {
        MigrationRemedy::Calculation
    }
}

/// `tokens` where each function has only its own name, and not that of the object it's in.
fn called<'a>(tokens: &[Token<'a>]) -> Vec<Token<'a>> {
    let is_call = |index: usize| tokens.get(index + 1) == Some(&Token::Symbol("("));
    let tokens = tokens.iter().enumerate();
    tokens
        .map(|(index, token)| match token {
            Token::Name(name) if is_call(index) => Token::Name(own_name(name)),
            token => token.clone(),
        })
        .collect()
}

/// A condition that Recite exported, where a value that's one word has no quotes.
pub(super) fn exported(source: &str) -> Result<Expression<'_>, String> {
    let tokens = in_words(&tokens(source)?);
    expression::condition(&TWEE, &tokens)
}

/// An effect that Recite exported, if that's what `source` is.
pub(super) fn exported_effect(source: &str) -> Option<Effect<'_>> {
    let tokens = in_words(&tokens(source).ok()?);
    let Expression::Call(call) = expression::condition(&TWEE, &tokens).ok()? else {
        return None;
    };
    Some(Effect {
        function: call.function.into(),
        args: Ok(Args::Values(call.args)),
    })
}

/// `tokens` with each value that has no quotes as text.
fn in_words<'a>(tokens: &[Token<'a>]) -> Vec<Token<'a>> {
    const WORDS: [&str; 6] = ["and", "or", "not", "is", "true", "false"];
    let is_call = |index: usize| tokens.get(index + 1) == Some(&Token::Symbol("("));
    let words = tokens.iter().enumerate().map(|(index, token)| match token {
        Token::Name(name) if !is_call(index) && !WORDS.contains(name) => {
            Token::Text((*name).into())
        }
        token => token.clone(),
    });
    words.collect()
}

fn no_function(function: &str) -> String {
    format!("Recite has no `{function}`. Use a function in your game instead.")
}

fn own_name(function: &str) -> &str {
    function.rsplit('.').next().unwrap_or(function)
}
