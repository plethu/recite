//! What Twee needs that the other formats don't.
use recite_core::po::PoDocument;
use recite_import::{
    ExportCatalog, ExportFamily, ExportRequest, ExportSource, ImportFile, ImportRequest,
    ImportStatus, OriginalNames, SourceFamily, export, import,
};

#[test]
fn block_names_are_ones_harlowe_can_link_to() {
    let source = ":: gate_house default\n-> back_road\n\n:: back_road\n> @a\n  Mud.\n";
    let sources = [ExportSource::new("scene.recite", source)];
    let exported =
        export(&ExportRequest::new(ExportFamily::Twee, "scene", &sources)).expect("export");
    let story = &exported.files[0].contents;
    let passages = "\n:: gate-house\n[[→->back-road]]\n\n:: back-road\nMud.\n";
    assert!(story.ends_with(passages), "{story}");
    assert_eq!(exported.items.len(), 3, "{:#?}", exported.items);
}

#[test]
fn a_plural_uses_the_form_for_the_most_counts() {
    let source =
        ":: quay default\n> plural=crates @left\n  {crates} crate.\n  | {crates} crates.\n";
    let catalogue = concat!(
        "msgid \"\"\nmsgstr \"\"\n\"Language: lv\\n\"\n",
        "\"Plural-Forms: nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n != 0 ? 1 : 2);\\n\"\n\n",
        "msgctxt \"left\"\nmsgid \"{crates} crate.\"\nmsgid_plural \"{crates} crates.\"\n",
        "msgstr[0] \"{crates} kaste.\"\nmsgstr[1] \"{crates} kastes.\"\nmsgstr[2] \"Nav {crates} kastu.\"\n",
    );
    let sources = [ExportSource::new("scene.recite", source)];
    let document = PoDocument::parse(catalogue).expect("catalogue");
    let catalogs = [ExportCatalog::new("locales/lv.po", &document)];
    let mut request = ExportRequest::new(ExportFamily::Twee, "scene", &sources);
    request.catalogs = &catalogs;
    let exported = export(&request).expect("export");
    let story = &exported.files[1].contents;
    assert!(story.starts_with(":: StoryTitle\nscene (lv)\n"), "{story}");
    assert!(story.ends_with("\n:: quay\n$crates kastes.\n"), "{story}");
}

#[test]
fn a_twee_story_goes_back_under_its_own_names() {
    let source = concat!(
        ":: Long Counter\nTwo bottles left.\n[[Take one->Walk Out]]\n\n",
        ":: Walk Out\nWise.\n",
    );
    let files = [ImportFile::new("shop.twee", "src/shop.recite", source)];
    let imported = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("import");
    assert_eq!(imported.status, ImportStatus::Complete, "{imported:#?}");
    let originals = OriginalNames::from(&imported);
    let sources = [ExportSource::new(
        &imported.files[0].path,
        &imported.files[0].source,
    )];
    let mut request = ExportRequest::new(ExportFamily::Twee, "shop", &sources);
    request.originals = Some(&originals);
    let exported = export(&request).expect("export");
    assert_eq!(exported.items, []);
    let passages = concat!(
        ":: Long Counter\nTwo bottles left.\n\n[[Take one->Walk Out]]\n\n",
        ":: Walk Out\nWise.\n",
    );
    assert!(
        exported.files[0].contents.ends_with(passages),
        "{}",
        exported.files[0].contents
    );
}

#[test]
fn twee_reports_a_binding_even_when_only_the_singular_uses_it() {
    let source = ":: quay default\n> bind=(count:int=$crates) bind=(name:string=$passenger) @hello\n  Hello, {name}.\n  | Many.\n";
    let sources = [ExportSource::new("quay.recite", source)];
    let report = export(&ExportRequest::new(ExportFamily::Twee, "quay", &sources)).expect("export");
    assert!(
        report.items.iter().any(|item| {
            item.diagnostic.compatibility_message()
                == Some("Twee can't keep the binding of `{name}` to `$passenger`.")
        }),
        "{:#?}",
        report.items
    );
}
