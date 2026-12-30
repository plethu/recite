//! Which examples an unsupported passage needs in the generated guide.
use std::fs;

use tempfile::TempDir;

use super::import_file;

#[test]
fn guidance_comes_from_unsupported_constructs_instead_of_passage_fragments() {
    for (file, script, example, misleading) in [
        (
            "shop.yarn",
            "title: Start\n---\n<<once>>\n    Nadia: Is visited( a function?\n<<endonce>>\n===\n",
            "Once",
            "Visited nodes",
        ),
        (
            "shop.ink",
            "=== shop ===\nHello.\n<- other // {one|two}\n-> END\n=== other ===\nBye.\n-> END\n",
            "Threads",
            "Sequences",
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<audio \"either(1)\" play>>\n",
            "Sound and pictures",
            "Random choices",
        ),
    ] {
        let temp = TempDir::new().unwrap();
        let project = import_file(temp.path(), file, script);
        let guide = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
        assert!(guide.contains(&format!("### {example}\n")), "{guide}");
        assert!(!guide.contains(misleading), "{guide}");
        assert_eq!(guide.matches("- [ ]").count(), 1, "{guide}");
    }
}

#[test]
fn an_isolated_unsupported_construct_gets_its_migration_section() {
    let mut failures = Vec::new();
    for (file, script, expected) in [
        (
            "shop.yarn",
            "title: Start\n---\nHello.\n<<give {visited(\"Shop\")}>>\n===\n",
            &["Visited nodes"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<run setup.pay($gold * 2)>>\n",
            &["Calculations"][..],
        ),
        (
            "shop.ink",
            "VAR gold = 0\nEXTERNAL pay(amount)\n=== Shop ===\nHello.\n~ pay(gold * 2)\n-> END\n",
            &["Calculations"][..],
        ),
        (
            "shop.yarn",
            "title: Start\n---\nHello.\nNadia: Again? <<if visited(\"Shop\")>>\n===\n",
            &["Visited nodes"][..],
        ),
        (
            "shop.yarn",
            "title: Start\n---\nHello.\nNadia: First time? <<once>>\n===\n",
            &["Once"][..],
        ),
        (
            "shop.yarn",
            "title: Start\n---\nHello.\nNadia: Rich! <<if $gold > $price * 2>>\n===\n",
            &["Calculations"][..],
        ),
        (
            "shop.ink",
            "VAR gold = 0\n=== Shop ===\nHello.\n~ temp price = gold * 2\n-> END\n",
            &["Calculations"][..],
        ),
        (
            "shop.twee",
            ":: StoryData\n{\"format\":\"Harlowe\"}\n:: Shop\nHello.\n(set: $price to (cond: $met, 1, 2))\n",
            &["Calculations"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<input type=\"text\">\n",
            &["Questions with typed answers"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<script>openShop()</script>\n",
            &[][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<img src=\"shop.png\">\n",
            &["Sound and pictures"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\nYou have <<= $gold + 1>>.\n",
            &["Calculations"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<print either(\"rain\", \"sun\")>>\n",
            &["Random choices"][..],
        ),
        (
            "shop.twee",
            ":: StoryData\n{\"format\":\"Harlowe\"}\n:: Shop\nHello.\n(set: $gold to (random: 1, 6))\n",
            &["Random choices"][..],
        ),
        (
            "shop.yarn",
            "title: Start\n---\nHello.\n<<set $met = visited(\"Start\")>>\n===\n",
            &["Visited nodes"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n<<link \"Look\">>Hi.<</link>>\n",
            &["Links"][..],
        ),
        (
            "shop.twee",
            ":: StoryData\n{\"format\":\"Harlowe\"}\n:: Shop\nHello.\n(link: \"Look\")[Hi.]\n",
            &["Links"][..],
        ),
        (
            "shop.twee",
            ":: Shop\nHello.\n[[Look at <<= $gold + 1>>|Shop]]\n",
            &["Calculations", "Links"][..],
        ),
        (
            "shop.ink",
            "VAR gold = 0\n=== shop ===\nHello.\nYou have {gold + 1 > 3: enough|too little}.\n-> END\n",
            &["Calculations"][..],
        ),
    ] {
        let temp = TempDir::new().unwrap();
        let project = import_file(temp.path(), file, script);
        let guide = fs::read_to_string(project.join("MIGRATION.md")).unwrap();
        let sections: Vec<_> = guide
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .filter(|heading| !heading.starts_with('`'))
            .collect();
        if sections != expected {
            failures.push(format!("{script}\nExpected {expected:?}, got {sections:?}"));
        }
        assert_eq!(guide.matches("- [ ]").count(), 1, "{guide}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
