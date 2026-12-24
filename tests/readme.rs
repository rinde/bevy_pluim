//! The README lists every public widget.

#![expect(clippy::expect_used, reason = "tests may abort loudly")]

use std::collections::BTreeSet;

/// Public modules of the library that hold no widget.
const NOT_WIDGETS: [&str; 4] = ["float", "select", "tailwind", "theme"];

/// The widgets of a module; by default the one named after it.
fn widgets_of(module: &str) -> Vec<String> {
    match module {
        "breadcrumbs" => vec!["BreadCrumbs".into()],
        "reveal" => vec!["RevealGroup".into(), "RevealControl".into()],
        "setting_row" => vec!["SettingRow".into(), "SettingRows".into()],
        _ => vec![
            module
                .split('_')
                .flat_map(|word| {
                    let mut chars = word.chars();
                    chars
                        .next()
                        .map(|c| c.to_ascii_uppercase())
                        .into_iter()
                        .chain(chars)
                })
                .collect(),
        ],
    }
}

#[test]
fn the_readme_lists_every_public_widget() {
    let public: BTreeSet<String> = include_str!("../src/lib.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
        .filter(|module| !NOT_WIDGETS.contains(module))
        .flat_map(widgets_of)
        .collect();
    let list = include_str!("../README.md")
        .split_once("## Widgets")
        .map(|(_, rest)| {
            rest.trim_start()
                .lines()
                .take_while(|line| !line.is_empty())
                .collect::<String>()
        })
        .expect("the README has a list of widgets");
    let listed: BTreeSet<String> = list
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();

    let missing: Vec<_> = public.difference(&listed).collect();
    let unknown: Vec<_> = listed.difference(&public).collect();
    assert!(missing.is_empty(), "not in the README: {missing:?}");
    assert!(
        unknown.is_empty(),
        "in the README, but no widget: {unknown:?}"
    );
}
