#![cfg(test)]

use std::collections::BTreeMap;

use recite_core::po::{NewTranslation, PoDocument, PotDocument, PotEntry, PotReference};

#[test]
fn pot_preserves_unicode_control_escapes_plural_forms_and_reference_bounds() {
    let text = "Café 张伟 \"quote\" \\ \n\r\t\u{7}\u{8}\u{c}\u{b}\0\u{1b}\u{7f}\u{85}";
    let document = PotDocument {
        entries: vec![
            PotEntry {
                context: "ffee6p8".to_owned(),
                source_text: text.to_owned(),
                plural_source_text: None,
                comments: vec!["Café\n张伟\tcontrol\u{7f}".to_owned()],
                reference: Some(PotReference {
                    file: "dialogue/张伟:name\npart\t\u{7f}.recite".to_owned(),
                    line: 0,
                    column: u32::MAX,
                }),
            },
            PotEntry {
                context: "rthh7ab".to_owned(),
                source_text: "One \"café\" {count}".to_owned(),
                plural_source_text: Some("Many \\ cafés\n{count}".to_owned()),
                comments: Vec::new(),
                reference: Some(PotReference {
                    file: "dialogue/plural.recite".to_owned(),
                    line: u32::MAX,
                    column: 0,
                }),
            },
        ],
    };
    let output = document.to_pot_string();
    assert_eq!(
        output,
        concat!(
            "#. Café 张伟 control \n",
            "#: dialogue/张伟_name_part__.recite:0:4294967295\n",
            "msgctxt \"ffee6p8\"\n",
            "msgid \"Café 张伟 \\\"quote\\\" \\\\ \\n\\r\\t\\a\\b\\f\\v\\000\\033\\177\\205\"\n",
            "msgstr \"\"\n\n",
            "#: dialogue/plural.recite:4294967295:0\n",
            "msgctxt \"rthh7ab\"\n",
            "msgid \"One \\\"café\\\" {count}\"\n",
            "msgid_plural \"Many \\\\ cafés\\n{count}\"\n",
            "msgstr[0] \"\"\nmsgstr[1] \"\"\n",
        )
    );
    let parsed = PoDocument::parse(output).expect("locale-neutral POT reparses");
    assert_eq!(parsed.entries()[0].source_text(), text);
    assert_eq!(parsed.entries()[1].source_text(), "One \"café\" {count}");
    assert_eq!(
        parsed.entries()[1].plural_source_text(),
        Some("Many \\ cafés\n{count}")
    );
}

#[test]
fn pot_escapes_context_and_retains_empty_fields() {
    let document = PotDocument {
        entries: vec![PotEntry {
            context: "Élodie \"quoted\"\\\n".to_owned(),
            source_text: String::new(),
            plural_source_text: Some(String::new()),
            comments: Vec::new(),
            reference: None,
        }],
    };
    assert_eq!(
        document.to_pot_string(),
        concat!(
            "msgctxt \"Élodie \\\"quoted\\\"\\\\\\n\"\n",
            "msgid \"\"\nmsgid_plural \"\"\n",
            "msgstr[0] \"\"\nmsgstr[1] \"\"\n",
        )
    );
    assert_eq!(
        PotDocument {
            entries: Vec::new()
        }
        .to_pot_string(),
        ""
    );
}

#[test]
fn a_new_catalogue_marks_translations_of_earlier_text() {
    let entry = |context: &str| PotEntry {
        context: context.to_owned(),
        source_text: "Hello.".to_owned(),
        plural_source_text: None,
        comments: Vec::new(),
        reference: None,
    };
    let document = PotDocument {
        entries: vec![entry("now"), entry("before"), entry("never")],
    };
    let translation = |is_fuzzy| NewTranslation {
        forms: vec!["Salut."],
        is_fuzzy,
    };
    let texts = BTreeMap::from([("now", translation(false)), ("before", translation(true))]);
    let catalogue = document.to_po_string("fr", None, &texts);
    let (_, entries) = catalogue.split_once("\n\n").expect("header");
    assert_eq!(
        entries,
        concat!(
            "msgctxt \"now\"\nmsgid \"Hello.\"\nmsgstr \"Salut.\"\n\n",
            "#, fuzzy\nmsgctxt \"before\"\nmsgid \"Hello.\"\nmsgstr \"Salut.\"\n\n",
            "msgctxt \"never\"\nmsgid \"Hello.\"\nmsgstr \"\"\n",
        )
    );
}
