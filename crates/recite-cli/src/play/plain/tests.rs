use super::*;
use crate::play::preview::run_preview;
use std::io::{self, Cursor, Read};

use recite_compiler::compile::{CompileInput, compile_inputs};

use crate::fs::compile_options;

fn asset(source: &str) -> CompiledDialogue {
    let report = compile_inputs(
        vec![CompileInput::new("test.recite", source)],
        compile_options("test.recitec", None).expect("options"),
    )
    .expect("compiles");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

fn choice_branch_asset() -> CompiledDialogue {
    asset(concat!(
        ":: start default\n",
        "> @d94mpnm\n",
        "  Welcome.\n",
        "  ? @h01fyzq\n",
        "    Help.\n",
        "    -> help\n",
        ":: help\n",
        ":if trusts(player)\n",
        "  > @znzk9h1\n",
        "    Helped.\n",
        "-> END\n",
    ))
}

fn run_plain(asset: &CompiledDialogue, input: &str) -> Result<String, CliError> {
    let mut input = input.as_bytes();
    let mut output = Vec::new();
    let messages = Messages::load(&crate::i18n::UiLocale::default()).expect("messages");
    let mut ui = PlainPlayUi::new(
        &mut input,
        &mut output,
        &messages,
        asset,
        PlainTerminal::default(),
    );
    run_preview(asset, "start", None, &mut ui)?;
    Ok(String::from_utf8(output).expect("utf8"))
}

#[test]
fn plain_play_selects_choice_by_index_answers_condition_and_acknowledges_blocking_effect() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @c5msqqx\n",
        "  Welcome.\n",
        "  ? requires=(trusts(player)) @vhfgkr9\n",
        "    Help.\n",
        "    -> help\n",
        "  ? @ke33y54\n",
        "    Leave.\n",
        "    -> END\n",
        ":: help\n",
        "! blocking grant_item(map)\n",
        "> @mr71a02\n",
        "  Helped.\n",
        "! deferred finish(help)\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "y\n1\nack\n").expect("play succeeds");

    assert!(output.contains("condition  trusts(player)  true"));
    assert!(output.contains("choose     vhfgkr9"));
    assert!(output.contains("effect     grant_item(map)  blocking"));
    assert!(output.contains("Enter to acknowledge >"));
    assert!(output.contains("Helped.  mr71a02"));
    assert!(output.contains("deferred   finish(help)"));
}

#[test]
fn plain_play_says_a_wildcard_arm_takes_other_variants() {
    let asset = asset(concat!(
        ":: start default\n",
        ":match relationship(operator, lacuna)\n",
        "  :case active\n",
        "    > @b4nx7qe\n",
        "      Active.\n",
        "  :case _\n",
        "    > @g8rw3mt\n",
        "      Anything else.\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "inactive\n").expect("play succeeds");

    assert!(output.contains("relationship(operator, lacuna)  [active/…] >"));
    assert!(output.contains("Anything else.  g8rw3mt"));
}

#[test]
fn plain_play_asks_for_any_variant_when_only_a_wildcard_matches() {
    let asset = asset(concat!(
        ":: start default\n",
        ":match relationship(operator, lacuna)\n",
        "  :case _\n",
        "    > @v5ck2pr\n",
        "      Any.\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "trusted\n").expect("play succeeds");

    assert!(output.contains("relationship(operator, lacuna)  [enum variant] >"));
    assert!(output.contains("Any.  v5ck2pr"));
}

#[test]
fn plain_play_asks_again_when_an_enum_answer_has_no_arm() {
    let asset = asset(concat!(
        ":: start default\n",
        ":match relationship(operator, lacuna)\n",
        "  :case cold\n",
        "    > @hx3mz7q\n",
        "      Cold.\n",
        "  :case trusted\n",
        "    > @p2kd8wn\n",
        "      Trusted.\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "1\ntrusted\n").expect("play succeeds");

    assert!(output.contains("relationship(operator, lacuna)  [cold/trusted] >"));
    assert!(output.contains("`1` is not handled here; enter one of cold, trusted"));
    assert!(output.contains("condition  relationship(operator, lacuna)  trusted"));
    assert!(output.contains("Trusted.  p2kd8wn"));
}

#[test]
fn plain_play_selects_choice_by_id() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @bwhjpcf\n",
        "  Welcome.\n",
        "  ? @zf9v6at\n",
        "    Help.\n",
        "    -> help\n",
        "  ? @bqtcyhd\n",
        "    Leave.\n",
        "    -> END\n",
        ":: help\n",
        "> @z663db9\n",
        "  Helped.\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "zf9v6at\n").expect("play succeeds");

    assert!(output.contains("choose     zf9v6at"));
    assert!(output.contains("Helped.  z663db9"));
}

#[test]
fn plain_play_can_select_numeric_choice_id() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @ppppxf8\n",
        "  Welcome.\n",
        "  ? @skip\n",
        "    Skip.\n",
        "    -> skip\n",
        "  ? @numeric_choice\n",
        "    Numeric.\n",
        "    -> numeric\n",
        ":: skip\n",
        "> @skipped\n",
        "  Skipped.\n",
        "-> END\n",
        ":: numeric\n",
        "> @numeric_line\n",
        "  Numeric ID selected.\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "2\n").expect("play succeeds");

    assert!(output.contains("choose     numeric_choice"));
    assert!(output.contains("Numeric ID selected.  numeric_line"));
    assert!(!output.contains("choose     skip"));
}

#[test]
fn plain_play_reprompts_after_invalid_choice_and_condition_input() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @ae17x7j\n",
        "  Welcome.\n",
        "  ? requires=(trusts(player)) @e553mvb\n",
        "    Help.\n",
        "    -> END\n",
    ));

    let output = run_plain(&asset, "maybe\ny\n\nbad id\n99\n1\n").expect("play succeeds");

    assert!(output.contains("invalid input: enter y or n"));
    assert!(output.contains("invalid input: choice selection cannot be empty"));
    assert!(output.contains("invalid input: choice ID `bad id` is not available here"));
    assert!(output.contains("invalid input: choice index 99 is out of range"));
    assert!(output.contains("choose     e553mvb"));
}

#[test]
fn plain_play_reprompts_for_unavailable_choice_without_recording_selection() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @j9bkg1b\n",
        "  Welcome.\n",
        "  ? requires=(trusts(player)) @pwmkh0r\n",
        "    Help.\n",
        "    -> help\n",
        "  ? @syp5q7k\n",
        "    Leave.\n",
        "    -> leave\n",
        ":: help\n",
        "> @mzq4fed\n",
        "  Helped.\n",
        "-> END\n",
        ":: leave\n",
        "> @left\n",
        "  Left.\n",
        "-> END\n",
    ));

    let output = run_plain(&asset, "n\n1\nsyp5q7k\n").expect("play succeeds");

    assert!(output.contains("condition  trusts(player)  false"));
    assert!(output.contains("invalid input: choice `pwmkh0r` is unavailable"));
    assert!(!output.contains("choose     pwmkh0r"));
    assert!(output.contains("choose     syp5q7k"));
    assert!(output.contains("Left.  left"));
}

#[test]
fn plain_play_reports_eof() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @vx31qts\n",
        "  Welcome.\n",
        "  ? @h3wdq60\n",
        "    Help.\n",
        "    -> END\n",
    ));

    let error = run_plain(&asset, "").expect_err("eof fails");

    assert!(error.to_string().contains("reached EOF"));
}

#[test]
fn plain_play_reports_condition_prompt_eof_as_cli_error() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @vshy8te\n",
        "  Welcome.\n",
        "  ? requires=(trusts(player)) @kgb11f4\n",
        "    Help.\n",
        "    -> END\n",
    ));

    let error = run_plain(&asset, "").expect_err("eof fails");

    assert!(matches!(
        error,
        CliError::PlayEof {
            field: "condition value"
        }
    ));
}

#[test]
fn plain_preview_preserves_typed_event_order_for_condition_and_choice() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @ffee6p8\n",
        "  Welcome.\n",
        "  ? requires=(trusts(player)) @rthh7ab\n",
        "    Continue.\n",
        "    -> END\n",
    ));
    let output = run_plain(&asset, "y\n1\n").expect("play succeeds");
    let condition = output
        .find("condition  trusts(player)  true")
        .expect("condition");
    let prompt = output.find("Welcome.  ffee6p8").expect("prompt");
    let selected = output.find("choose     rthh7ab").expect("selection");
    let end = output.find("end").expect("end");
    assert!(condition < prompt && prompt < selected && selected < end);
}

fn run_plain_capture(asset: &CompiledDialogue, input: &str) -> (Result<(), CliError>, String) {
    let mut input = input.as_bytes();
    let mut output = Vec::new();
    let messages = Messages::load(&crate::i18n::UiLocale::default()).expect("messages");
    let mut ui = PlainPlayUi::new(
        &mut input,
        &mut output,
        &messages,
        asset,
        PlainTerminal::default(),
    );
    let result = run_preview(asset, "start", None, &mut ui);
    (result, String::from_utf8(output).expect("utf8"))
}

struct ErrorAfterInput {
    input: Cursor<Vec<u8>>,
    failed: bool,
}

impl ErrorAfterInput {
    fn new(input: &str) -> Self {
        Self {
            input: Cursor::new(input.as_bytes().to_vec()),
            failed: false,
        }
    }
}

impl Read for ErrorAfterInput {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.input.read(buffer)?;
        if read == 0 && !self.failed {
            self.failed = true;
            return Err(io::Error::other("input failed"));
        }
        Ok(read)
    }
}

#[test]
fn plain_play_reports_post_choice_condition_eof_as_cli_error() {
    let asset = choice_branch_asset();

    let (result, output) = run_plain_capture(&asset, "h01fyzq\n");
    let error = result.expect_err("eof fails");

    assert!(matches!(
        error,
        CliError::PlayEof {
            field: "condition value"
        }
    ));
    assert_eq!(output.matches("choose     h01fyzq").count(), 1);
    assert!(
        output.find("choose     h01fyzq").expect("accepted choice")
            < output
                .find("condition  trusts(player)")
                .expect("condition prompt")
    );
}

#[test]
fn plain_play_reports_post_choice_condition_io_without_duplicate_selection() {
    let asset = choice_branch_asset();
    let mut input = ErrorAfterInput::new("h01fyzq\n");
    let mut output = Vec::new();
    let messages = Messages::load(&crate::i18n::UiLocale::default()).expect("messages");
    let mut ui = PlainPlayUi::new(
        &mut input,
        &mut output,
        &messages,
        &asset,
        PlainTerminal::default(),
    );
    let result = run_preview(&asset, "start", None, &mut ui);
    let output = String::from_utf8(output).expect("utf8");

    assert!(matches!(result, Err(CliError::Io(_))));
    assert_eq!(output.matches("choose     h01fyzq").count(), 1);
    assert!(
        output.find("choose     h01fyzq").expect("accepted choice")
            < output
                .find("condition  trusts(player)")
                .expect("condition prompt")
    );
}

#[test]
fn plain_preview_presents_choice_before_followup_condition() {
    let asset = choice_branch_asset();

    let (result, output) = run_plain_capture(&asset, "1\ny\n");
    result.expect("play succeeds");
    let selected = output.find("choose     h01fyzq").expect("selected choice");
    let condition = output
        .rfind("condition  trusts(player)  true")
        .expect("follow-up condition result");
    assert_eq!(output.matches("choose     h01fyzq").count(), 1);
    assert!(selected < condition);
}

#[test]
fn plain_play_on_a_terminal_leaves_answers_to_the_echo_and_groups_a_speech() {
    let asset = asset(concat!(
        ":: start default speaker=lacuna\n",
        "> @first\n",
        "  Listen.\n",
        "> @second\n",
        "  Again.\n",
        "> @ask\n",
        "  Well?\n",
        "  ? requires=(trusts(player)) @go\n",
        "    Go.\n",
        "    -> END\n",
    ));
    let mut input = "y\n1\n".as_bytes();
    let mut output = Vec::new();
    let messages = Messages::load(&crate::i18n::UiLocale::default()).expect("messages");
    let terminal = PlainTerminal {
        echoes_input: true,
        ..PlainTerminal::default()
    };
    let mut ui = PlainPlayUi::new(&mut input, &mut output, &messages, &asset, terminal);
    run_preview(&asset, "start", None, &mut ui).expect("play succeeds");
    let output = String::from_utf8(output).expect("utf8");

    assert!(output.contains("LACUNA     Listen.  first"), "{output}");
    assert!(output.contains("           Again.  second"), "{output}");
    assert!(
        output.contains("condition  trusts(player)  [y/n] > "),
        "{output}"
    );
    assert!(!output.contains("trusts(player)  true"), "{output}");
    assert!(!output.contains("choose     go"), "{output}");
}

fn run_typed(asset: &CompiledDialogue, input: &str) -> String {
    let mut input = input.as_bytes();
    let mut output = Vec::new();
    let messages = Messages::load(&crate::i18n::UiLocale::default()).expect("messages");
    let terminal = PlainTerminal {
        offers_restart: true,
        ..PlainTerminal::default()
    };
    let mut ui = PlainPlayUi::new(&mut input, &mut output, &messages, asset, terminal);
    run_preview(asset, "start", None, &mut ui).expect("play succeeds");
    String::from_utf8(output).expect("utf8")
}

#[test]
fn typed_play_restarts_from_the_start_block_with_r() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @d94mpnm\n",
        "  Welcome.\n",
        "  ? @h01fyzq\n",
        "    Stay.\n",
        "    -> END\n",
        "  ? @ke33y54\n",
        "    Leave.\n",
        "    -> END\n",
    ));
    // Take the first branch, restart, take the second, then press Enter to quit.
    let output = run_typed(&asset, "1\nr\n2\n\n");
    assert_eq!(output.matches("Welcome.").count(), 2, "{output}");
    assert!(output.contains("choose     h01fyzq"), "{output}");
    assert!(output.contains("choose     ke33y54"), "{output}");
    assert_eq!(
        output
            .matches("r to play again, Enter or q to quit")
            .count(),
        2,
        "{output}"
    );

    // An unknown answer asks again, and the end of input quits.
    let output = run_typed(&asset, "1\nx\n");
    assert!(output.contains("type r to play again"), "{output}");
    assert_eq!(output.matches("Welcome.").count(), 1, "{output}");
}

#[test]
fn piped_play_ends_at_end_without_asking() {
    let output = run_plain(&choice_branch_asset(), "1\nn\n").expect("play succeeds");
    assert!(!output.contains("play again"), "{output}");
}
