use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

type Catalog = HashMap<&'static str, &'static str>;

const EN_US_APP: &str = include_str!("../../../locales/en-US/app.ftl");
const EN_US_DIAG: &str = include_str!("../../../locales/en-US/diag.ftl");
const EN_US_ERRORS: &str = include_str!("../../../locales/en-US/errors.ftl");
const EN_US_ROUTINES: &str = include_str!("../../../locales/en-US/routines.ftl");

const ES_ES_APP: &str = include_str!("../../../locales/es-ES/app.ftl");
const ES_ES_DIAG: &str = include_str!("../../../locales/es-ES/diag.ftl");
const ES_ES_ERRORS: &str = include_str!("../../../locales/es-ES/errors.ftl");
const ES_ES_ROUTINES: &str = include_str!("../../../locales/es-ES/routines.ftl");

const FR_FR_APP: &str = include_str!("../../../locales/fr-FR/app.ftl");
const FR_FR_DIAG: &str = include_str!("../../../locales/fr-FR/diag.ftl");
const FR_FR_ERRORS: &str = include_str!("../../../locales/fr-FR/errors.ftl");
const FR_FR_ROUTINES: &str = include_str!("../../../locales/fr-FR/routines.ftl");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Locale {
    EnUs,
    EsEs,
    FrFr,
}

impl Locale {
    pub fn from_code(code: &str) -> Option<Self> {
        match code.to_lowercase().as_str() {
            "en" | "en-us" => Some(Locale::EnUs),
            "es" | "es-es" => Some(Locale::EsEs),
            "fr" | "fr-fr" => Some(Locale::FrFr),
            _ => None,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Locale::EnUs => "en-US",
            Locale::EsEs => "es-ES",
            Locale::FrFr => "fr-FR",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Locale::EnUs => "English (US)",
            Locale::EsEs => "Español (España)",
            Locale::FrFr => "Français (France)",
        }
    }

    pub fn all() -> &'static [Locale] {
        &[Locale::EnUs, Locale::EsEs, Locale::FrFr]
    }
}

fn parse_ftl(content: &'static str) -> Catalog {
    let mut map = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();
            if !key.is_empty() {
                map.insert(key, value);
            }
        }
    }
    map
}

static EN_US_CATALOG: OnceLock<Catalog> = OnceLock::new();
fn en_us_catalog() -> &'static Catalog {
    EN_US_CATALOG.get_or_init(|| {
        let mut m = HashMap::new();
        m.extend(parse_ftl(EN_US_APP));
        m.extend(parse_ftl(EN_US_DIAG));
        m.extend(parse_ftl(EN_US_ERRORS));
        m.extend(parse_ftl(EN_US_ROUTINES));
        m
    })
}

static ES_ES_CATALOG: OnceLock<Catalog> = OnceLock::new();
fn es_es_catalog() -> &'static Catalog {
    ES_ES_CATALOG.get_or_init(|| {
        let mut m = HashMap::new();
        m.extend(parse_ftl(ES_ES_APP));
        m.extend(parse_ftl(ES_ES_DIAG));
        m.extend(parse_ftl(ES_ES_ERRORS));
        m.extend(parse_ftl(ES_ES_ROUTINES));
        m
    })
}

static FR_FR_CATALOG: OnceLock<Catalog> = OnceLock::new();
fn fr_fr_catalog() -> &'static Catalog {
    FR_FR_CATALOG.get_or_init(|| {
        let mut m = HashMap::new();
        m.extend(parse_ftl(FR_FR_APP));
        m.extend(parse_ftl(FR_FR_DIAG));
        m.extend(parse_ftl(FR_FR_ERRORS));
        m.extend(parse_ftl(FR_FR_ROUTINES));
        m
    })
}

fn get_catalog(locale: Locale) -> &'static Catalog {
    match locale {
        Locale::EnUs => en_us_catalog(),
        Locale::EsEs => es_es_catalog(),
        Locale::FrFr => fr_fr_catalog(),
    }
}

pub fn get_en_us_catalog() -> &'static Catalog {
    en_us_catalog()
}

pub fn get_es_es_catalog() -> &'static Catalog {
    es_es_catalog()
}

pub fn get_fr_fr_catalog() -> &'static Catalog {
    fr_fr_catalog()
}

fn interpolate(template: &str, args: &[(&str, &str)]) -> String {
    let mut result = template.to_string();
    for (key, value) in args {
        let placeholder = format!("{{ ${} }}", key);
        result = result.replace(&placeholder, value);
    }
    result
}

pub struct I18n {
    locale: Locale,
}

impl I18n {
    pub fn new(locale: Locale) -> Self {
        Self { locale }
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }

    fn get_raw(&self, key: &str) -> Option<&'static str> {
        let catalog = get_catalog(self.locale);
        catalog.get(key).copied()
    }

    fn get_with_fallback(&self, key: &str) -> String {
        if let Some(val) = self.get_raw(key) {
            return val.to_string();
        }
        if self.locale != Locale::EnUs {
            let en_catalog = get_catalog(Locale::EnUs);
            if let Some(val) = en_catalog.get(key) {
                return val.to_string();
            }
        }
        key.to_string()
    }

    pub fn t(&self, key: &str) -> String {
        self.get_with_fallback(key)
    }

    pub fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let template = self.get_with_fallback(key);
        interpolate(&template, args)
    }

    pub fn has_key(&self, key: &str) -> bool {
        get_catalog(self.locale).contains_key(key)
    }

    pub fn nrc_description(&self, nrc: u8) -> String {
        let key = format!("nrc-{:02x}", nrc);
        self.t(&key)
    }
}

impl Default for I18n {
    fn default() -> Self {
        Self::new(Locale::EnUs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_all_keys() -> Vec<&'static str> {
        let catalog = get_catalog(Locale::EnUs);
        let mut keys: Vec<_> = catalog.keys().copied().collect();
        keys.sort();
        keys
    }

    #[test]
    fn test_locale_from_code() {
        assert_eq!(Locale::from_code("en"), Some(Locale::EnUs));
        assert_eq!(Locale::from_code("en-US"), Some(Locale::EnUs));
        assert_eq!(Locale::from_code("EN"), Some(Locale::EnUs));
        assert_eq!(Locale::from_code("es"), Some(Locale::EsEs));
        assert_eq!(Locale::from_code("es-ES"), Some(Locale::EsEs));
        assert_eq!(Locale::from_code("fr"), Some(Locale::FrFr));
        assert_eq!(Locale::from_code("fr-FR"), Some(Locale::FrFr));
        assert_eq!(Locale::from_code("de"), None);
        assert_eq!(Locale::from_code("invalid"), None);
    }

    #[test]
    fn test_locale_code_and_display() {
        assert_eq!(Locale::EnUs.code(), "en-US");
        assert_eq!(Locale::EnUs.display_name(), "English (US)");
        assert_eq!(Locale::EsEs.code(), "es-ES");
        assert_eq!(Locale::EsEs.display_name(), "Español (España)");
        assert_eq!(Locale::FrFr.code(), "fr-FR");
        assert_eq!(Locale::FrFr.display_name(), "Français (France)");
    }

    #[test]
    fn test_locale_all() {
        let all = Locale::all();
        assert_eq!(all.len(), 3);
        assert!(all.contains(&Locale::EnUs));
        assert!(all.contains(&Locale::EsEs));
        assert!(all.contains(&Locale::FrFr));
    }

    #[test]
    fn test_i18n_new_and_default() {
        let i18n = I18n::new(Locale::EnUs);
        assert_eq!(i18n.locale(), Locale::EnUs);

        let i18n = I18n::default();
        assert_eq!(i18n.locale(), Locale::EnUs);
    }

    #[test]
    fn test_i18n_set_locale() {
        let mut i18n = I18n::new(Locale::EnUs);
        i18n.set_locale(Locale::FrFr);
        assert_eq!(i18n.locale(), Locale::FrFr);
    }

    #[test]
    fn test_t_basic() {
        let i18n = I18n::new(Locale::EnUs);
        assert_eq!(i18n.t("app-name"), "psadiag");
        assert_eq!(i18n.t("nav-diagnostics"), "Diagnostics");
        assert_eq!(i18n.t("transport-sim"), "Simulator");
        assert_eq!(i18n.t("status-connected"), "Connected");
    }

    #[test]
    fn test_t_spanish() {
        let i18n = I18n::new(Locale::EsEs);
        assert_eq!(i18n.t("app-name"), "psadiag");
        assert_eq!(i18n.t("nav-diagnostics"), "Diagnósticos");
        assert_eq!(i18n.t("transport-sim"), "Simulador");
        assert_eq!(i18n.t("status-connected"), "Conectado");
    }

    #[test]
    fn test_t_french() {
        let i18n = I18n::new(Locale::FrFr);
        assert_eq!(i18n.t("app-name"), "psadiag");
        assert_eq!(i18n.t("nav-diagnostics"), "Diagnostics");
        assert_eq!(i18n.t("transport-sim"), "Simulateur");
        assert_eq!(i18n.t("status-connected"), "Connecté");
    }

    #[test]
    fn test_t_fallback_to_en() {
        let i18n = I18n::new(Locale::EsEs);
        let result = i18n.t("non-existent-key-xyz");
        assert_eq!(result, "non-existent-key-xyz");
    }

    #[test]
    fn test_t_args_simple() {
        let i18n = I18n::new(Locale::EnUs);
        let result = i18n.t_args("app-version", &[("version", "1.0.0")]);
        assert_eq!(result, "1.0.0");
    }

    #[test]
    fn test_t_args_multiple() {
        let i18n = I18n::new(Locale::EnUs);
        let result = i18n.t_args("global-scan-progress", &[("current", "5"), ("total", "20")]);
        assert_eq!(result, "Scanning 5 of 20 ECUs…");
    }

    #[test]
    fn test_t_args_spanish() {
        let i18n = I18n::new(Locale::EsEs);
        let result = i18n.t_args("global-scan-progress", &[("current", "5"), ("total", "20")]);
        assert_eq!(result, "Escaneando 5 de 20 ECUs…");
    }

    #[test]
    fn test_t_args_french() {
        let i18n = I18n::new(Locale::FrFr);
        let result = i18n.t_args("global-scan-progress", &[("current", "5"), ("total", "20")]);
        assert_eq!(result, "Analyse 5 sur 20 ECU…");
    }

    #[test]
    fn test_t_args_missing_var() {
        let i18n = I18n::new(Locale::EnUs);
        let result = i18n.t_args("global-scan-progress", &[("current", "5")]);
        assert!(result.contains("{ $total }"));
    }

    #[test]
    fn test_nrc_description_known() {
        let i18n = I18n::new(Locale::EnUs);
        assert_eq!(i18n.nrc_description(0x11), "Service Not Supported");
        assert_eq!(i18n.nrc_description(0x33), "Security Access Denied");
        assert_eq!(i18n.nrc_description(0x72), "General Programming Failure");
    }

    #[test]
    fn test_nrc_description_spanish() {
        let i18n = I18n::new(Locale::EsEs);
        assert_eq!(i18n.nrc_description(0x11), "Servicio No Soportado");
        assert_eq!(i18n.nrc_description(0x33), "Acceso de Seguridad Denegado");
    }

    #[test]
    fn test_nrc_description_french() {
        let i18n = I18n::new(Locale::FrFr);
        assert_eq!(i18n.nrc_description(0x11), "Service Non Supporté");
        assert_eq!(i18n.nrc_description(0x33), "Accès Sécurité Refusé");
    }

    #[test]
    fn test_nrc_description_unknown() {
        let i18n = I18n::new(Locale::EnUs);
        let result = i18n.nrc_description(0x99);
        assert!(result.contains("99"));
    }

    #[test]
    fn test_key_parity_all_locales() {
        let en_keys = collect_all_keys();
        assert!(!en_keys.is_empty(), "English catalog should not be empty");

        for locale in [Locale::EsEs, Locale::FrFr] {
            let catalog = get_catalog(locale);
            for key in &en_keys {
                assert!(
                    catalog.contains_key(key),
                    "Missing key '{}' in locale {}",
                    key,
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn test_no_extra_keys_in_translations() {
        let en_keys: std::collections::HashSet<_> = collect_all_keys().into_iter().collect();

        for locale in [Locale::EsEs, Locale::FrFr] {
            let catalog = get_catalog(locale);
            for key in catalog.keys() {
                assert!(
                    en_keys.contains(*key),
                    "Extra key '{}' in locale {} not present in en-US",
                    key,
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn test_interpolate_basic() {
        let result = interpolate("Hello { $name }", &[("name", "World")]);
        assert_eq!(result, "Hello World");
    }

    #[test]
    fn test_interpolate_multiple() {
        let result = interpolate("{ $a } and { $b }", &[("a", "foo"), ("b", "bar")]);
        assert_eq!(result, "foo and bar");
    }

    #[test]
    fn test_interpolate_missing() {
        let result = interpolate("Hello { $name }", &[]);
        assert_eq!(result, "Hello { $name }");
    }

    #[test]
    fn test_catalog_not_empty() {
        for locale in Locale::all() {
            let catalog = get_catalog(*locale);
            assert!(
                !catalog.is_empty(),
                "Catalog for {} should not be empty",
                locale.code()
            );
        }
    }

    #[test]
    fn test_minimum_expected_keys() {
        let expected_keys = [
            "app-name",
            "nav-diagnostics",
            "transport-sim",
            "status-connected",
            "global-scan-title",
            "dtc-title",
            "nrc-11",
            "nrc-33",
            "routine-eco-mode-exit-name",
        ];
        for locale in Locale::all() {
            let catalog = get_catalog(*locale);
            for key in expected_keys {
                assert!(
                    catalog.contains_key(key),
                    "Missing expected key '{}' in {}",
                    key,
                    locale.code()
                );
            }
        }
    }
}
