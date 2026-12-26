//! One notification of a hundred changed files: dialogue in a project, and files beside it that no
//! project reads.
use recite_lsp::bench_support::{LspBenchmarkConfig, LspBenchmarkDriver};

const CHANGED: usize = 100;

pub(super) struct Input {
    driver: LspBenchmarkDriver,
    uris: Vec<lsp_types::Uri>,
    rereads: usize,
    _directory: tempfile::TempDir,
}

/// Every changed file is dialogue. A project smaller than the notification names files twice.
pub(super) fn dialogue(files: usize) -> Input {
    prepare(files, 1, |index| {
        (
            format!("shard_{}.recite", index % files),
            format!(":: changed_{index}\n-> END\n"),
        )
    })
}

pub(super) fn unrelated(files: usize) -> Input {
    prepare(files, 0, |index| {
        (format!("sprite_{index}.import"), "[remap]\n".to_owned())
    })
}

fn prepare(files: usize, rereads: usize, changed: impl Fn(usize) -> (String, String)) -> Input {
    let directory = tempfile::tempdir().unwrap_or_else(|error| panic!("workspace: {error}"));
    let write = |name: &str, text: &str| {
        let path = directory.path().join(name);
        std::fs::write(&path, text).unwrap_or_else(|error| panic!("{name}: {error}"));
        path
    };
    for index in 0..files {
        write(
            &format!("shard_{index}.recite"),
            &format!(":: shard_{index}\n-> END\n"),
        );
    }
    let driver =
        LspBenchmarkDriver::new(&LspBenchmarkConfig::new(vec![directory.path().to_owned()]));
    assert_eq!(driver.memory_report().source_files, files);
    let uris = (0..CHANGED)
        .map(|index| {
            let (name, text) = changed(index);
            format!("file://{}", write(&name, &text).display())
                .parse()
                .unwrap_or_else(|error| panic!("URI: {error}"))
        })
        .collect();
    Input {
        driver,
        uris,
        rereads,
        _directory: directory,
    }
}

pub(super) fn change(mut input: Input) -> Input {
    input.driver.watched_files_changed(&input.uris);
    input
}

pub(super) fn validate(
    Input {
        driver, rereads, ..
    }: Input,
) {
    assert_eq!(driver.project_rereads(), rereads);
}
