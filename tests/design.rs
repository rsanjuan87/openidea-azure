mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

fn answering() -> MockHost {
    let host = azure();
    host.set_setting("openChangesOnSelect", "false");
    let pr = PR.replace(
        r#""isDraft":false,"#,
        r#""isDraft":false,"creationDate":"2026-12-20T09:00:00Z","#,
    );
    host.on_process("az", move |args, _| {
        let line = args.join(" ");
        Ok(ok(&if line.starts_with("repos pr list") {
            format!("[{pr}]")
        } else if line.starts_with("repos pr show") {
            pr.clone()
        } else if line.contains("pullRequestThreads") {
            r#"{"value":[{"id":3,"status":"active","threadContext":{"filePath":"/a.rs"},"comments":[
                {"author":{"displayName":"Eva Ruiz"},"content":"Why?","commentType":"text"},
                {"author":{"displayName":"Ana"},"content":"Because.","commentType":"text"}]}]}"#
                .into()
        } else if line.starts_with("account show") {
            "\"me@acme.com\"".into()
        } else {
            "[]".into()
        }))
    });
    host
}

fn section<'a>(page: &'a Value, key: &str) -> &'a Value {
    let title = azure_repos::i18n::t(key);
    let sections = page["detail"]["sections"].as_array().unwrap();
    sections
        .iter()
        .find(|s| s["title"] == title)
        .unwrap_or_else(|| panic!("{key} in {sections:?}"))
}

#[test]
fn rows_name_the_person_for_their_avatar() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    assert_eq!(page["items"][0]["person"], "Ana");
    assert!(
        page["items"][0]["subtitle"]
            .as_str()
            .unwrap()
            .contains("2026-12-20")
    );
    let page = send(
        &mut plugin,
        &host,
        json!({"op":"select","id":"7","context":page["context"]}),
    );
    assert_eq!(page["detail"]["person"], "Ana");
    assert_eq!(page["detail"]["chips"], json!(["feature/x", "main"]));
    let reviewer = &section(&page, "sec-reviewers")["rows"][0];
    assert_eq!(
        (reviewer["person"].as_str(), reviewer["title"].as_str()),
        (Some("Luis"), Some("Luis"))
    );
    let thread = &section(&page, "sec-comments")["rows"][0];
    assert_eq!(
        (thread["person"].as_str(), thread["text"].as_str()),
        (Some("Eva Ruiz"), Some("Why?"))
    );
    assert_eq!(thread["meta"], "/a.rs");
    assert_eq!(
        thread["replies"],
        json!([{"person":"Ana","text":"Because."}])
    );
}

#[test]
fn every_panel_shows_who_is_signed_in_asking_once() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    assert_eq!(page["account"], "me@acme.com");
    send(
        &mut plugin,
        &host,
        json!({"op":"refresh","context":page["context"]}),
    );
    let asked = runs(&host, "az")
        .iter()
        .filter(|r| r.starts_with("account show"))
        .count();
    assert_eq!(asked, 1);
}

#[test]
fn the_account_button_lists_the_accounts() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"accounts","context":page["context"]}),
    );
    assert!(
        runs(&host, "az")
            .iter()
            .any(|r| r.starts_with("account list"))
    );
}

#[test]
fn the_settings_are_grouped_under_headings() {
    let schema: Value = serde_json::from_str(include_str!("../settings.schema.json")).unwrap();
    for (key, property) in schema["properties"].as_object().unwrap() {
        assert!(property["group"].is_string(), "{key} has no group");
    }
}
