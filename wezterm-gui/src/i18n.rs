//! Interface language: Turkish (default) or English, chosen with
//! `ui_language` ("tr" / "en"). Every user-facing text is written as a pair
//! next to where it is used, so both languages stay in step.

/// Whether the interface is in English.
pub fn english() -> bool {
    config::configuration()
        .ui_language
        .as_deref()
        .is_some_and(|l| l.trim().eq_ignore_ascii_case("en"))
}

/// The text in the chosen language.
pub fn t(tr: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        tr
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_setting_has_both_languages() {
        for s in crate::termwindow::settings::SECTIONS {
            assert!(!s.title.0.is_empty() && !s.title.1.is_empty());
            assert!(!s.hint.0.is_empty() && !s.hint.1.is_empty());
            for r in s.rows {
                assert!(!r.label.0.is_empty() && !r.label.1.is_empty(), "{}", r.label.0);
            }
        }
    }
}
