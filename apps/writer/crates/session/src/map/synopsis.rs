//! Prepared card text separates authored prose from structural annotations.
use recite_writer_model::{PassageKind, ScriptEntry};

pub struct Synopsis {
    pub voice: Voice,
    pub prose: String,
    pub annotations: Vec<String>,
}
/// Who a card's first passage belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Voice {
    /// A line with a speaker, by the id the script stores.
    Speaker(String),
    /// A line with no speaker.
    Unvoiced,
    Reply,
    /// No passage yet.
    Empty,
}
pub fn synopsis(entries: &[ScriptEntry]) -> Synopsis {
    fn scan(
        entries: &[ScriptEntry],
        effects: &mut usize,
        conditions: &mut usize,
        prose: &mut Option<(Voice, String)>,
    ) {
        for entry in entries {
            match entry {
                ScriptEntry::Passage(p) if prose.is_none() => {
                    let speaker = match &p.kind {
                        PassageKind::Dialogue {
                            speaker: Some(speaker),
                        } => Voice::Speaker(speaker.clone()),
                        PassageKind::Dialogue { speaker: None } => Voice::Unvoiced,
                        PassageKind::Choice { .. } => Voice::Reply,
                    };
                    *prose = Some((speaker, p.text.clone()));
                }
                ScriptEntry::Effect(_) => *effects += 1,
                ScriptEntry::Group { entries, .. } => {
                    *conditions += 1;
                    scan(entries, effects, conditions, prose);
                }
                _ => {}
            }
        }
    }
    let (mut effects, mut conditions, mut first) = (0, 0, None);
    scan(entries, &mut effects, &mut conditions, &mut first);
    let (voice, prose) = first.unwrap_or_else(|| (Voice::Empty, "Continue".into()));
    let mut annotations = Vec::new();
    if conditions > 0 {
        annotations.push("◇ Conditional".into());
    }
    if effects > 0 {
        annotations.push(format!(
            "↗ {effects} effect{}",
            if effects == 1 { "" } else { "s" }
        ));
    }
    Synopsis {
        voice,
        prose,
        annotations,
    }
}
