//! Placeholders, plural lines and the translations that must keep them.

use super::DiagnosticExplanation;
use crate::DiagnosticCategory;

pub(super) const EXPLANATIONS: &[DiagnosticExplanation] = &[
    DiagnosticExplanation::new(
        "RECITE_VALIDATE042",
        DiagnosticCategory::Validation,
        "A PO translation does not preserve the source placeholders.",
        &["A translated value is missing a named interpolation or introduces an extra one."],
        &["Keep the same placeholder names in the corresponding PO translation."],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE043",
        DiagnosticCategory::Validation,
        "A PO plural record has invalid translation arms.",
        &["Plural arms are missing, out of order, duplicated, or inconsistent with the header."],
        &["Provide contiguous `msgstr[N]` arms matching the locale's declared plural count."],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE044",
        DiagnosticCategory::Validation,
        "A PO header is malformed.",
        &[
            "A header line is missing its key/value separator, is duplicated, or has invalid plural metadata.",
        ],
        &["Correct the header while retaining the rest of the catalogue source."],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE045",
        DiagnosticCategory::Validation,
        "A placeholder has no source for its value, or the text's braces are malformed.",
        &[
            "A placeholder names an input the schema doesn't declare.",
            "On a line with `bind=`, a placeholder has no binding, or a binding is unused or declared twice.",
            "The text contains invalid brace syntax.",
        ],
        &[
            "Declare the input under `[inputs]` in the schema, or correct the placeholder's name.",
            "On a line with `bind=`, give each placeholder exactly one binding and remove unused ones.",
            "Escape braces meant as text.",
        ],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE046",
        DiagnosticCategory::Validation,
        "A plural dialogue line does not meet the source shape required for plural selection.",
        &[
            "The plural source forms do not have the required two-form body shape.",
            "The singular or plural form contains a newline instead of exactly one body line.",
            "A plural line has no `plural=`.",
            "A line with `bind=` binds no `count`, or binds it as something other than an int.",
            "The schema declares the plural input as something other than an int.",
            "`plural=` is on a line with no `|` form.",
            "A plural line reads `{count}` while its `plural=` names a different input.",
        ],
        &[
            "Provide exactly one singular body line and one immediately following `|` continuation.",
            "Keep the singular and plural forms to one body line each.",
            "Name the count with `plural=`, and declare that input as an int in the schema.",
            "On a line with `bind=`, bind the count with `bind=(count:int=$value)`.",
            "Remove `plural=` from a line with one form.",
            "Write the plural input's own name in the placeholder.",
        ],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE047",
        DiagnosticCategory::Validation,
        "A PO translation changes an inline markup tag's attributes.",
        &["Translated markup must preserve the attributes authored in the source value."],
        &["Keep each translated tag's attributes identical to its source tag."],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE048",
        DiagnosticCategory::Validation,
        "A PO translation introduces an inline markup tag that is absent from the source value.",
        &["Translated markup may not add tag occurrences that the source value did not author."],
        &[
            "Remove the introduced tag or add the tag to the source value before extracting translations.",
        ],
    ),
    DiagnosticExplanation::new(
        "RECITE_VALIDATE049",
        DiagnosticCategory::Validation,
        "A PO translation omits an inline markup tag required by the source value.",
        &[
            "Translated markup must preserve every source tag occurrence, even when prose is reordered.",
        ],
        &["Restore the missing tag occurrence in the translated value."],
    ),
];
