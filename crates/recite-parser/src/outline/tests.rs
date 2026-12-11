use super::{OutlineItem, OutlineKind, source_outline};

const SCENE: &str = concat!(
    ":: start default\n", // 1
    "> speaker=innkeeper @greeting\n",
    "  Evening.\n",
    "  ? @stay\n",
    "    Stay the night.\n", // 5
    "    > @agreed\n",
    "      Fine.\n",
    "    -> END\n",
    "  ? @leave\n",
    "    Leave.\n", // 10
    ":if ready()\n",
    "  > @then_line\n",
    "    Then.\n",
    "  # a note inside the branch\n",
    "  -> END\n", // 15
    ":else\n",
    "  > @else_line\n",
    "    Else.\n",
    ":match mood()\n",
    "  :case calm\n", // 20
    "    > @calm\n",
    "      Calm.\n",
    "  :case tense\n",
    "    -> END\n",
    "\n", // 25
    ":: other\n",
    "> @other\n",
    "  Other.\n",
    "\n",
);

/// `kind first-last name` for each item, indented by depth.
fn render(items: &[OutlineItem]) -> Vec<String> {
    fn walk(items: &[OutlineItem], depth: usize, out: &mut Vec<String>) {
        for item in items {
            out.push(format!(
                "{}{:?} {}-{} {}{}",
                "  ".repeat(depth),
                item.kind,
                item.first_line,
                item.last_line,
                item.name,
                item.id
                    .as_deref()
                    .map(|id| format!(" @{id}"))
                    .unwrap_or_default(),
            ));
            walk(&item.children, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(items, 0, &mut out);
    out
}

#[test]
fn blocks_hold_their_lines_choices_and_branches_with_the_lines_they_span() {
    assert_eq!(
        render(&source_outline(SCENE)),
        [
            "Block 1-24 start",
            "  Line 2-10 Evening. @greeting",
            "    Choice 4-8 Stay the night. @stay",
            "      Line 6-7 Fine. @agreed",
            "    Choice 9-10 Leave. @leave",
            "  If 11-15 :if ready()",
            "    Line 12-13 Then. @then_line",
            "  Else 16-18 :else",
            "    Line 17-18 Else. @else_line",
            "  Match 19-24 :match mood()",
            "    Case 20-22 :case calm",
            "      Line 21-22 Calm. @calm",
            "    Case 23-24 :case tense",
            "Block 26-28 other",
            "  Line 27-28 Other. @other",
        ]
    );
}

#[test]
fn every_line_ending_gives_the_same_outline() {
    let lf = render(&source_outline(SCENE));
    assert_eq!(render(&source_outline(&SCENE.replace('\n', "\r\n"))), lf);
    assert_eq!(render(&source_outline(&SCENE.replace('\n', "\r"))), lf);
}

#[test]
fn a_half_typed_document_still_has_an_outline() {
    let outline = source_outline(":: start\n> @a\n  Hello\n  ?\n:: next\n");
    let kinds = outline.iter().map(|item| item.kind).collect::<Vec<_>>();
    assert_eq!(kinds, [OutlineKind::Block, OutlineKind::Block]);
    assert_eq!(outline[0].last_line, 4);
}
