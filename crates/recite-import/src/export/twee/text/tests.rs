use super::{Unit, comment, link, passage};

/// `$name` stands for a variable.
fn units(text: &str) -> Vec<Unit> {
    let mut parts = text.split("$name");
    let mut units = Vec::new();
    units.extend(parts.next().unwrap_or("").chars().map(Unit::Character));
    for part in parts {
        units.push(Unit::Variable("$name".to_owned()));
        units.extend(part.chars().map(Unit::Character));
    }
    units
}

#[test]
fn ordinary_punctuation_is_left_alone() {
    for text in [
        "It's 5/6 (or so), \"she\" said - no: $5 & up = 3.5!",
        "$name, you're late. (Again.)",
        "50% off; a > b ~ c^2 @home",
    ] {
        assert_eq!(passage(&units(text)), text);
    }
}

#[test]
fn what_a_story_format_reads_as_markup_is_escaped() {
    for (text, written) in [
        ("*a*", "&#42;a&#42;"),
        ("//a", "&#47;&#47;a"),
        ("''a", "&#39;&#39;a"),
        ("<<a>>", "&#60;&#60;a>>"),
        ("[[a]]", "&#91;&#91;a]]"),
        ("(set: a) (a b: c)", "&#40;set: a) (a b: c)"),
        ("$gold &amp;", "&#36;gold &#38;amp;"),
        ("$name's hat", "$name&#39;s hat"),
        ("$name.hat", "$name&#46;hat"),
        ("two $names", "two $name&#115;"),
        ("$name$name $$name", "$name&#8203;$name &#36;$name"),
        ("($name: a)", "&#40;$name: a)"),
        ("- a - b -- c", "&#45; a - b &#45;&#45; c"),
        ("a\n# b\r\n:: c\rd", "a<br>&#35; b<br>&#58;: c<br>d"),
        ("    a", "&#32;   a"),
        ("http://a.b", "http&#58;&#47;&#47;a.b"),
        ("me@a.b www.a.b", "me&#64;a.b www&#46;a.b"),
        ("12. a. 3. b", "12&#46; a. 3. b"),
    ] {
        assert_eq!(passage(&units(text)), written);
    }
}

#[test]
fn a_link_replaces_what_a_story_format_reads_as_syntax() {
    for (text, written) in [
        ("Go [now] -> a <- b | c", "Go (now) → a ← b / c"),
        ("[Lie: 10] No.", "(Lie∶ 10) No."),
        ("(Lie: no.)", "(Lie∶ no.)"),
        ("*Go* to _it_", "∗Go∗ to ＿it＿"),
        ("$name's hat, $gold", "$name’s hat, ＄gold"),
        ("<b> <<a>>", "‹b> ‹‹a>>"),
        ("//a ~~b", "∕∕a ∼∼b"),
        ("($name: a)", "($name∶ a)"),
        ("$$name", "＄$name"),
        ("&amp; C:\\.", "＆amp; C:∖."),
    ] {
        assert_eq!(link(&units(text)), (written.to_owned(), true));
    }
}

#[test]
fn a_link_keeps_ordinary_punctuation() {
    for text in [
        "It's $5, $name - (now), R&D: 1 < 2 > 0",
        "# 1. \"Yes\" and/or ~no",
        "(Lie) Well: no.",
    ] {
        assert_eq!(link(&units(text)), (text.to_owned(), false));
    }
}

#[test]
fn a_link_is_kept_from_being_worked_out() {
    for (text, written) in [
        ("\"No.\"", "\"No.\"\u{200b}"),
        ("5 - 3", "5 - 3\u{200b}"),
        ("$names", "$name\u{200b}s"),
        ("$name", "$name"),
        ("...", "..."),
    ] {
        assert_eq!(link(&units(text)), (written.to_owned(), false));
    }
}

#[test]
fn a_comment_holds_nothing_that_ends_it_or_runs() {
    assert_eq!(
        comment("a --- b <% c %> [[d]]"),
        "<!-- a - - - b < % c %> [ [d]] -->"
    );
}
