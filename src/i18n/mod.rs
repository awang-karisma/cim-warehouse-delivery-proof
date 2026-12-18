//! Translation layer: every piece of UI text comes from a Project Fluent catalog
//! in `locales/`, embedded in the binary.
//!
//! To add text: add the same key to `locales/id.ftl` and `locales/en.ftl`, then
//! use it as `cx.t("key")` in the shell, or return `Message::new("key").arg(…)`
//! from code that must not format text itself (the core and its errors). Tests
//! fail if the catalogs' keys differ, if either fails to parse, or if the
//! sources use a key that the catalogs lack.
//!
//! Not translated: `--version`, logs, and the labels posted to Discord.

mod locale;
mod message;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

pub use locale::system_language;
pub use message::{Arg, Message};

const INDONESIAN_CATALOG: &str = include_str!("../../locales/id.ftl");
const ENGLISH_CATALOG: &str = include_str!("../../locales/en.ftl");

/// A language the app's text is available in. Stored in preferences by its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "id")]
    Indonesian,
    #[serde(rename = "en")]
    English,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::Indonesian, Language::English];
    /// Used for any message missing from the active language's catalog.
    pub const FALLBACK: Language = Language::Indonesian;

    /// BCP 47 code: `id` or `en`.
    pub fn code(self) -> &'static str {
        match self {
            Language::Indonesian => "id",
            Language::English => "en",
        }
    }

    /// Key of the language's own name ("Bahasa Indonesia", "English") in the catalogs.
    pub fn name_key(self) -> &'static str {
        match self {
            Language::Indonesian => "language-indonesian",
            Language::English => "language-english",
        }
    }

    fn catalog(self) -> &'static str {
        match self {
            Language::Indonesian => INDONESIAN_CATALOG,
            Language::English => ENGLISH_CATALOG,
        }
    }
}

/// Catalog keys of the month names, January first.
const MONTH_KEYS: [&str; 12] = [
    "month-january",
    "month-february",
    "month-march",
    "month-april",
    "month-may",
    "month-june",
    "month-july",
    "month-august",
    "month-september",
    "month-october",
    "month-november",
    "month-december",
];

/// Catalog key of `date`'s month name.
pub fn month_key(date: Date) -> &'static str {
    MONTH_KEYS[usize::try_from(date.month() - 1).expect("month is 1..=12")]
}

/// A date written out in the active language, e.g. "17 Desember 2026" or
/// "17 December 2026", given its month name in that language
/// (the text of [`month_key`]).
pub fn date_message(date: Date, month: &str) -> Message {
    Message::new("date-long")
        .arg("day", date.day().to_string())
        .arg("month", month)
        .arg("year", date.year().to_string())
}

/// Formats catalog messages in the active language, falling back to Indonesian
/// for a message the active catalog lacks, and to the bare key if no catalog has it.
pub struct Translator {
    language: Language,
    indonesian: FluentBundle<FluentResource>,
    english: FluentBundle<FluentResource>,
}

impl Translator {
    pub fn new(language: Language) -> Self {
        Self::from_catalogs(
            language,
            Language::Indonesian.catalog(),
            Language::English.catalog(),
        )
    }

    fn from_catalogs(language: Language, indonesian: &str, english: &str) -> Self {
        Self {
            language,
            indonesian: bundle(Language::Indonesian, indonesian),
            english: bundle(Language::English, english),
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    /// Text of a message without arguments.
    pub fn t(&self, key: &str) -> String {
        self.format_key(key, None)
    }

    /// Text of a message with its arguments.
    pub fn format(&self, message: &Message) -> String {
        let mut args = FluentArgs::new();
        for (name, value) in message.args() {
            let value = match value {
                Arg::Text(text) => FluentValue::from(text.as_str()),
                Arg::Number(number) => FluentValue::from(*number),
            };
            args.set(*name, value);
        }
        self.format_key(message.key(), Some(&args))
    }

    fn format_key(&self, key: &str, args: Option<&FluentArgs>) -> String {
        let bundles = [self.bundle(self.language), self.bundle(Language::FALLBACK)];
        for bundle in bundles {
            if let Some(pattern) = bundle.get_message(key).and_then(|m| m.value()) {
                let mut errors = Vec::new();
                let text = bundle.format_pattern(pattern, args, &mut errors);
                if !errors.is_empty() {
                    eprintln!("translation `{key}`: {errors:?}");
                }
                return text.into_owned();
            }
        }
        eprintln!("translation `{key}` is missing from every catalog");
        key.to_owned()
    }

    fn bundle(&self, language: Language) -> &FluentBundle<FluentResource> {
        match language {
            Language::Indonesian => &self.indonesian,
            Language::English => &self.english,
        }
    }
}

fn bundle(language: Language, source: &str) -> FluentBundle<FluentResource> {
    let langid: LanguageIdentifier = language.code().parse().expect("valid language code");
    let mut bundle = FluentBundle::new(vec![langid]);
    // Unicode isolation marks around arguments render as boxes in some UI fonts.
    bundle.set_use_isolating(false);
    let resource =
        FluentResource::try_new(source.to_owned()).unwrap_or_else(|(partial, errors)| {
            eprintln!("{} catalog has syntax errors: {errors:?}", language.code());
            partial
        });
    if let Err(errors) = bundle.add_resource(resource) {
        eprintln!("{} catalog has duplicate keys: {errors:?}", language.code());
    }
    bundle
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Message keys, terms (`-name`) and attributes (`key.attr`) a catalog defines,
    /// or a description of its syntax errors.
    fn catalog_keys(source: &str) -> Result<BTreeSet<String>, String> {
        use fluent_syntax::ast::Entry;
        let resource =
            fluent_syntax::parser::parse(source).map_err(|(_, errors)| format!("{errors:?}"))?;
        let mut keys = BTreeSet::new();
        for entry in resource.body {
            let (id, attributes) = match entry {
                Entry::Message(m) => (m.id.name.to_owned(), m.attributes),
                Entry::Term(t) => (format!("-{}", t.id.name), t.attributes),
                _ => continue,
            };
            for attribute in attributes {
                keys.insert(format!("{id}.{}", attribute.id.name));
            }
            if !keys.insert(id.clone()) {
                return Err(format!("`{id}` is defined twice"));
            }
        }
        Ok(keys)
    }

    fn keys(language: Language) -> BTreeSet<String> {
        catalog_keys(language.catalog())
            .unwrap_or_else(|e| panic!("{} catalog does not parse: {e}", language.code()))
    }

    #[test]
    fn catalogs_parse_and_define_the_same_keys() {
        let indonesian = keys(Language::Indonesian);
        let english = keys(Language::English);
        let only_id: Vec<_> = indonesian.difference(&english).collect();
        let only_en: Vec<_> = english.difference(&indonesian).collect();
        assert!(
            only_id.is_empty() && only_en.is_empty(),
            "catalog keys differ: only in id.ftl {only_id:?}, only in en.ftl {only_en:?}"
        );
        assert!(!indonesian.is_empty());
    }

    #[test]
    fn catalog_keys_reports_syntax_errors_and_duplicates() {
        assert!(catalog_keys("ok = fine\nbroken = { $\n").is_err());
        assert!(catalog_keys("a = one\na = two\n").is_err());
        assert_eq!(
            catalog_keys("a = x\n    .title = t\n-term = y\n").unwrap(),
            BTreeSet::from(["a".into(), "a.title".into(), "-term".into()])
        );
    }

    #[test]
    fn every_key_used_in_the_sources_exists() {
        let defined = keys(Language::Indonesian);
        let used = used_keys(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        assert!(
            used.iter().any(|(_, key)| key == "tray-show"),
            "the source scan found no keys: {used:?}"
        );
        let mut missing = Vec::new();
        for (file, key) in used {
            if !defined.contains(&key) {
                missing.push(format!("{file}: {key}"));
            }
        }
        assert!(
            missing.is_empty(),
            "keys missing from the catalogs: {missing:#?}"
        );
    }

    #[test]
    fn every_key_the_core_can_emit_exists() {
        let defined = keys(Language::Indonesian);
        let missing: Vec<_> = warehouse_delivery_proof::notice::keys::ALL
            .into_iter()
            .filter(|key| !defined.contains(*key))
            .collect();
        assert!(
            missing.is_empty(),
            "core message keys missing from the catalogs: {missing:?}"
        );
    }

    #[test]
    fn upload_result_uses_plural_forms() {
        use warehouse_delivery_proof::notice::{Notice, keys};
        let t = Translator::new(Language::English);
        let result = |photos, deliveries| {
            t.format(&Message::from(
                &Notice::new(keys::UPLOAD_RESULT_UPLOADED)
                    .count("photos", photos)
                    .count("deliveries", deliveries),
            ))
        };
        assert_eq!(result(1, 1), "Uploaded 1 photo from 1 delivery.");
        assert_eq!(result(3, 2), "Uploaded 3 photos from 2 deliveries.");
    }

    #[test]
    fn language_names_and_ui_text_are_in_every_language() {
        for language in Language::ALL {
            let t = Translator::new(language);
            for name in Language::ALL {
                assert_ne!(t.t(name.name_key()), name.name_key());
            }
        }
        assert_eq!(Translator::new(Language::English).t("tray-quit"), "Quit");
        assert_eq!(
            Translator::new(Language::Indonesian).t("tray-quit"),
            "Keluar"
        );
    }

    #[test]
    fn customer_warnings_format_both_names_and_lookup_errors() {
        for language in Language::ALL {
            let t = Translator::new(language);
            let warning = t.format(
                &Message::new("customer-name-warning")
                    .arg("customer", "Acme")
                    .arg("existing", "ACME"),
            );
            assert!(
                warning.contains("Acme") && warning.contains("ACME"),
                "{warning}"
            );
            let error =
                t.format(&Message::new("customer-warning-lookup-error").arg("problem", "offline"));
            assert!(error.contains("offline"), "{error}");
        }
    }

    #[test]
    fn formats_arguments_without_isolation_marks() {
        let t = Translator::from_catalogs(
            Language::English,
            "photos = { $count } foto dari { $customer }\n",
            "photos = { $count ->\n    [one] one photo\n   *[other] { $count } photos\n} from { $customer }\n",
        );
        let msg = |n: u32| {
            Message::new("photos")
                .arg("count", n)
                .arg("customer", "BSA")
        };
        assert_eq!(t.format(&msg(1)), "one photo from BSA");
        assert_eq!(t.format(&msg(3)), "3 photos from BSA");
    }

    #[test]
    fn missing_message_falls_back_to_indonesian_then_to_the_key() {
        let mut t = Translator::from_catalogs(
            Language::English,
            "both = Keduanya\nonly-id = Hanya Indonesia\n",
            "both = Both\n",
        );
        assert_eq!(t.t("both"), "Both");
        assert_eq!(t.t("only-id"), "Hanya Indonesia");
        assert_eq!(t.t("nowhere"), "nowhere");
        t.set_language(Language::Indonesian);
        assert_eq!(t.language(), Language::Indonesian);
        assert_eq!(t.t("both"), "Keduanya");
    }

    #[test]
    fn dates_are_written_out_in_the_active_language() {
        use jiff::civil::date;
        // As the window does it: the month name, then the whole date.
        fn written(language: Language, d: jiff::civil::Date) -> String {
            let t = Translator::new(language);
            t.format(&date_message(d, &t.t(month_key(d))))
        }
        for month in 1..=12 {
            for day in [1, 9, 28] {
                let d = date(2026, month, day);
                // The same text as the Indonesian labels posted to Discord.
                assert_eq!(
                    written(Language::Indonesian, d),
                    warehouse_delivery_proof::indonesian_date::format(d)
                );
                assert!(!written(Language::English, d).contains("month-"), "{d}");
            }
        }
        assert_eq!(
            written(Language::English, date(2026, 12, 17)),
            "17 December 2026"
        );
        assert_eq!(
            written(Language::English, date(2027, 1, 5)),
            "5 January 2027"
        );
    }

    #[test]
    fn language_is_stored_by_code() {
        assert_eq!(Language::Indonesian.code(), "id");
        assert_eq!(Language::English.code(), "en");
        assert_eq!(Language::FALLBACK, Language::Indonesian);
    }

    /// `(file, key)` for every `.t("key")` and `Message::new("key")` in `.rs` files.
    fn used_keys(dir: &Path) -> Vec<(String, String)> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(used_keys(&path));
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            // Test modules (last in each file) use made-up keys on purpose.
            let code = source.split("#[cfg(test)]").next().unwrap_or_default();
            for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
                for marker in [".t(\"", "Message::new(\""] {
                    for (at, _) in line.match_indices(marker) {
                        let rest = &line[at + marker.len()..];
                        let key = &rest[..rest.find('"').unwrap_or(rest.len())];
                        found.push((path.display().to_string(), key.to_owned()));
                    }
                }
            }
        }
        found
    }
}
