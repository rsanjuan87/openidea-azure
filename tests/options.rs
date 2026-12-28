mod common;

use azure_repos::AzureRepos;
use azure_repos::az::AzError;
use azure_repos::fix::{self, Fix};
use azure_repos::i18n;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

fn answering(policy: &'static str) -> MockHost {
    let host = azure();
    host.on_process("git", |args, _| {
        Ok(if args[0] == "rev-parse" {
            fail("")
        } else {
            ok("abc")
        })
    });
    host.on_process("az", move |args, _| {
        let line = args.join(" ");
        Ok(ok(&if line.starts_with("repos pr list") {
            format!("[{PR}]")
        } else if line.starts_with("repos pr show") {
            PR.to_owned()
        } else if line.starts_with("repos pr policy list") {
            format!(r#"[{{"status":"{policy}","configuration":{{"isBlocking":true,"type":{{"displayName":"Build"}}}}}}]"#)
        } else if line.starts_with("account list") {
            r#"[{"user":"me@acme.com","name":"Acme","isDefault":true}]"#.into()
        } else {
            "{}".into()
        }))
    });
    host
}

fn ready(host: &MockHost, plugin: &mut AzureRepos) -> Value {
    send(plugin, host, json!({"op":"ready"}))
}

fn select(host: &MockHost, plugin: &mut AzureRepos, page: &Value) -> Value {
    send(
        plugin,
        host,
        json!({"op":"select","id":"7","context":page["context"]}),
    )
}

fn compared(host: &MockHost) -> usize {
    runs(host, "git")
        .iter()
        .filter(|r| r.starts_with("merge-base"))
        .count()
}

fn updates(host: &MockHost) -> Vec<String> {
    runs(host, "az")
        .into_iter()
        .filter(|r| r.starts_with("repos pr update"))
        .collect()
}

fn answers(host: &MockHost, answers: &[&str]) {
    for answer in answers {
        host.answer_next_prompt(Some(&[answer]));
    }
}

#[test]
fn selecting_a_pull_request_opens_its_changes_once() {
    let host = answering("approved");
    let mut plugin = AzureRepos::default();
    let page = ready(&host, &mut plugin);
    let selected = select(&host, &mut plugin, &page);
    assert_eq!(compared(&host), 1);
    select(&host, &mut plugin, &selected);
    assert_eq!(compared(&host), 1, "the same pull request is not reopened");
}

#[test]
fn opening_changes_on_select_can_be_turned_off() {
    let host = answering("approved");
    host.set_setting("openChangesOnSelect", "false");
    let mut plugin = AzureRepos::default();
    let page = ready(&host, &mut plugin);
    select(&host, &mut plugin, &page);
    assert_eq!(compared(&host), 0);
}

#[test]
fn every_vote_has_an_icon() {
    let host = answering("approved");
    host.set_setting("openChangesOnSelect", "false");
    let mut plugin = AzureRepos::default();
    let page = ready(&host, &mut plugin);
    let page = select(&host, &mut plugin, &page);
    let actions = page["detail"]["actions"].as_array().unwrap();
    for id in [
        "approve",
        "suggest",
        "wait",
        "reject",
        "reset",
        "autocomplete",
        "complete",
    ] {
        let action = actions.iter().find(|a| a["id"] == id).unwrap();
        assert!(!action["icon"].as_str().unwrap().is_empty(), "{id}");
    }
}

#[test]
fn completing_with_checks_pending_offers_auto_complete() {
    let host = answering("running");
    let mut plugin = AzureRepos::default();
    let page = ready(&host, &mut plugin);
    answers(&host, &["auto", "yes", "no", "ok"]);
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"complete","id":"7","context":page["context"]}),
    );
    let update = &updates(&host)[0];
    assert!(
        update.contains("--auto-complete=true") && update.contains("--squash=true"),
        "{update}"
    );
    assert!(!update.contains("--status=completed"), "{update}");
}

#[test]
fn settings_answer_the_completion_questions() {
    let host = answering("approved");
    host.set_setting("completeSquash", "\"yes\"");
    host.set_setting("completeDeleteBranch", "\"no\"");
    let mut plugin = AzureRepos::default();
    let page = ready(&host, &mut plugin);
    answers(&host, &["ok"]);
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"autocomplete","id":"7","context":page["context"]}),
    );
    let update = &updates(&host)[0];
    assert!(
        update.contains("--squash=true") && update.contains("--delete-source-branch=false"),
        "{update}"
    );
}

#[test]
fn the_confirmation_warns_about_what_stands_in_the_way() {
    let _host = azure();
    let warnings = azure_repos::prs::warnings("conflicts", &[-10], false, &["Build".to_owned()]);
    for key in ["conflicts", "vote-rejected"] {
        assert!(
            warnings.iter().any(|w| w.contains(i18n::t(key))),
            "{key} in {warnings:?}"
        );
    }
    assert!(warnings.iter().any(|w| w.contains("Build")));
    assert!(azure_repos::prs::warnings("succeeded", &[10], false, &[]).is_empty());
}

#[test]
fn a_missing_az_offers_to_get_it() {
    let ids: Vec<&str> = fix::for_error(&AzError::Missing)
        .into_iter()
        .map(Fix::id)
        .collect();
    assert_eq!(
        ids,
        [
            "download-az",
            "install-az-brew",
            "install-az-winget",
            "install-az-linux",
            "az-path"
        ]
    );
    let manifest = include_str!("../plugin.toml");
    for id in ids.iter().chain(&["accounts"]) {
        assert!(
            manifest.contains(&format!("id = \"{id}\"")),
            "{id} is not a command"
        );
    }
}

#[test]
fn downloading_az_opens_the_official_page() {
    let host = azure();
    Fix::DownloadAz.run();
    assert_eq!(
        host.opened_urls(),
        ["https://learn.microsoft.com/cli/azure/install-azure-cli"]
    );
}

#[test]
fn the_accounts_command_lists_who_is_signed_in() {
    let host = answering("approved");
    let mut plugin = AzureRepos::default();
    plugin
        .run_command("accounts", &host.invocation(), None)
        .unwrap();
    assert!(
        runs(&host, "az")
            .iter()
            .any(|r| r.starts_with("account list"))
    );
}
