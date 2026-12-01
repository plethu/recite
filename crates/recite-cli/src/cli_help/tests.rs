use super::grouped_command;
use unicode_width::UnicodeWidthStr;

#[test]
fn grouped_help_wraps_descriptions_with_continuation_indentation() {
    let about = "Inspect the schema produced by a provider and report its structured metadata.";
    for columns in [58, 80, 100] {
        let text = grouped_command("schema inspect", about, 31, columns);
        assert!(text.lines().all(|line| line.width() <= columns));
        assert!(text.lines().skip(1).all(|line| line.starts_with("    ")));
        assert!(
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .ends_with(about)
        );
    }
}

#[test]
fn every_command_is_one_word() {
    fn walk(command: &clap::Command, path: &str) {
        for sub in command.get_subcommands() {
            let name = sub.get_name();
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase()),
                "`{path} {name}` should be one word; express variants as options"
            );
            walk(sub, &format!("{path} {name}"));
        }
    }
    walk(
        &<crate::args::Cli as clap::CommandFactory>::command(),
        "recite",
    );
}
