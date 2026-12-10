use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Auto,
    English,
    ChineseSimplified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    English,
    Chinese,
}

impl Language {
    pub fn resolve(self) -> Lang {
        match self {
            Self::Auto => resolve_locale(sys_locale::get_locale().as_deref()),
            Self::English => Lang::English,
            Self::ChineseSimplified => Lang::Chinese,
        }
    }

    pub fn label(self, ui: Lang) -> &'static str {
        match self {
            Self::Auto => tr(ui, "跟随系统", "System"),
            Self::English => "English",
            Self::ChineseSimplified => "简体中文",
        }
    }
}

pub fn tr(ui: Lang, chinese: &'static str, english: &'static str) -> &'static str {
    match ui {
        Lang::English => english,
        Lang::Chinese => chinese,
    }
}

fn resolve_locale(locale: Option<&str>) -> Lang {
    match locale {
        Some(locale) if locale.to_ascii_lowercase().starts_with("zh") => Lang::Chinese,
        _ => Lang::English,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_locales_use_simplified_chinese_ui() {
        assert_eq!(resolve_locale(Some("zh-CN")), Lang::Chinese);
        assert_eq!(resolve_locale(Some("zh_Hans_CN")), Lang::Chinese);
    }

    #[test]
    fn other_or_missing_locales_fall_back_to_english() {
        assert_eq!(resolve_locale(Some("en-US")), Lang::English);
        assert_eq!(resolve_locale(Some("ja-JP")), Lang::English);
        assert_eq!(resolve_locale(None), Lang::English);
    }

    #[test]
    fn explicit_language_overrides_the_system_locale() {
        assert_eq!(Language::English.resolve(), Lang::English);
        assert_eq!(Language::ChineseSimplified.resolve(), Lang::Chinese);
    }
}
