//! A plugin built against one interface version keeps working when Noura
//! serves a newer one. `app-core`'s `plugin_interface` runs a real plugin
//! of Noura 0.7.1; these tests hold the interface itself to the rule that
//! makes it work, which docs/plugins/README.md states.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::support::plugins::{built, host, manifest, write_folder};
use plugin_host::{INTERFACE_VERSIONS, InstallErrorCode};

/// The interfaces a plugin exports. Noura calls them, so an older plugin
/// can't have a function that a later version adds.
const EXPORTED: [&str; 10] = [
    "calendar-changes",
    "commands",
    "config-events",
    "inbox",
    "kernel-events",
    "object-types",
    "reminders",
    "settings",
    "tools",
    "view",
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What each interface and world of the WIT `text` declares, without its
/// comments: one entry for each type and function.
fn declarations(text: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let (mut inside, mut depth, mut item) = (String::new(), 0, String::new());
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or_default();
        for character in line.chars() {
            match character {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            let opens = character == '{' && depth == 1;
            let ends = depth == 1 && matches!(character, ';' | '}');
            if opens {
                inside = item
                    .split_whitespace()
                    .last()
                    .unwrap_or_default()
                    .to_owned();
                item.clear();
            } else if depth == 0 {
                if matches!(character, ';' | '}') {
                    item.clear();
                } else {
                    item.push(character);
                }
            } else {
                item.push(character);
                if ends {
                    let words: Vec<&str> = item.split_whitespace().collect();
                    found
                        .entry(inside.clone())
                        .or_default()
                        .insert(words.join(" "));
                    item.clear();
                }
            }
        }
        item.push(' ');
    }
    found
}

/// Every type and function of each earlier version is in the current WIT as
/// it was, and the interfaces a plugin exports are the same to the letter.
#[test]
fn a_new_version_only_adds() {
    let read = |path: PathBuf| std::fs::read_to_string(path).expect("the WIT reads");
    let now = read(repository().join("crates/plugin-sdk/wit/plugin.wit"));
    let (current, earlier) = INTERFACE_VERSIONS.split_last().unwrap();
    assert!(now.contains(&format!("package noura:plugin@{current};")));
    let now = declarations(&now);
    for version in earlier {
        let before = declarations(&read(repository().join(format!(
            "sdk/typescript/packages/plugin-cli/wit-frozen/{version}/plugin.wit"
        ))));
        assert!(before.values().map(BTreeSet::len).sum::<usize>() > 200);
        for (interface, items) in &before {
            let kept = now.get(interface);
            for item in items {
                assert!(
                    kept.is_some_and(|kept| kept.contains(item)),
                    "{interface} of {version} lost or changed: {item}"
                );
            }
            if EXPORTED.contains(&interface.as_str()) {
                assert_eq!(kept, Some(items), "plugins export {interface}");
            }
        }
    }
}

/// A plugin that uses the current interface can't say it needs an older
/// one: an earlier Noura would install it and fail to draw it.
#[test]
fn a_manifest_cant_name_an_older_interface_than_the_build() {
    let Some(hello) = built("hello_plugin") else {
        return;
    };
    let (folder, library) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let current = INTERFACE_VERSIONS.last().unwrap();
    let honest = manifest("hello", "plugin.wasm", &["name = \"views\""]);
    write_folder(folder.path(), &honest, "plugin.wasm", &hello);
    host(library.path()).inspect(folder.path()).unwrap();

    let older = honest.replace(
        &format!("interface-version = \"{current}\""),
        "interface-version = \"0.1.0\"",
    );
    assert_ne!(older, honest);
    write_folder(folder.path(), &older, "plugin.wasm", &hello);
    let error = host(library.path())
        .inspect(folder.path())
        .map(|_| ())
        .unwrap_err();
    assert_eq!(error.code, InstallErrorCode::InvalidManifest);
    assert!(error.message.contains(current), "{error:?}");
}
