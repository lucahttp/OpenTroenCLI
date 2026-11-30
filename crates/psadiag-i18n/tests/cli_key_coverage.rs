use psadiag_i18n::{I18n, Locale};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

fn extract_i18n_keys_from_cli() -> HashSet<String> {
    let cli_src = Path::new("../../crates/psadiag-cli/src");
    let mut keys = HashSet::new();

    fn visit_dir(dir: &Path, keys: &mut HashSet<String>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit_dir(&path, keys);
                } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                    if let Ok(content) = fs::read_to_string(&path) {
                        for line in content.lines() {
                            if let Some(start) = line.find("i18n.t(") {
                                let rest = &line[start + "i18n.t(".len()..];
                                if let Some(end) = rest.find(')') {
                                    let key_str = rest[..end].trim().trim_matches('"');
                                    if !key_str.is_empty() {
                                        keys.insert(key_str.to_string());
                                    }
                                }
                            }
                            if let Some(start) = line.find("i18n.t_args(") {
                                let rest = &line[start + "i18n.t_args(".len()..];
                                if let Some(comma) = rest.find(',') {
                                    let key_str = rest[..comma].trim().trim_matches('"');
                                    if !key_str.is_empty() {
                                        keys.insert(key_str.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    visit_dir(cli_src, &mut keys);
    keys
}

#[test]
fn test_cli_keys_found() {
    let cli_keys = extract_i18n_keys_from_cli();
    assert!(!cli_keys.is_empty(), "Should find i18n keys in CLI source");
    assert!(
        cli_keys.len() >= 30,
        "Expected at least 30 i18n keys, found {}",
        cli_keys.len()
    );
}

#[test]
fn test_all_cli_keys_exist_in_all_locales() {
    let cli_keys = extract_i18n_keys_from_cli();

    for locale in [Locale::EnUs, Locale::EsEs, Locale::FrFr] {
        let i18n = I18n::new(locale);
        for key in &cli_keys {
            assert!(
                i18n.has_key(key),
                "Missing key '{}' in locale {}",
                key,
                locale.code()
            );
        }
    }
}

#[test]
fn test_identical_key_sets_across_locales() {
    let en_keys = get_all_catalog_keys(Locale::EnUs);
    let es_keys = get_all_catalog_keys(Locale::EsEs);
    let fr_keys = get_all_catalog_keys(Locale::FrFr);

    assert!(!en_keys.is_empty(), "en-US catalog should not be empty");
    assert!(!es_keys.is_empty(), "es-ES catalog should not be empty");
    assert!(!fr_keys.is_empty(), "fr-FR catalog should not be empty");

    let en_set: HashSet<&str> = en_keys.iter().copied().collect();
    let es_set: HashSet<&str> = es_keys.iter().copied().collect();
    let fr_set: HashSet<&str> = fr_keys.iter().copied().collect();

    for key in &en_set {
        assert!(
            es_set.contains(key),
            "Key '{}' exists in en-US but missing in es-ES",
            key
        );
        assert!(
            fr_set.contains(key),
            "Key '{}' exists in en-US but missing in fr-FR",
            key
        );
    }

    for key in &es_set {
        assert!(
            en_set.contains(key),
            "Key '{}' exists in es-ES but missing in en-US",
            key
        );
    }

    for key in &fr_set {
        assert!(
            en_set.contains(key),
            "Key '{}' exists in fr-FR but missing in en-US",
            key
        );
    }
}

#[test]
fn test_safety_keys_exist() {
    let safety_keys = [
        "safety-confirm-required",
        "flash-confirm-required",
        "safety-dry-run-notice",
    ];

    for locale in [Locale::EnUs, Locale::EsEs, Locale::FrFr] {
        let i18n = I18n::new(locale);
        for key in &safety_keys {
            assert!(
                i18n.has_key(key),
                "Missing safety key '{}' in locale {}",
                key,
                locale.code()
            );
        }
    }
}

fn get_all_catalog_keys(locale: Locale) -> Vec<&'static str> {
    let catalog = match locale {
        Locale::EnUs => psadiag_i18n::get_en_us_catalog(),
        Locale::EsEs => psadiag_i18n::get_es_es_catalog(),
        Locale::FrFr => psadiag_i18n::get_fr_fr_catalog(),
    };
    catalog.keys().copied().collect()
}