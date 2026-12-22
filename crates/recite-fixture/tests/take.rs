//! A finished preview read back as the answers a fixture needs.

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::ScalarValue;
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId};
use recite_fixture::{FixtureDocument, Take};
use recite_runtime::ConditionValue;
use recite_runtime::localisation::InterpolationValues;
use recite_runtime::preview::{
    PreviewCommand, PreviewConditionResult, PreviewEvent, PreviewInputs, PreviewOptions,
    PreviewSession,
};

const DOOR: &str = "\
:: door default

:if open()
  :match mood()
    :case calm
      > bind=(name:string=$guest) @greet
        Come in, {name}.
    :case cross
      > @leave
        Go away.
-> END
";

fn answer(session: &mut PreviewSession<'_>, values: &InterpolationValues, value: ConditionValue) {
    let request = session
        .trace()
        .events()
        .iter()
        .rev()
        .find_map(|event| match event {
            PreviewEvent::ConditionRequested(request) => Some(request.id()),
            _ => None,
        })
        .expect("a condition to answer");
    let command = PreviewCommand::Resolve {
        request_id: request,
        result: PreviewConditionResult::Value(value),
    };
    session.dispatch(
        command,
        PreviewInputs::new().with_interpolation_values(values),
    );
}

#[test]
fn only_the_answers_the_run_went_on_with_are_kept() {
    let report = compile_inputs(
        [CompileInput::new("door.recite", DOOR)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("door.recitec").expect("asset id"),
            SourceMapId::new("door.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail");
    let asset = report.asset.expect("asset").dialogue;
    let mut session = PreviewSession::new(&asset, None, PreviewOptions::new()).expect("session");
    let variant = |name: &str| ConditionValue::EnumVariant(name.to_owned());

    // Without the guest's name the line can't be shown, so this step's answers are asked for again.
    let mut values = InterpolationValues::new();
    session.dispatch(PreviewCommand::Advance, PreviewInputs::new());
    answer(&mut session, &values, ConditionValue::Bool(true));
    answer(&mut session, &values, variant("calm"));
    assert!(matches!(
        session.trace().events().last(),
        Some(PreviewEvent::Error(_))
    ));

    values.insert("guest".to_owned(), ScalarValue::String("Ada".to_owned()));
    session.dispatch(PreviewCommand::Advance, PreviewInputs::new());
    answer(&mut session, &values, ConditionValue::Bool(true));
    // No arm takes this, so only it is asked for again.
    answer(&mut session, &values, variant("sleepy"));
    answer(&mut session, &values, variant("calm"));
    session.dispatch(PreviewCommand::Advance, PreviewInputs::new());
    assert!(matches!(
        session.trace().events().last(),
        Some(PreviewEvent::End { .. })
    ));

    let mut document = FixtureDocument::default();
    document.record(&Take::of_run(session.trace().events()));
    assert_eq!(
        document.to_string(),
        "[conditions]\n\"open()\" = true\n\"mood()\" = { enum = \"calm\" }\n"
    );

    session.dispatch(PreviewCommand::Restart, PreviewInputs::new());
    assert_eq!(Take::of_run(session.trace().events()), Take::default());
}
