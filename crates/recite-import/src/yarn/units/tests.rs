use super::*;
use crate::export::yarn_lock;

/// The hashes are of the text that Yarn Spinner's compiler has for each line. A difference would
/// make every translation look out of date.
#[test]
fn text_is_as_yarn_puts_it_in_a_table() {
    for (source, text, lock) in [
        ("Ada: Hello, {$name}.", "Ada: Hello, {0}.", "c032d745"),
        (
            r"Escapes \{b\} \[c\] \# \\ \/ \< end",
            r"Escapes {b} \[c\] # \ / < end",
            "5e2a0c40",
        ),
        (
            r#"[plural value={$n} one="One loaf" other="% loaves"/] left."#,
            r#"[plural value={0} one="One loaf" other="% loaves"/] left."#,
            "97307b00",
        ),
        (
            r#"Two {$n} and { $n + 1 } and {"}"} and {$n}"#,
            "Two {0} and {1} and {2} and {3}",
            "f6d74471",
        ),
        (
            r"[wave]a[/wave] 50% \: x",
            r"[wave]a[/wave] 50% \: x",
            "2cece206",
        ),
    ] {
        let table = in_table(source);
        assert_eq!(table, text);
        assert_eq!(yarn_lock(&table), lock, "{text}");
    }
}
