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
    // Known edges prove the scan resolves direct paths and crate-root
    // re-exports; without them an acyclic result could mean a blind scan.
    for (from, to) in [
        ("traversal", "error"),
        ("traversal", "session"),
        ("session", "traversal"),
        ("anchor", "traversal"),
        ("session_snapshot", "anchor"),
        ("session_serialization", "session_snapshot"),
        ("resume", "anchor"),
        ("resume", "session_serialization"),
    ] {
        assert!(
            graph.get(from).is_some_and(|targets| targets.contains(to)),
            "the module scan lost the `{from}` -> `{to}` edge: {graph:?}"
        );
    }

    let cycles = cycles(&graph);
    let core = ENGINE_CORE.map(str::to_owned).into_iter().collect();
    assert_eq!(cycles, vec![core], "unexpected module cycles in {graph:?}");
}

#[test]
fn scanner_resolves_every_crate_root_reexport_form() {
    let lib = concat!(
        "pub(crate) mod alpha;\n",
        "#[cfg(feature = \"x\")]\n",
        "pub mod beta;\n",
        "mod gamma; // mod hidden;\n",
        "pub use alpha::Single;\n",
        "pub use beta::{First, nested::{Second, Third as Renamed}};\n",
        "pub(crate) use gamma::{\n    Multi,\n    Line,\n};\n",
    );
    let modules = top_level_modules(lib);
    assert_eq!(
        modules,
        ["alpha", "beta", "gamma"].map(str::to_owned).into()
    );
    let expected: BTreeMap<String, String> = [
        ("Single", "alpha"),
        ("First", "beta"),
        ("Second", "beta"),
        ("Renamed", "beta"),
        ("Multi", "gamma"),
        ("Line", "gamma"),
    ]
    .map(|(name, module)| (name.to_owned(), module.to_owned()))
    .into();
    assert_eq!(crate_root_reexports(lib, &modules), expected);
    assert_eq!(
        strip_comments("let url = \"https://example\"; // crate::hidden"),
        "let url = \"https://example\"; \n"
    );
}

type Graph = BTreeMap<String, BTreeSet<String>>;

/// Edges from each top-level module to the top-level modules its non-test
/// code names through `crate::` paths, resolving crate-root re-exports.
fn module_graph(source: &Path) -> Graph {
    let lib = read(&source.join("lib.rs"));
    let modules = top_level_modules(&lib);
    let reexports = crate_root_reexports(&lib, &modules);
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
        .split(';')
        .filter_map(|statement| {
            let words: Vec<&str> = statement.split_whitespace().collect();
            let [.., before, "mod", name] = words.as_slice() else {
                return match words.as_slice() {
                    ["mod", name] => Some(identifier(name)),
                    _ => None,
                };
            };
            let visible = *before == "pub" || before.starts_with("pub(") || before.ends_with(']');
            visible.then(|| identifier(name))
        })
        .collect()
}

/// Maps each name a crate-root `use` statement re-exports to its module,
/// in the single, grouped and nested forms. A re-export from anything but
/// a top-level module fails the scan rather than silently dropping edges.
fn crate_root_reexports(lib: &str, modules: &BTreeSet<String>) -> BTreeMap<String, String> {
    let mut reexports = BTreeMap::new();
    for statement in strip_comments(lib).split(';') {
        let Some((_, path)) = statement.split_once("use ") else {
            continue;
        };
        let tokens = tokens(path);
        let Some(module) = tokens.first() else {
            continue;
        };
        assert!(
            modules.contains(module),
            "crate root re-exports from `{module}`, which is not a top-level module"
        );
        for (index, token) in tokens.iter().enumerate().skip(1) {
            let ends_leaf = matches!(
                tokens.get(index + 1).map(String::as_str),
                None | Some("," | "}")
            );
            let renamed = tokens.get(index + 1).map(String::as_str) == Some("as");
            if ends_leaf && is_identifier_token(token) && !renamed {
                reexports.insert(token.clone(), module.clone());
            }
        }
    }
    reexports
}

/// Identifiers and the punctuation that structures a `use` path.
fn tokens(path: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut rest = path.trim_start();
    while let Some(character) = rest.chars().next() {
        if is_identifier(character) {
            let word = identifier(rest);
            rest = &rest[word.len()..];
            tokens.push(word);
        } else {
            if matches!(character, '{' | '}' | ',') {
                tokens.push(character.to_string());
            }
            rest = &rest[character.len_utf8()..];
        }
        rest = rest.trim_start();
    }
    tokens
}

fn is_identifier_token(token: &str) -> bool {
    token.chars().next().is_some_and(is_identifier) && token != "as" && token != "self"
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
/// A `//` inside a string literal is kept.
fn strip_comments(code: &str) -> String {
    let mut stripped = String::with_capacity(code.len());
    for line in code.lines() {
        let mut in_string = false;
        let mut escaped = false;
        let mut previous = None;
        let mut end = line.len();
        for (offset, character) in line.char_indices() {
            match character {
                _ if escaped => escaped = false,
                '\\' if in_string => escaped = true,
                '"' => in_string = !in_string,
                '/' if !in_string && previous == Some('/') => {
                    end = offset - 1;
                    break;
                }
                _ => {}
            }
            previous = Some(character);
        }
        stripped.push_str(&line[..end]);
        stripped.push('\n');
    }
    stripped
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
