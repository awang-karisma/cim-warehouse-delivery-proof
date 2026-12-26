//! The two catalogs stay in step: same keys, and nothing left untranslated in Indonesian.

use fluent_syntax::ast::{Entry, Pattern, PatternElement};
use std::collections::BTreeMap;

/// Keys whose text is the same in both languages on purpose: product and proper
/// names, units, numbers and dates, words Indonesian shares with English, and
/// messages that are only a reference to another key.
const SAME_IN_BOTH_LANGUAGES: &[&str] = &[
    "about-commit",
    "date-long",
    "deliveries-column-discord",
    "deliveries-column-status",
    "delivery-detail-status",
    "free-space-size-kb",
    "free-space-size-mb",
    "intake-group-block-failure",
    "intake-attention-ok",
    "language-english",
    "language-indonesian",
    "month-april",
    "month-november",
    "month-september",
    "setup-forum-label",
    "setup-server-label",
    "supplier-column-discord",
    "supplier-column-status",
    "supplier-detail-status",
    "workspace-deliveries",
    "workspace-settings",
];

fn render(pattern: &Pattern<&str>) -> String {
    pattern
        .elements
        .iter()
        .map(|element| match element {
            PatternElement::TextElement { value } => (*value).to_owned(),
            PatternElement::Placeable { expression } => format!("{{{expression:?}}}"),
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Message keys (and attributes as `key.attr`) mapped to their text.
fn catalog(source: &str) -> BTreeMap<String, String> {
    let resource = fluent_syntax::parser::parse(source).expect("catalog parses");
    let mut out = BTreeMap::new();
    for entry in resource.body {
        if let Entry::Message(message) = entry {
            let id = message.id.name.to_owned();
            if let Some(value) = &message.value {
                out.insert(id.clone(), render(value));
            }
            for attribute in &message.attributes {
                out.insert(
                    format!("{id}.{}", attribute.id.name),
                    render(&attribute.value),
                );
            }
        }
    }
    out
}

fn load(name: &str) -> BTreeMap<String, String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("locales")
        .join(name);
    catalog(&std::fs::read_to_string(path).expect("catalog file"))
}

#[test]
fn both_catalogs_define_the_same_keys() {
    let id = load("id.ftl");
    let en = load("en.ftl");
    let only_id: Vec<_> = id.keys().filter(|k| !en.contains_key(*k)).collect();
    let only_en: Vec<_> = en.keys().filter(|k| !id.contains_key(*k)).collect();
    assert!(
        only_id.is_empty() && only_en.is_empty(),
        "only in id.ftl: {only_id:?}; only in en.ftl: {only_en:?}"
    );
}

#[test]
fn indonesian_values_are_translated() {
    let id = load("id.ftl");
    let en = load("en.ftl");
    let untranslated: Vec<_> = id
        .iter()
        .filter(|(key, value)| {
            en.get(*key) == Some(*value) && !SAME_IN_BOTH_LANGUAGES.contains(&key.as_str())
        })
        .map(|(key, value)| format!("{key} = {value}"))
        .collect();
    assert!(
        untranslated.is_empty(),
        "id.ftl values identical to English (translate them, or allow-list a name):\n{}",
        untranslated.join("\n")
    );
}
