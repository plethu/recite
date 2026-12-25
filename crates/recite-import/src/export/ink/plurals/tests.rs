use recite_core::po::PluralRule;

use super::{pick, source_rule};

fn picked(rule: &str) -> String {
    let rule = PluralRule::parse(rule).expect("rule");
    pick(&rule, "n", &["A", "B", "C"].map(str::to_owned))
}

#[test]
fn a_source_line_has_its_own_text_for_one() {
    let forms = ["A", "B"].map(str::to_owned);
    assert_eq!(pick(&source_rule(), "n", &forms), "{n == 1:A|B}");
}

#[test]
fn a_rule_that_is_a_condition_picks_between_two_texts() {
    assert_eq!(picked("nplurals=2; plural=(n != 1);"), "{n != 1:B|A}");
    assert_eq!(
        picked("nplurals=2; plural=!(n == 1);"),
        "{not (n == 1):B|A}"
    );
    assert_eq!(picked("nplurals=1; plural=0;"), "A");
}

#[test]
fn operands_with_operators_are_bracketed() {
    let polish = "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) \
                  ? 1 : 2);";
    assert_eq!(
        picked(polish),
        "{n == 1:A|{(((n % 10) >= 2) and ((n % 10) <= 4)) and \
         (((n % 100) < 10) or ((n % 100) >= 20)):B|C}}"
    );
}

#[test]
fn a_rule_that_is_a_number_tries_each_text() {
    assert_eq!(
        picked("nplurals=3; plural=n%3;"),
        "{(n % 3) == 0:A|{(n % 3) == 1:B|C}}"
    );
}

#[test]
fn a_conditional_counts_as_the_number_it_picks() {
    assert_eq!(
        picked("nplurals=2; plural=(n==1 ? 2 : 1) - +1;"),
        "{(((((n == 1) != 0) * 2) + (((n == 1) == 0) * 1)) - 1) == 0:A|B}"
    );
    assert_eq!(picked("nplurals=2; plural=+n > 1;"), "{n > 1:B|A}");
}
