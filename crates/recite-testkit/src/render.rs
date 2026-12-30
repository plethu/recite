//! Render a generated program as `.recite` source.

use std::fmt::Write as _;

use crate::program::{
    ArmSpec, ChoiceSpec, Cond, CountSource, EffectSpec, FileIndex, LineSpec, Program, Scrutinee,
    Stmt, Target,
};

impl Program {
    /// Each file's path and source, in declaration order.
    #[must_use]
    pub fn sources(&self) -> Vec<(String, String)> {
        self.files
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                let file = FileIndex::new(index);
                let mut out = String::new();
                for (block, block_spec) in spec.blocks.iter().enumerate() {
                    if block > 0 {
                        out.push('\n');
                    }
                    let default = if index == 0 && block == 0 {
                        " default"
                    } else {
                        ""
                    };
                    let _ = writeln!(out, ":: {}{default}", block_spec.id);
                    Renderer {
                        program: self,
                        file,
                        out: &mut out,
                    }
                    .statements(0, &block_spec.body);
                }
                (spec.path.clone(), out)
            })
            .collect()
    }

    /// The source of the block with `id`, without its header's default
    /// marker, or `None` when the program has no such block. Equal text
    /// means the block was not changed between two revisions.
    #[must_use]
    pub fn block_source(&self, id: &str) -> Option<String> {
        self.files.iter().enumerate().find_map(|(index, spec)| {
            let block = spec.blocks.iter().find(|block| block.id == id)?;
            let mut out = format!("{} :: {}\n", spec.path, block.id);
            Renderer {
                program: self,
                file: FileIndex::new(index),
                out: &mut out,
            }
            .statements(0, &block.body);
            Some(out)
        })
    }
}

struct Renderer<'a> {
    program: &'a Program,
    file: FileIndex,
    out: &'a mut String,
}

impl Renderer<'_> {
    fn statements(&mut self, indent: usize, statements: &[Stmt]) {
        for statement in statements {
            self.statement(indent, statement);
        }
    }

    fn statement(&mut self, indent: usize, statement: &Stmt) {
        let pad = " ".repeat(indent);
        match statement {
            Stmt::Line(line) => self.line(indent, line),
            Stmt::Choices(choices) => {
                for (index, choice) in choices.iter().enumerate() {
                    if index > 0 && choice.comment_before {
                        let _ = writeln!(self.out, "{pad}# between choices");
                    }
                    self.choice(indent, choice);
                }
            }
            Stmt::Effect(effect) => {
                let _ = writeln!(
                    self.out,
                    "{pad}! {} {}",
                    effect.mode().as_str(),
                    call(*effect)
                );
            }
            Stmt::If {
                condition,
                then,
                otherwise,
            } => {
                let _ = writeln!(self.out, "{pad}:if {}", condition_source(condition, true));
                self.statements(indent + 2, then);
                if !otherwise.is_empty() {
                    let _ = writeln!(self.out, "{pad}:else");
                    self.statements(indent + 2, otherwise);
                }
            }
            Stmt::Match { scrutinee, arms } => {
                let _ = writeln!(self.out, "{pad}:match {}", scrutinee_call(*scrutinee));
                for ArmSpec { pattern, body } in arms {
                    let _ = writeln!(self.out, "{pad}  :case {}", pattern.unwrap_or("_"));
                    self.statements(indent + 4, body);
                }
            }
            Stmt::Divert(target) => {
                let target = self.target(*target);
                let _ = writeln!(self.out, "{pad}-> {target}");
            }
            Stmt::Comment => {
                let _ = writeln!(self.out, "{pad}# generated comment");
            }
        }
    }

    fn line(&mut self, indent: usize, line: &LineSpec) {
        let pad = " ".repeat(indent);
        let mut header = String::new();
        if let Some(speaker) = line.speaker {
            let _ = write!(header, "speaker={speaker} ");
        }
        match line.count {
            Some(CountSource::Bound) => header.push_str("bind=(tally:int=$count) "),
            Some(CountSource::Plural) => header.push_str("plural=count "),
            Some(CountSource::BoundPlural) => header.push_str("bind=(count:int=$count) "),
            Some(CountSource::Input) | None => {}
        }
        let _ = writeln!(self.out, "{pad}> {header}@{}", line.id);
        let _ = writeln!(self.out, "{pad}  {}", line_text(line));
        if let Some(plural) = plural_line_text(line) {
            let _ = writeln!(self.out, "{pad}  | {plural}");
        }
        for choice in &line.choices {
            self.choice(indent + 2, choice);
        }
    }

    fn choice(&mut self, indent: usize, choice: &ChoiceSpec) {
        let pad = " ".repeat(indent);
        let requires = choice
            .requires
            .as_ref()
            .map(|condition| format!("requires=({}) ", cond(condition)))
            .unwrap_or_default();
        let target = self.target(choice.target);
        let _ = writeln!(self.out, "{pad}? {requires}@{}", choice.id);
        let _ = writeln!(self.out, "{pad}  {}", choice.text);
        let _ = writeln!(self.out, "{pad}  -> {target}");
    }

    fn target(&self, target: Target) -> String {
        match target {
            Target::End => "END".to_owned(),
            Target::Block(position) => {
                let block = &self.program.block(position).id;
                if position.file == self.file {
                    block.clone()
                } else {
                    let path = &self.program.files[position.file.index()].path;
                    format!("{path}::{block}")
                }
            }
        }
    }
}

/// The authored text of a line, with its placeholder when it shows the count. A plural line's
/// singular form leaves the count out.
#[must_use]
pub fn line_text(line: &LineSpec) -> String {
    match line.count {
        Some(CountSource::Bound) => format!("Count {{tally}}, {}", line.text),
        Some(CountSource::Input) => format!("Count {{count}}, {}", line.text),
        Some(CountSource::Plural | CountSource::BoundPlural) => {
            format!("One count, {}", line.text)
        }
        None => line.text.clone(),
    }
}

/// The authored `|` form of a plural line.
#[must_use]
pub fn plural_line_text(line: &LineSpec) -> Option<String> {
    matches!(
        line.count,
        Some(CountSource::Plural | CountSource::BoundPlural)
    )
    .then(|| format!("Counts {{count}}, {}", line.text))
}

/// The source form of an effect call.
#[must_use]
pub fn call(effect: EffectSpec) -> String {
    let actors = effect.actors();
    let names = actors.iter().map(|actor| actor.name()).collect::<Vec<_>>();
    format!("{}({})", effect.function(), names.join(", "))
}

/// The source form of a `:match` scrutinee.
#[must_use]
pub fn scrutinee_call(scrutinee: Scrutinee) -> String {
    match scrutinee {
        Scrutinee::Mood => "mood()".to_owned(),
        Scrutinee::Stage(actor) => format!("stage({})", actor.name()),
    }
}

/// The source form of a condition; compound operands are parenthesised.
#[must_use]
pub fn cond(condition: &Cond) -> String {
    condition_source(condition, false)
}

fn condition_source(condition: &Cond, symbolic: bool) -> String {
    let operand = |condition: &Cond| match condition {
        Cond::And(_) | Cond::Or(_) | Cond::Not(_) => {
            format!("({})", condition_source(condition, symbolic))
        }
        Cond::Flag(_) | Cond::Ready => condition_source(condition, symbolic),
    };
    let (not, and, or) = if symbolic {
        ("!", "&&", "||")
    } else {
        ("not ", " and ", " or ")
    };
    match condition {
        Cond::Flag(actor) => format!("flag({})", actor.name()),
        Cond::Ready => "ready()".to_owned(),
        Cond::Not(inner) => format!("{not}{}", operand(inner)),
        Cond::And(operands) => join(operands, and, operand),
        Cond::Or(operands) => join(operands, or, operand),
    }
}

fn join(operands: &[Cond], separator: &str, operand: impl Fn(&Cond) -> String) -> String {
    operands
        .iter()
        .map(operand)
        .collect::<Vec<_>>()
        .join(separator)
}
