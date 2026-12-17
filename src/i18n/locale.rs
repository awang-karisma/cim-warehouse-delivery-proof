//! The first language, from the computer's language.

use super::Language;

/// English for any English locale (`en`, `en-US`, `en_GB.UTF-8`), Indonesian for
/// everything else, including unknown or empty locales.
pub fn language_for_locale(locale: &str) -> Language {
    let primary = locale
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or_default();
    if primary.eq_ignore_ascii_case("en") {
        Language::English
    } else {
        Language::Indonesian
    }
}

/// The computer's preferred language, mapped by [`language_for_locale`].
pub fn system_language() -> Language {
    language_for_locale(&sys_locale::get_locale().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_locales_choose_english() {
        for locale in ["en", "EN", "en-US", "en-GB", "en_US.UTF-8", "en_AU@euro"] {
            assert_eq!(language_for_locale(locale), Language::English, "{locale}");
        }
    }

    #[test]
    fn every_other_locale_chooses_indonesian() {
        for locale in [
            "id",
            "id-ID",
            "id_ID.UTF-8",
            "in",
            "ms-MY",
            "nl-NL",
            "eng",
            "C",
            "POSIX",
            "",
        ] {
            assert_eq!(
                language_for_locale(locale),
                Language::Indonesian,
                "{locale:?}"
            );
        }
    }
}
