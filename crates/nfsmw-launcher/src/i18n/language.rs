use blackbox_i18n::Locale;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ru,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::En, Self::Ru];

    pub fn system() -> Self {
        Self::from_locale(blackbox_i18n::system_locales().first())
    }

    fn from_locale(first: Option<&Locale>) -> Self {
        match first.map(Locale::language) {
            Some("ru") => Self::Ru,
            _ => Self::En,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
        }
    }

    pub fn locale(self) -> Locale {
        Locale::parse(self.tag()).expect("launcher language tag")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_from_the_first_system_locale() {
        assert_eq!(Language::from_locale(Locale::parse("ru-RU").as_ref()), Language::Ru);
        assert_eq!(Language::from_locale(Locale::parse("uk-UA").as_ref()), Language::En);
        assert_eq!(Language::from_locale(None), Language::En);
    }
}
