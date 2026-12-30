use super::*;
use crate::presentation::print::section_heading;
use crate::presentation::space;
use crate::presentation::tokens::size;
use crate::presentation::{Type, Typeset};
pub fn panel(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    let scale = writer.ui_scale();
    let panel = &writer.workspaces.declarations.source;
    if !panel.repair_open {
        return None;
    }
    let blocked = writer.declaration_action_blocked();
    Some(
        xilem::views::sized_box(
            flex_col((
                section_heading(scale, "Declaration draft repair"),
                paragraph(
                    scale,
                    "Export a separate TOML file for your editor, then import the \
                     repaired draft. The saved source stays unchanged until Save \
                     and generate.",
                    size::MEASURE,
                ),
                text_button(scale, "Export declaration draft", |writer: &mut Writer| {
                    writer.declaration_action(DeclarationAction::ExportDraft)
                })
                .disabled(blocked),
                panel.artifact.as_ref().map(|path| {
                    paragraph(
                        scale,
                        format!("Editable draft: {}", path.display()),
                        size::MEASURE,
                    )
                }),
                panel
                    .artifact
                    .as_ref()
                    .filter(|_| !matches!(panel.validation, Validation::Invalid(_)))
                    .map(|_| {
                        text_button(
                            scale,
                            "Open exported declaration draft in editor",
                            Writer::open_declaration_draft,
                        )
                        .disabled(blocked || writer.external.busy())
                    }),
                label(scale, "Repaired declaration draft path"),
                text_input(panel.import.clone(), |writer: &mut Writer, path| {
                    writer.workspaces.declarations.source.import = path
                })
                .placeholder("Path to the repaired TOML artifact")
                .typeset(Type::Body, scale)
                .disabled(blocked)
                .prop(AccessibleLabel::new("Repaired declaration draft path")),
                text_button(
                    scale,
                    "Import repaired declaration draft",
                    Writer::import_declaration_draft,
                )
                .disabled(blocked || panel.import.trim().is_empty()),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::SIBLINGS.px()),
        )
        .padding(space::KINDS.px())
        .background_color(writer.palette.surface),
    )
}
