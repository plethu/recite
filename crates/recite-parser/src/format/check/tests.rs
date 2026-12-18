use super::Lowered;

fn lowered(source: &str) -> Lowered {
    Lowered::new("check.recite", source)
}

fn kept(source: &str, formatted: &str) -> bool {
    lowered(source).kept_by(&lowered(formatted), source, formatted)
}

fn assert_valid(source: &str) {
    let errors = lowered(source).errors;
    assert!(errors.is_empty(), "{source}: {errors:?}");
}

const FLAT: &str =
    ":: start default\n? @c1\n  Stay here.\n  > @l1\n    Fine.\n? @c2\n  Leave now.\n  -> END\n";

#[test]
fn moving_only_layout_is_kept() {
    let reindented = ":: start default\n? @c1\n\tStay here.\n\t> @l1\n\t\tFine.\n\n? @c2\n    Leave now.\n    -> END\n";
    assert_valid(FLAT);
    assert_valid(reindented);
    assert!(kept(FLAT, reindented));
}

#[test]
fn the_same_characters_nested_differently_are_refused() {
    let nested = ":: start default\n? @c1\n  Stay here.\n  > @l1\n    Fine.\n  ? @c2\n    Leave now.\n    -> END\n";
    assert_valid(FLAT);
    assert_valid(nested);
    assert!(!kept(FLAT, nested));
    assert!(!kept(nested, FLAT));
}

#[test]
fn output_with_errors_is_refused() {
    let broken = ":: start default\n? @c1\n  Stay here.\n  > @l1\n    Fine.\n ? @c2\n  Leave now.\n  -> END\n";
    let codes = lowered(broken)
        .errors
        .iter()
        .map(|error| error.code.as_str().to_owned())
        .collect::<Vec<_>>();
    assert!(
        codes.iter().any(|code| code == "RECITE_PARSE007"),
        "{codes:?}"
    );
    assert!(!kept(FLAT, broken));
}
