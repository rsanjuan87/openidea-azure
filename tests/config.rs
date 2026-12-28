mod common;

use azure_repos::az::AzError;
use azure_repos::config::{Config, effective, normalize_organization};
use azure_repos::remote::AzureRepo;
use azure_repos::{AzureRepos, i18n};
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;

#[test]
fn accepts_an_organization_name_or_url() {
    let url = Some("https://dev.azure.com/acme".to_string());
    assert_eq!(normalize_organization("acme"), url);
    assert_eq!(normalize_organization(" https://dev.azure.com/acme/ "), url);
    assert_eq!(normalize_organization("https://acme.visualstudio.com"), url);
    assert_eq!(normalize_organization(""), None);
    assert_eq!(normalize_organization("https://example.com/x"), None);
}

#[test]
fn the_remote_wins_over_settings() {
    let host = host();
    host.set_setting("organization", "\"other\"");
    host.set_setting("project", "\"Other\"");
    let remote = AzureRepo {
        organization: "https://dev.azure.com/acme".into(),
        project: "Web".into(),
        repository: "api".into(),
    };
    assert_eq!(effective(Some(remote)).project.as_deref(), Some("Web"));
    assert_eq!(
        effective(None),
        Config {
            organization: Some("https://dev.azure.com/other".into()),
            project: Some("Other".into()),
            repository: None
        }
    );
}

/// Runs the check as the settings button does and returns what the dialog shows.
fn checked(host: &MockHost) -> serde_json::Value {
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("check-connection", &host.invocation(), None)
        .unwrap();
    let ready = serde_json::json!({"view": "azure-setup", "op": "ready"});
    send(&mut plugin, host, ready)
}

#[test]
fn check_connection_asks_for_the_organization_first() {
    let host = host();
    host.on_process("az", |_, _| Ok(ok("{}")));
    let check = checked(&host)["check"].clone();
    assert_eq!(check["ok"], false);
    assert_eq!(check["text"], i18n::t("no-organization"));
}

#[test]
fn check_connection_lists_projects() {
    let host = host();
    host.set_setting("organization", "\"acme\"");
    host.on_process("az", |_, _| Ok(ok("{\"value\":[]}")));
    assert_eq!(checked(&host)["check"]["ok"], true);
    let listed = "devops project list --organization=https://dev.azure.com/acme --output json";
    assert!(runs(&host, "az").iter().any(|r| r == listed));
}

#[test]
fn every_error_says_what_to_do_in_every_language() {
    let host = host();
    for tag in ["en", "es", "zh-CN"] {
        host.set_locale(tag);
        let all = [
            AzError::Missing,
            AzError::NoExtension,
            AzError::NotLoggedIn(String::new()),
            AzError::Restricted,
        ];
        let texts: std::collections::BTreeSet<String> = all.iter().map(i18n::explain).collect();
        assert_eq!(texts.len(), 4, "{tag}");
        assert!(texts.iter().all(|t| !t.is_empty()));
        assert!(
            i18n::explain(&AzError::NoExtension).contains("az extension add --name azure-devops")
        );
        assert!(i18n::explain(&AzError::NotLoggedIn(String::new())).contains("az login"));
    }
}

#[test]
fn login_opens_a_terminal() {
    let host = host();
    AzureRepos::default()
        .run_command("login", &host.invocation(), None)
        .unwrap();
    assert_eq!(host.terminals().len(), 1);
}

#[test]
fn device_code_login_works_without_a_browser() {
    let host = host();
    AzureRepos::default()
        .run_command("login-device", &host.invocation(), None)
        .unwrap();
    assert_eq!(host.terminals()[0].args, ["login", "--use-device-code"]);
}

#[test]
fn errors_name_the_machine_of_the_project() {
    let host = host();
    for (tag, words) in [
        ("en", "where the project is"),
        ("es", "donde está el proyecto"),
        ("zh", "项目所在"),
    ] {
        host.set_locale(tag);
        for error in [
            AzError::Missing,
            AzError::NoExtension,
            AzError::NotLoggedIn(String::new()),
        ] {
            assert!(i18n::explain(&error).contains(words), "{tag} {error:?}");
        }
    }
}

#[test]
fn a_missing_extension_offers_to_install_it() {
    let host = host();
    host.set_setting("organization", "\"acme\"");
    host.on_process("az", |_, _| {
        Ok(fail("The command requires the extension azure-devops."))
    });
    assert_eq!(checked(&host)["check"]["fix"], "extension");
    let mut plugin = AzureRepos::default();
    let install = serde_json::json!({"view": "azure-setup", "op": "extension"});
    assert_eq!(send(&mut plugin, &host, install)["job"]["running"], true);

    AzureRepos::default()
        .run_command("install-extension", &host.invocation(), None)
        .unwrap();
    assert_eq!(
        host.terminals()[0].args,
        ["extension", "add", "--name", "azure-devops"]
    );
}
