mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

const VIEW: &str = "azure-setup";
const ACCOUNTS: &str = "azure-accounts";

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

/// A machine without `az`, with Homebrew.
fn bare() -> MockHost {
    let host = azure();
    host.on_process("az", |_, _| {
        Err(openidea_plugin::Error::NotFound(
            "az was not found on PATH".into(),
        ))
    });
    host.on_process("brew", |_, _| Ok(ok("Homebrew 4")));
    host
}

fn say(host: &MockHost, plugin: &mut AzureRepos, message: Value) -> Value {
    let mut message = message;
    message["view"] = VIEW.into();
    send(plugin, host, message)
}

fn say_accounts(host: &MockHost, plugin: &mut AzureRepos, message: Value) -> Value {
    let mut message = message;
    message["view"] = ACCOUNTS.into();
    send(plugin, host, message)
}

#[test]
fn the_dialog_shows_the_az_in_use_and_the_accounts() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let state = say(&host, &mut plugin, json!({"op":"ready"}));
    assert_eq!(state["path"], "/opt/homebrew/bin/az");
    assert_eq!(state["version"], "2.91.0");
    assert_eq!(state["methods"], json!([]), "nothing to download");
    assert_eq!(
        state["accounts"],
        json!([
            {"user":"me@acme.com","subscriptions":[{"name":"Acme","active":true},{"name":"Infra","active":false}]},
            {"user":"eva@acme.com","subscriptions":[{"name":"Tests","active":false}]},
        ])
    );
}

#[test]
fn accounts_and_the_cli_have_their_own_dialog() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    for command in ["accounts", "setup"] {
        plugin
            .run_command(command, &host.invocation(), None)
            .unwrap();
    }
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"accounts","context":page["context"]}),
    );
    assert_eq!(host.revealed_views(), [ACCOUNTS, VIEW, ACCOUNTS]);
    assert_eq!(
        say(&host, &mut plugin, json!({"op":"ready"}))["section"],
        "cli"
    );
    let accounts = say_accounts(&host, &mut plugin, json!({"op":"ready"}));
    assert_eq!(accounts["section"], "accounts");
}

#[test]
fn check_connection_opens_the_dialog_and_answers_there() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("check-connection", &host.invocation(), None)
        .unwrap();
    assert_eq!(host.revealed_views(), [VIEW]);
    let state = say(&host, &mut plugin, json!({"op":"ready"}));
    assert_eq!(state["check"]["ok"], true);
    assert!(state["check"]["text"].as_str().unwrap().contains("acme"));
}

#[test]
fn a_missing_az_offers_the_ways_to_get_it() {
    let host = bare();
    let mut plugin = AzureRepos::default();
    let state = say(&host, &mut plugin, json!({"op":"ready"}));
    assert!(state["version"].is_null());
    assert_eq!(state["methods"][0]["id"], "brew");
    assert_eq!(state["methods"][0]["line"], "brew install azure-cli");
}

#[test]
fn installing_runs_in_the_dialog_and_shows_its_output() {
    let host = bare();
    let mut plugin = AzureRepos::default();
    say(&host, &mut plugin, json!({"op":"ready"}));
    let state = say(&host, &mut plugin, json!({"op":"install","value":"brew"}));
    assert_eq!(state["job"]["running"], true);
    let state = say(&host, &mut plugin, json!({"op":"poll"}));
    assert!(state["job"]["log"].as_str().unwrap().contains("brew"));
}

#[test]
fn only_offered_methods_can_be_installed() {
    let host = bare();
    let mut plugin = AzureRepos::default();
    say(&host, &mut plugin, json!({"op":"ready"}));
    let state = say(&host, &mut plugin, json!({"op":"install","value":"winget"}));
    assert!(state["job"].is_null());
}

#[test]
fn signing_in_happens_in_the_dialog() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    say_accounts(&host, &mut plugin, json!({"op":"ready"}));
    let state = say_accounts(&host, &mut plugin, json!({"op":"login"}));
    assert_eq!(state["job"]["running"], true);
    assert!(
        host.terminals().is_empty(),
        "the Settings window shows none"
    );
    let state = say_accounts(&host, &mut plugin, json!({"op":"cancel"}));
    assert!(state["job"].is_null());
}

#[test]
fn the_manifest_declares_the_dialog_and_the_settings_buttons() {
    let manifest = include_str!("../plugin.toml");
    assert!(manifest.contains("[[contributes.dialogs]]") && manifest.contains("app/setup.html"));
    assert!(
        !manifest.contains("command = \"download-az\""),
        "download lives in the dialog"
    );
}

#[test]
fn the_plugin_runs_no_interpreter() {
    let manifest = include_str!("../plugin.toml");
    assert!(
        !manifest.contains("process:python"),
        "az is installed by a package manager"
    );
}

#[test]
fn the_about_dialog_shows_the_disclaimer_and_the_donation_links() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("about", &host.invocation(), None)
        .unwrap();
    assert_eq!(host.revealed_views(), ["azure-about"]);
    let state = send(
        &mut plugin,
        &host,
        json!({"op":"ready","view":"azure-about"}),
    );
    assert_eq!(state["section"], "about");
    let disclaimer = state["labels"]["disclaimer"].as_str().unwrap();
    assert!(disclaimer.contains("Microsoft") && disclaimer.contains("as is"));
    let donations: Vec<_> = state["donations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["id"].as_str().unwrap(), d["url"].as_str().unwrap()))
        .collect();
    assert_eq!(
        donations,
        [
            ("sponsors", "https://github.com/sponsors/rsanjuan87"),
            ("paypal", "https://paypal.me/rsanjuan87"),
        ]
    );
    // The codes of the README are the ones the dialog draws.
    let readme = include_str!("../README.md");
    for (at, file) in [
        include_str!("../docs/qr-sponsors.svg"),
        include_str!("../docs/qr-paypal.svg"),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(state["donations"][at]["qr"], file.trim_end());
    }
    assert!(readme.contains("docs/qr-sponsors.svg") && readme.contains("docs/qr-paypal.svg"));
    assert!(
        runs(&host, "az").is_empty(),
        "nothing to ask the CLI to show a text"
    );

    let state = send(
        &mut plugin,
        &host,
        json!({"op":"copy","value":"paypal","view":"azure-about"}),
    );
    assert_eq!(state["copied"], "paypal");
    assert_eq!(
        host.clipboard().as_deref(),
        Some("https://paypal.me/rsanjuan87")
    );
}

#[test]
fn the_settings_offer_the_about_dialog() {
    let manifest = include_str!("../plugin.toml");
    assert!(manifest.contains("id = \"azure-about\""));
    assert!(manifest.contains("command = \"about\""));
}
