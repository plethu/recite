use recite_core::po::{PoDocument, PoSourceReplacement};

fn apply(source: &str, replacements: &[PoSourceReplacement]) -> String {
    let mut text = source.to_owned();
    for replacement in replacements.iter().rev() {
        text.replace_range(replacement.range(), replacement.text());
    }
    text
}

#[test]
fn renames_active_variant_obsolete_and_previous_contexts() -> Result<(), Box<dyn std::error::Error>>
{
    for ending in ["\n", "\r\n"] {
        let source = concat!(
            "msgid \"\"\nmsgstr \"Language: fr\\n\"\n\n",
            "msgctxt \"old_id\"\nmsgid \"Hello\"\nmsgstr \"Salut\"\n\n",
            "msgctxt \"\"\n\"old_id&formal\"\nmsgid \"Hello\"\nmsgstr \"Bonjour\"\n\n",
            "#, fuzzy\n#| msgctxt \"old_id&casual\"\n#| msgid \"Hi\"\nmsgctxt \"old_id&casual\"\nmsgid \"Hello\"\nmsgstr \"Coucou\"\n\n",
            "#~ msgctxt \"old_id&archaic\"\n#~ msgid \"Hello\"\n#~ msgstr \"Salutations\"\n\n",
            "msgctxt \"old_id_2\"\nmsgid \"Other\"\nmsgstr \"Autre\"\n\n",
            "msgctxt \"dialogue_speaker:old_id\"\nmsgid \"Old\"\nmsgstr \"Vieux\"\n",
        )
        .replace('\n', ending);
        let document = PoDocument::parse(&source)?;
        assert!(document.has_context_key("old_id"));
        assert!(!document.has_context_key("new_id"));

        let plan = document.plan_context_rename("old_id", "new_id")?;
        assert_eq!(plan.len(), 5);
        let renamed = PoDocument::parse(apply(&source, &plan))?;
        let contexts = renamed
            .entries()
            .iter()
            .filter_map(|entry| entry.context())
            .collect::<Vec<_>>();
        assert_eq!(
            contexts,
            [
                "new_id",
                "new_id&formal",
                "new_id&casual",
                "new_id&archaic",
                "old_id_2",
                "dialogue_speaker:old_id",
            ]
        );
        assert!(renamed.source().contains(&format!(
            "#| msgctxt \"new_id&casual\"{ending}#| msgid \"Hi\""
        )));
        assert!(
            renamed
                .source()
                .contains(&format!("msgctxt \"\"{ending}\"new_id&formal\""))
        );
        assert!(!renamed.has_context_key("old_id"));
        // Untouched records keep their exact bytes.
        assert!(renamed.source().contains(&format!(
            "msgctxt \"old_id_2\"{ending}msgid \"Other\"{ending}msgstr \"Autre\""
        )));
    }
    Ok(())
}

#[test]
fn unused_ids_plan_nothing() -> Result<(), Box<dyn std::error::Error>> {
    let document = PoDocument::parse("msgctxt \"kept\"\nmsgid \"A\"\nmsgstr \"B\"\n")?;
    assert_eq!(document.plan_context_rename("absent", "new_id")?, []);
    Ok(())
}

#[test]
fn renames_placeholders_in_every_field_of_entries_keyed_on_one_id()
-> Result<(), Box<dyn std::error::Error>> {
    let source = concat!(
        "msgid \"\"\nmsgstr \"Language: fr\\nPlural-Forms: nplurals=2; plural=(n > 1);\\n\"\n\n",
        "#, fuzzy\n#| msgid \"Hi {name}\"\nmsgctxt \"greet\"\nmsgid \"Hello {name}\"\nmsgstr \"Salut {name} \\\\{name\\\\}\"\n\n",
        "msgctxt \"letters\"\nmsgid \"One letter\"\nmsgid_plural \"{count} letters\"\nmsgstr[0] \"Une lettre\"\nmsgstr[1] \"{count} lettres\"\n\n",
        "#~ msgctxt \"greet&old\"\n#~ msgid \"Bye {name}\"\n#~ msgstr \"Adieu {name}\"\n\n",
        "msgctxt \"other\"\nmsgid \"Hello {name}\"\nmsgstr \"Salut {name}\"\n",
    );
    let document = PoDocument::parse(source)?;
    let renames = |from: &str, to: &str| [(from.to_owned(), to.to_owned())].into_iter().collect();

    let plan = document.plan_placeholder_rename("greet", &renames("name", "player"))?;
    let renamed = apply(source, &plan);
    assert!(renamed.contains(
        "#| msgid \"Hi {player}\"\nmsgctxt \"greet\"\nmsgid \"Hello {player}\"\nmsgstr \"Salut {player} \\\\{name\\\\}\""
    ));
    assert!(renamed.contains("#~ msgid \"Bye {player}\"\n#~ msgstr \"Adieu {player}\""));
    assert!(renamed.contains("msgctxt \"other\"\nmsgid \"Hello {name}\"\nmsgstr \"Salut {name}\""));

    let plan = document.plan_placeholder_rename("letters", &renames("count", "letters_left"))?;
    assert!(apply(source, &plan).contains(
        "msgid_plural \"{letters_left} letters\"\nmsgstr[0] \"Une lettre\"\nmsgstr[1] \"{letters_left} lettres\""
    ));
    assert_eq!(
        document.plan_placeholder_rename("letters", &renames("name", "player"))?,
        []
    );
    Ok(())
}

#[test]
fn a_fuzzy_match_across_contexts_renames_only_the_fields_of_the_line_they_came_from()
-> Result<(), Box<dyn std::error::Error>> {
    let source = concat!(
        "#, fuzzy
#| msgctxt \"greet\"
#| msgid \"Hi {name}\"
",
        "msgctxt \"farewell\"
msgid \"Bye {name}\"
msgstr \"Salut {name}\"
",
    );
    let document = PoDocument::parse(source)?;
    let renames = [("name".to_owned(), "player".to_owned())]
        .into_iter()
        .collect();

    let greet = apply(
        source,
        &document.plan_placeholder_rename("greet", &renames)?,
    );
    assert_eq!(greet, source.replace("Hi {name}", "Hi {player}"));
    let farewell = apply(
        source,
        &document.plan_placeholder_rename("farewell", &renames)?,
    );
    assert_eq!(
        farewell,
        source
            .replace("Bye {name}", "Bye {player}")
            .replace("Salut {name}", "Salut {player}")
    );
    Ok(())
}
