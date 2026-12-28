mod common;

use azure_repos::AzureRepos;
use azure_repos::fix::Fix;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{ViewEvent, Views};
use serde_json::{Value, json};

const VIEW: &str = "azure-setup";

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
        } else if line.starts_with("version") {
            r#"{"azure-cli":"2.91.0"}"#.into()
        } else {
            "[]".into()
        };
        Ok(ok(&out))
    });
    host
}

fn say(host: &MockHost, plugin: &mut AzureRepos, message: Value) -> Value {
    let mut message = message;
    message["view"] = VIEW.into();
    send(plugin, host, message)
}

fn check(host: &MockHost) {
    AzureRepos::default()
        .run_command("check-connection", &host.invocation(), None)
        .unwrap();
}

#[test]
fn the_dialog_lists_accounts_and_nothing_else() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let state = say(&host, &mut plugin, json!({"op":"ready"}));
    assert_eq!(
        state["accounts"],
        json!([
            {"user":"me@acme.com","subscriptions":[{"name":"Acme","active":true},{"name":"Infra","active":false}]},
            {"user":"eva@acme.com","subscriptions":[{"name":"Tests","active":false}]},
        ])
    );
    assert!(state["path"].is_null() && state["check"].is_null() && state["methods"].is_null());
}

#[test]
fn signing_in_from_the_dialog_opens_a_terminal() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let login = json!({"op":"login"}).to_string();
    plugin
        .handle(VIEW, ViewEvent::Message(login), &host.invocation())
        .unwrap();
    assert_eq!(host.terminals()[0].args, ["login", "--use-device-code"]);
}

#[test]
fn the_panel_opens_the_dialog_and_checks_the_connection() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    for action in ["accounts", "check-connection"] {
        send(
            &mut plugin,
            &host,
            json!({"op":"do","action":action,"context":page["context"]}),
        );
    }
    assert_eq!(host.revealed_views(), [VIEW]);
    assert_eq!(host.message_calls().len(), 1);
}

#[test]
fn the_connection_answer_is_green_and_names_the_az_in_use() {
    let host = answering();
    check(&host);
    let shown = host.message_calls();
    assert!(shown[0].title.starts_with('✅'), "{}", shown[0].title);
    for part in ["acme", "2.91.0", "/opt/homebrew/bin/az"] {
        assert!(shown[0].body.contains(part), "{part}: {}", shown[0].body);
    }
}

#[test]
fn downloading_offers_what_the_machine_has_and_runs_it_in_a_terminal() {
    let host = azure();
    host.on_process("brew", |_, _| Ok(ok("Homebrew 4")));
    host.answer_next_prompt(Some(&["brew"]));
    Fix::DownloadAz.run();
    assert_eq!(host.terminals()[0].program, "brew");
    assert_eq!(host.terminals()[0].args, ["install", "azure-cli"]);
}

#[test]
fn downloading_can_open_the_official_page_instead() {
    let host = azure();
    host.answer_next_prompt(Some(&["page"]));
    Fix::DownloadAz.run();
    assert_eq!(
        host.opened_urls(),
        ["https://learn.microsoft.com/cli/azure/install-azure-cli"]
    );
}

#[test]
fn the_settings_are_one_page_without_buttons() {
    let manifest = include_str!("../plugin.toml");
    assert!(!manifest.contains("contributes.settings.pages"));
    assert!(manifest.contains("schema = \"settings.schema.json\""));
}
