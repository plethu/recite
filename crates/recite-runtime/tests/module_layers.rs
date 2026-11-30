//! Guards the runtime's top-level module layering.
//!
//! Traversal and session form the engine core and may depend on each other.
//! Every other top-level module sits in one layer: anchors over the core, the
//! save format over anchors, restore over the save format, and resume over
//! restore. A new cycle would make a change to any member ripple through all
//! of them again.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The only strongly connected group of top-level modules allowed.
const ENGINE_CORE: [&str; 2] = ["session", "traversal"];

#[test]
fn top_level_modules_form_layers_around_the_engine_core() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let graph = module_graph(&source);
    assert!(
        graph.contains_key("anchor") && graph.contains_key("session_snapshot"),
        "the module scan found no anchor or save-format edges: {graph:?}"
    );

    let cycles = cycles(&graph);
    let core = ENGINE_CORE.map(str::to_owned).into_iter().collect();
    assert_eq!(cycles, vec![core], "unexpected module cycles in {graph:?}");
}

type Graph = BTreeMap<String, BTreeSet<String>>;

/// Edges from each top-level module to the top-level modules its non-test
/// code names through `crate::` paths, resolving crate-root re-exports.
fn module_graph(source: &Path) -> Graph {
    let lib = read(&source.join("lib.rs"));
    let modules = top_level_modules(&lib);
    let reexports = crate_root_reexports(&lib);
    let mut graph = Graph::new();
    for module in &modules {
        let mut files = Vec::new();
        let file = source.join(format!("{module}.rs"));
        if file.exists() {
            files.push(file);
        }
        collect_files(&source.join(module), &mut files);
        for file in files {
            for name in crate_path_heads(&strip_comments(&read(&file))) {
                let target = if modules.contains(&name) {
                    Some(&name)
                } else {
                    reexports.get(&name)
                };
                if let Some(target) = target.filter(|target| *target != module) {
                    graph
                        .entry(module.clone())
                        .or_default()
                        .insert(target.clone());
                }
            }
        }
    }
    graph
}

fn top_level_modules(lib: &str) -> BTreeSet<String> {
    strip_comments(lib)
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_suffix(';')?;
            let name = line
                .strip_prefix("pub mod ")
                .or(line.strip_prefix("mod "))?;
            Some(name.to_owned())
        })
        .collect()
}

/// Maps each name in `pub use module::{...}` to its module.
fn crate_root_reexports(lib: &str) -> BTreeMap<String, String> {
    let mut reexports = BTreeMap::new();
    let lib = strip_comments(lib);
    let mut rest = lib.as_str();
    while let Some(start) = rest.find("pub use ") {
        rest = &rest[start + "pub use ".len()..];
        let Some((module, items)) = rest.split_once("::{") else {
            continue;
        };
        let Some((items, _)) = items.split_once('}') else {
            continue;
        };
        for item in items
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            reexports.insert(item.to_owned(), module.trim().to_owned());
        }
    }
    reexports
}

/// The first segment after every `crate::`, including each top-level entry
/// of a `crate::{...}` group.
fn crate_path_heads(code: &str) -> Vec<String> {
    let mut heads = Vec::new();
    let mut rest = code;
    while let Some(start) = rest.find("crate::") {
        rest = &rest[start + "crate::".len()..];
        if let Some(group) = rest.strip_prefix('{') {
            let mut depth = 0_usize;
            let mut entry_start = true;
            for (offset, character) in group.char_indices() {
                match character {
                    '{' => depth += 1,
                    '}' if depth == 0 => break,
                    '}' => depth -= 1,
                    ',' if depth == 0 => entry_start = true,
                    _ if entry_start && is_identifier(character) => {
                        heads.push(identifier(&group[offset..]));
                        entry_start = false;
                    }
                    _ => {}
                }
            }
        } else {
            heads.push(identifier(rest));
        }
    }
    heads
}

fn identifier(text: &str) -> String {
    text.chars().take_while(|&c| is_identifier(c)).collect()
}

fn is_identifier(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Drops `//` comments, including doc links, which are not dependencies.
fn strip_comments(code: &str) -> String {
    code.lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Collects non-test Rust files below `directory`.
fn collect_files(directory: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut paths: Vec<_> = entries
        .map(|entry| {
            entry
                .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
                .path()
        })
        .collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if name == "tests" || name == "tests.rs" {
            continue;
        }
        if path.is_dir() {
            collect_files(&path, files);
        } else if name.ends_with(".rs") {
            files.push(path);
        }
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

/// Strongly connected groups with more than one module, in a stable order.
fn cycles(graph: &Graph) -> Vec<BTreeSet<String>> {
    let nodes: BTreeSet<&String> = graph.keys().chain(graph.values().flatten()).collect();
    let reaches = |from: &String| {
        let mut seen = BTreeSet::new();
        let mut stack = vec![from];
        while let Some(node) = stack.pop() {
            for next in graph.get(node).into_iter().flatten() {
                if seen.insert(next) {
                    stack.push(next);
                }
            }
        }
        seen
    };
    let reach: BTreeMap<&String, BTreeSet<&String>> =
        nodes.iter().map(|&node| (node, reaches(node))).collect();
    let mut cycles = BTreeSet::new();
    for &node in &nodes {
        let group: BTreeSet<String> = reach[node]
            .iter()
            .filter(|other| reach[*other].contains(node))
            .map(|other| (*other).clone())
            .collect();
        if group.len() > 1 {
            cycles.insert(group);
        }
    }
    cycles.into_iter().collect()
}
