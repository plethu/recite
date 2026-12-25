use std::error::Error;

use allocation_counter::measure;
use recite_import::{
    ImportFile, ImportRequest, ImportStatus, SourceFamily, import, unconverted_text,
};

const OPTIONS: u64 = 250;
const GROWTH: u64 = 4;

/// Each option needs a block with a free name, and nodes with the same letters need one too.
#[test]
fn a_yarn_import_costs_the_same_for_each_option_and_node() -> Result<(), Box<dyn Error>> {
    for script in [in_one_group, in_groups, with_similar_titles] {
        let small = cost(&script(OPTIONS))?;
        let large = cost(&script(OPTIONS * GROWTH))?;
        eprintln!("small={small} large={large}");
        assert!(
            large * 10 <= small * GROWTH * 11,
            "{GROWTH} times the script took {small} allocations to {large}"
        );
    }
    Ok(())
}

/// Each line that can't be converted is found among all the others.
#[test]
fn what_an_import_leaves_costs_the_same_for_each_line() -> Result<(), Box<dyn Error>> {
    let small = cost_of_unconverted(OPTIONS)?;
    let large = cost_of_unconverted(OPTIONS * GROWTH)?;
    eprintln!("small={small} large={large}");
    assert!(
        large * 10 <= small * GROWTH * 11,
        "{GROWTH} times the script took {small} allocations to {large}"
    );
    Ok(())
}

fn cost_of_unconverted(lines: u64) -> Result<u64, Box<dyn Error>> {
    let script = node(&each(lines, |line| {
        format!("Yes {line}.\n<<once>>\n    No {line}.\n<<endonce>>\n")
    }));
    let files = [ImportFile::new("story.yarn", "story.recite", &script)];
    let mut left = None;
    let cost = measure(|| {
        left = Some(
            import(&ImportRequest::new(SourceFamily::Yarn, &files))
                .and_then(|report| unconverted_text(&report, &files, None)),
        );
    });
    let left = left.ok_or("the import did not run")??;
    assert_eq!(u64::try_from(left.len())?, lines);
    Ok(cost.count_total)
}

fn cost(script: &str) -> Result<u64, Box<dyn Error>> {
    let files = [ImportFile::new("story.yarn", "story.recite", script)];
    let mut report = None;
    let cost = measure(|| {
        report = Some(import(&ImportRequest::new(SourceFamily::Yarn, &files)));
    });
    let report = report.ok_or("the import did not run")??;
    assert_eq!(report.status, ImportStatus::Complete);
    assert_eq!(
        report.files[0].source.matches("Yes ").count(),
        script.matches("Yes ").count()
    );
    Ok(cost.count_total)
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

fn node(body: &str) -> String {
    format!("title: Start\n---\n{body}===\n")
}

fn each(count: u64, text: impl FnMut(u64) -> String) -> String {
    (0..count).map(text).collect()
}
