use std::error::Error;

use allocation_counter::{AllocationInfo, measure};
use recite_import::{
    Action, ImportFile, ImportRequest, ImportStatus, SourceFamily, TranslationTable, import,
    unconverted_text,
};

const OPTIONS: u64 = 250;
const GROWTH: u64 = 4;

/// Each option needs a block with a free name, and nodes with the same letters need one too.
#[test]
fn a_yarn_import_costs_the_same_for_each_option_and_node() -> Result<(), Box<dyn Error>> {
    assert_grows_evenly(
        SourceFamily::Yarn,
        ImportStatus::Complete,
        &[in_one_group, in_groups, with_similar_titles],
    )
}

/// A knot or choice can count its visits, and any of them can lead to any other.
#[test]
fn an_ink_import_costs_the_same_for_each_choice_and_knot() -> Result<(), Box<dyn Error>> {
    assert_grows_evenly(
        SourceFamily::Ink,
        ImportStatus::Complete,
        &[in_one_weave, in_gathers, with_counted_knots, in_lines],
    )
}

/// Both a consumed once-only choice and a false guard hide the option in Ink.
#[test]
fn reporting_hidden_ink_choices_costs_the_same_per_choice() -> Result<(), Box<dyn Error>> {
    assert_grows_evenly(
        SourceFamily::Ink,
        ImportStatus::Partial,
        &[in_a_loop, in_braces],
    )
}

fn assert_grows_evenly(
    family: SourceFamily,
    expected: ImportStatus,
    scripts: &[fn(u64) -> String],
) -> Result<(), Box<dyn Error>> {
    for script in scripts {
        let small = cost(family, expected, &script(OPTIONS))?;
        let large = cost(family, expected, &script(OPTIONS * GROWTH))?;
        for (small, large, unit) in [
            (small.count_total, large.count_total, "allocations"),
            (small.bytes_total, large.bytes_total, "bytes"),
        ] {
            eprintln!("small={small} large={large} {unit}");
            assert!(
                large * 10 <= small * GROWTH * 11,
                "{GROWTH} times the script took {small} {unit} to {large}"
            );
        }
    }
    Ok(())
}

/// Each line that can't be converted is found among all the others.
#[test]
fn what_an_import_leaves_costs_the_same_for_each_line() -> Result<(), Box<dyn Error>> {
    let in_yarn: fn(u64) -> String = |lines| {
        node(&each(lines, |line| {
            format!("Yes {line}.\n<<once>>\n    No {line}.\n<<endonce>>\n")
        }))
    };
    let in_ink: fn(u64) -> String = |lines| {
        each(lines, |line| {
            format!("Yes {line}.\n{{ once:\n- No {line}.\n}}\n")
        })
    };
    for (family, script) in [(SourceFamily::Yarn, in_yarn), (SourceFamily::Ink, in_ink)] {
        let small = cost_of_unconverted(family, &script(OPTIONS), OPTIONS)?;
        let lines = OPTIONS * GROWTH;
        let large = cost_of_unconverted(family, &script(lines), lines)?;
        eprintln!("small={small} large={large}");
        assert!(
            large * 10 <= small * GROWTH * 11,
            "{GROWTH} times the script took {small} allocations to {large}"
        );
    }
    Ok(())
}

/// Each row is matched with its line and checked against it.
#[test]
fn a_string_table_costs_the_same_for_each_row() -> Result<(), Box<dyn Error>> {
    let small = cost_of_translations(OPTIONS)?;
    let large = cost_of_translations(OPTIONS * GROWTH)?;
    eprintln!("small={small} large={large}");
    assert!(
        large * 10 <= small * GROWTH * 11,
        "{GROWTH} times the rows took {small} allocations to {large}"
    );
    Ok(())
}

fn cost_of_translations(lines: u64) -> Result<u64, Box<dyn Error>> {
    let script = node(&each(lines, |line| {
        format!("Ada: Yes {{$who}}. #line:a{line}\n")
    }));
    let rows = each(lines, |line| format!("line:a{line},Ada: Oui {{0}}.\n"));
    let table = format!("id,text\n{rows}");
    let files = [ImportFile::new("story.yarn", "story.recite", &script)];
    let tables = [TranslationTable::new("fr", "fr.csv", &table)];
    let mut request = ImportRequest::new(SourceFamily::Yarn, &files);
    request.translations = &tables;
    let mut report = None;
    let cost = measure(|| report = Some(import(&request)));
    let report = report.ok_or("the import did not run")??;
    let project = report.project.ok_or("no translations")?;
    let translated = project.catalogs[0].contents.matches("Oui {who}.").count();
    assert_eq!(u64::try_from(translated)?, lines);
    Ok(cost.count_total)
}

fn cost_of_unconverted(
    family: SourceFamily,
    script: &str,
    lines: u64,
) -> Result<u64, Box<dyn Error>> {
    let files = [ImportFile::new("story.yarn", "story.recite", script)];
    let mut left = None;
    let cost = measure(|| {
        left = Some(
            import(&ImportRequest::new(family, &files))
                .and_then(|report| unconverted_text(&report, &files, None)),
        );
    });
    let left = left.ok_or("the import did not run")??;
    assert_eq!(u64::try_from(left.len())?, lines);
    Ok(cost.count_total)
}

fn cost(
    family: SourceFamily,
    expected: ImportStatus,
    script: &str,
) -> Result<AllocationInfo, Box<dyn Error>> {
    let files = [ImportFile::new("story.yarn", "story.recite", script)];
    let mut report = None;
    let cost = measure(|| {
        report = Some(import(&ImportRequest::new(family, &files)));
    });
    let report = report.ok_or("the import did not run")??;
    assert_eq!(report.status, expected);
    if expected == ImportStatus::Partial {
        assert_eq!(report.items.len(), script.matches("Yes ").count());
        assert!(
            report
                .items
                .iter()
                .all(|item| item.action == Action::ConvertedWithLoss)
        );
    }
    assert_eq!(
        report.files[0].source.matches("Yes ").count(),
        script.matches("Yes ").count()
    );
    Ok(cost)
}

fn in_one_group(options: u64) -> String {
    node(&each(options, |option| {
        format!("-> A\n    Yes {option}.\n")
    }))
}

fn in_groups(options: u64) -> String {
    node(&each(options, |option| {
        format!("-> A\n    Yes {option}.\n\n")
    }))
}

fn with_similar_titles(nodes: u64) -> String {
    each(nodes, |node| {
        let marks = (0..10).map(|bit| if node >> bit & 1 == 0 { '!' } else { '?' });
        format!(
            "title: A{}\n---\nYes {node}.\n===\n",
            String::from_iter(marks)
        )
    })
}

fn in_one_weave(choices: u64) -> String {
    each(choices, |choice| format!("* A\n  Yes {choice}.\n")) + "- -> END\n"
}

fn in_gathers(choices: u64) -> String {
    each(choices, |choice| format!("* A\n  Yes {choice}.\n-\n")) + "-> END\n"
}

fn in_a_loop(choices: u64) -> String {
    let choices = each(choices, |choice| format!("* A\n  Yes {choice}.\n"));
    format!("-> a\n=== a\n{choices}+ B\n- -> a\n")
}

fn with_counted_knots(knots: u64) -> String {
    let story = each(knots, |knot| {
        let next = (knot + 1) % knots;
        format!("=== a{knot}\n{{a{knot} > 1: Yes {knot}.}}\n+ A\n- -> a{next}\n")
    });
    format!("-> a0\n{story}")
}

fn in_braces(choices: u64) -> String {
    let choices = each(choices, |choice| {
        format!("{{\n- met:\n  + A\n    Yes {choice}.\n    -> END\n}}\n")
    });
    format!("VAR met = false\n{choices}+ B\n- -> END\n")
}

fn in_lines(lines: u64) -> String {
    each(lines, |line| format!("Yes {line}.\n")) + "-> END\n"
}

fn node(body: &str) -> String {
    format!("title: Start\n---\n{body}===\n")
}

fn each(count: u64, text: impl FnMut(u64) -> String) -> String {
    (0..count).map(text).collect()
}
