mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

fn answering() -> MockHost {
    let host = azure();
    host.on_process("which", |_, _| Ok(ok("/opt/homebrew/bin/az\n")));
    host.on_process("az", |args, _| {
        let line = args.join(" ");
        let out: String = if line.starts_with("account list") {
            r#"[{"user":"eva@acme.com","name":"Tests","isDefault":false},
                {"user":"me@acme.com","name":"Infra","isDefault":false},
                {"user":"me@acme.com","name":"Acme","isDefault":true}]"#
                .into()
        } else if line.starts_with("account show") {
            "\"me@acme.com\"".into()
        } else if line.starts_with("version") {
            r#"{"azure-cli":"2.91.0"}"#.into()
        } else {
            "[]".into()
        };
        Ok(ok(&out))
    });
    host
}

fn open(host: &MockHost, plugin: &mut AzureRepos) -> Value {
    let page = send(plugin, host, json!({"op":"ready"}));
    send(
        plugin,
        host,
        json!({"op":"do","action":"accounts","context":page["context"]}),
    )
}

#[test]
fn the_dialog_groups_subscriptions_by_account_the_active_first() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let dialog = &open(&host, &mut plugin)["dialog"];
    assert_eq!(
        dialog["accounts"],
        json!([
            {"user":"me@acme.com","subscriptions":[{"name":"Acme","active":true},{"name":"Infra","active":false}]},
            {"user":"eva@acme.com","subscriptions":[{"name":"Tests","active":false}]},
        ])
    );
    assert_eq!(dialog["path"], "/opt/homebrew/bin/az");
    assert_eq!(dialog["version"], "2.91.0");
}

#[test]
fn the_dialog_is_sent_once() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = open(&host, &mut plugin);
    let next = send(
        &mut plugin,
        &host,
        json!({"op":"refresh","context":page["context"]}),
    );
    assert!(next["dialog"].is_null());
}

#[test]
fn signing_in_from_the_dialog_opens_the_login() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = open(&host, &mut plugin);
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"add-account","context":page["context"]}),
    );
    assert_eq!(host.terminals().len(), 1);
}

#[test]
fn the_settings_button_shows_where_az_is() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("accounts", &host.invocation(), None)
        .unwrap();
    assert_eq!(runs(&host, "which"), ["az"]);
    assert_eq!(runs(&host, "az").len(), 2, "the accounts and the version");
}

#[test]
fn which_is_an_optional_permission() {
    let manifest = include_str!("../plugin.toml");
    let optional = manifest
        .lines()
        .find(|l| l.starts_with("optional = "))
        .unwrap();
    assert!(optional.contains("process:which") && optional.contains("process:where"));
}

#[test]
fn choosing_az_opens_the_ide_chooser() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"az-path","context":page["context"]}),
    );
    plugin
        .run_command("az-path", &host.invocation(), None)
        .unwrap();
    assert_eq!(host.opened_permissions(), 2);
    let manifest = include_str!("../plugin.toml");
    assert!(manifest.contains("command = \"az-path\""), "no button");
}

#[test]
fn checking_the_connection_answers_with_a_dialog() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("check-connection", &host.invocation(), None)
        .unwrap();
    let shown = host.message_calls();
    assert_eq!(shown.len(), 1);
    assert!(shown[0].title.starts_with('✓'), "{}", shown[0].title);
    assert!(shown[0].body.contains("acme"), "{}", shown[0].body);
}

#[test]
fn a_failed_check_says_why_in_a_dialog() {
    let host = azure();
    host.on_process("az", |_, _| Ok(fail("ERROR: Please run 'az login'")));
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("check-connection", &host.invocation(), None)
        .unwrap();
    let shown = host.message_calls();
    assert!(shown[0].title.starts_with('✗'), "{}", shown[0].title);
    assert!(!shown[0].body.is_empty());
}
