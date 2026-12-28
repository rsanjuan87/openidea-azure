mod common;

use azure_repos::i18n;
use common::*;
use serde_json::{Map, Value};

/// Every language the IDE offers, and Italian.
const CATALOGS: [(&str, &str); 10] = [
    ("es", include_str!("../locales/es.json")),
    ("zh", include_str!("../locales/zh.json")),
    ("zh-TW", include_str!("../locales/zh-TW.json")),
    ("fr", include_str!("../locales/fr.json")),
    ("it", include_str!("../locales/it.json")),
    ("pt", include_str!("../locales/pt.json")),
    ("ru", include_str!("../locales/ru.json")),
    ("ko", include_str!("../locales/ko.json")),
    ("pl", include_str!("../locales/pl.json")),
    ("tr", include_str!("../locales/tr.json")),
];

/// Commands and names a translation must keep as they are.
const LITERALS: [&str; 7] = [
    "az extension add --name azure-devops",
    "az login --use-device-code",
    "security unlock-keychain",
    "az devops login",
    "Microsoft",
    "@",
    "Azure DevOps",
];

fn catalog(json: &str) -> Map<String, Value> {
    serde_json::from_str(json).unwrap()
}

#[test]
fn every_language_translates_every_text() {
    // Spanish and Chinese runtime texts live in the source table.
    let manifest = catalog(CATALOGS[0].1);
    for (tag, json) in CATALOGS {
        let catalog = catalog(json);
        let in_table = tag == "es" || tag == "zh";
        let runtime = i18n::english().filter(|_| !in_table);
        let expected: Vec<String> = manifest
            .keys()
            .cloned()
            .chain(["Azure DevOps Accounts".to_owned()])
            .chain(runtime.map(str::to_owned))
            .collect();
        for english in &expected {
            let text = catalog.get(english.as_str()).and_then(Value::as_str);
            let text = text.unwrap_or_else(|| panic!("{tag} lacks {english:?}"));
            assert!(!text.trim().is_empty(), "{tag}: {english:?} is empty");
            for literal in LITERALS {
                assert!(
                    !english.contains(literal) || text.contains(literal),
                    "{tag}: {text:?} lost {literal:?}"
                );
            }
        }
    }
}

#[test]
fn the_text_follows_the_language_of_the_ide() {
    let host = host();
    for (locale, expected) in [
        ("en", "Cancel"),
        ("es-MX", "Cancelar"),
        ("fr", "Annuler"),
        ("it-IT", "Annulla"),
        ("pt-BR", "Cancelar"),
        ("ru", "Отмена"),
        ("ko", "취소"),
        ("pl", "Anuluj"),
        ("tr-TR", "İptal"),
        ("zh-CN", "取消"),
        ("de", "Cancel"),
    ] {
        host.set_locale(locale);
        assert_eq!(i18n::t("cancel"), expected, "{locale}");
    }
    host.set_locale("zh-CN");
    assert_eq!(i18n::t("connected"), "已连接到 Azure DevOps。");
    host.set_locale("zh-TW");
    assert_eq!(i18n::t("connected"), "已連線到 Azure DevOps。");
}
