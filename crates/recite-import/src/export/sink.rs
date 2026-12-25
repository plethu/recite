//! What an export target writes, one Recite construct at a time.
use recite_core::SourceSpan;
use recite_core::ast::{
    Argument, ChoiceEcho, ConditionExpression, EffectMode, InterpolationBinding, SourceMetadata,
    SourceText,
};

/// Receives a project's constructs in source order. No method has a default, so a construct added
/// to the language makes every target decide how to carry it.
pub(super) trait Sink {
    fn block(&mut self, block: &Block<'_>);
    fn line(&mut self, line: &Line<'_>);
    fn choice(&mut self, choice: &Choice<'_>);
    /// After the last of the choices offered together.
    fn end_prompt(&mut self);
    fn jump(&mut self, jump: &Jump<'_>);
    fn effect(&mut self, effect: &Effect<'_>);
    fn branch(&mut self, branch: &Branch<'_>);
    /// One line of a comment.
    fn comment(&mut self, text: &str);
    /// Where statements start that nothing reaches, before they're written as comments.
    fn unreachable(&mut self, span: &SourceSpan);
}

pub(super) const UNREACHABLE: &str = "This never plays, because the choices before it all lead \
                                      somewhere else. It's now a comment.";

pub(super) struct Block<'a> {
    pub(super) id: &'a str,
    pub(super) metadata: &'a SourceMetadata,
    pub(super) span: &'a SourceSpan,
}

pub(super) struct Line<'a> {
    pub(super) id: &'a str,
    /// The line's own speaker, or its block's.
    pub(super) speaker: Option<&'a str>,
    pub(super) text: &'a SourceText,
    pub(super) plural: Option<&'a SourceText>,
    pub(super) bindings: Vec<InterpolationBinding>,
    pub(super) metadata: &'a SourceMetadata,
}

pub(super) struct Choice<'a> {
    pub(super) id: &'a str,
    pub(super) text: &'a SourceText,
    pub(super) bindings: Vec<InterpolationBinding>,
    pub(super) metadata: &'a SourceMetadata,
    pub(super) requires: Option<&'a ConditionExpression>,
    /// Why the choice is unavailable, when it says so itself.
    pub(super) reason: Option<&'a str>,
    pub(super) echo: &'a ChoiceEcho,
    pub(super) target: Target<'a>,
    pub(super) span: &'a SourceSpan,
}

#[derive(Clone, Copy)]
pub(super) enum Target<'a> {
    Block(&'a str),
    End,
}

pub(super) struct Jump<'a> {
    pub(super) target: Target<'a>,
    /// Whether nothing in the block comes after it.
    pub(super) closes_block: bool,
}

pub(super) struct Effect<'a> {
    pub(super) mode: EffectMode,
    pub(super) function: &'a str,
    /// In schema order.
    pub(super) args: Vec<&'a Argument>,
    pub(super) span: &'a SourceSpan,
}

pub(super) enum Branch<'a> {
    If(&'a ConditionExpression),
    /// The first or a later case of a `:match`.
    Case {
        position: CasePosition,
        function: &'a str,
        args: Vec<&'a Argument>,
        value: &'a str,
        span: &'a SourceSpan,
    },
    Otherwise,
    End,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum CasePosition {
    First,
    Later,
}
