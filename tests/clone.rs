mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{ViewEvent, Views};
use serde_json::{Value, json};

fn send(host: &MockHost, message: &str) {
    AzureRepos::default()
        .handle(
            "cloneSources/azure",
            ViewEvent::Message(message.into()),
            &host.invocation(),
        )
        .unwrap();
}

fn replies(host: &MockHost) -> Vec<Value> {
    host.view_messages()
        .into_iter()
        .map(|(view, text)| {
            assert_eq!(view, "cloneSources/azure");
            serde_json::from_str(&text).unwrap()
        })
        .collect()
}

fn without_project() -> MockHost {
    let host = host();
    host.set_project_root(None);
    host
}

#[test]
fn lists_the_organization_repositories_sorted() {
    let host = without_project();
    host.set_setting("organization", "\"acme\"");
    host.on_process("az", |_, _| {
        Ok(ok(r#"{"value":[
            {"name":"web","remoteUrl":"https://u/web","project":{"name":"B"}},
            {"name":"api","remoteUrl":"https://u/api","project":{"name":"B"}},
            {"name":"zed","remoteUrl":"https://u/zed","project":{"name":"A"}}]}"#))
    });
    send(&host, r#"{"op":"list"}"#);
    assert_eq!(
        runs(&host, "az"),
        [
            "devops invoke --area=git --resource=repositories --organization=https://dev.azure.com/acme --api-version=7.1 --output json"
        ]
    );
    assert_eq!(
        replies(&host),
        [json!({"op":"repos","items":[
            {"project":"A","name":"zed","url":"https://u/zed"},
            {"project":"B","name":"api","url":"https://u/api"},
            {"project":"B","name":"web","url":"https://u/web"}]})]
    );
}

#[test]
fn answers_with_the_reason_when_it_cannot_list() {
    let host = without_project();
    send(&host, r#"{"op":"list"}"#);
    assert!(host.process_runs().is_empty());
    host.set_setting("organization", "\"acme\"");
    host.on_process("az", |_, _| Ok(fail("Please run 'az login'")));
    send(&host, r#"{"op":"list"}"#);
    let replies = replies(&host);
    assert_eq!(replies.len(), 2);
    assert!(replies.iter().all(|r| r["op"] == "error"));
    assert!(replies[1]["text"].as_str().unwrap().contains("az login"));
}

#[test]
fn ignores_what_it_does_not_understand() {
    let host = without_project();
    send(&host, "not json");
    send(&host, r#"{"op":"other"}"#);
    assert!(host.view_messages().is_empty());
}

#[test]
fn the_clone_page_can_install_the_extension_and_list_again() {
    let host = without_project();
    host.set_setting("organization", "\"acme\"");
    let installed = std::cell::Cell::new(false);
    host.on_process("az", move |args, _| {
        Ok(match args[0].as_str() {
            "extension" => {
                installed.set(true);
                ok("")
            }
            _ if installed.get() => ok(r#"{"value":[]}"#),
            _ => fail("requires the extension azure-devops"),
        })
    });
    send(&host, r#"{"op":"list"}"#);
    send(&host, r#"{"op":"install"}"#);
    let replies = replies(&host);
    assert_eq!(replies[0]["install"], true);
    assert_eq!(replies[1], json!({"op":"repos","items":[]}));
    assert!(runs(&host, "az").contains(&"extension add --name azure-devops".to_string()));
}

#[test]
fn the_clone_page_gets_the_commands_to_copy() {
    let host = without_project();
    host.set_setting("organization", "\"acme\"");
    host.on_process("az", |_, _| Ok(fail("Please run 'az login'")));
    send(&host, r#"{"op":"list"}"#);
    let commands = &replies(&host)[0]["commands"];
    assert_eq!(commands[0]["id"], "login-device");
    assert_eq!(commands[0]["line"], "az login --use-device-code");
    send(&host, r#"{"op":"copy","id":"login-device"}"#);
    assert_eq!(
        host.clipboard().as_deref(),
        Some("az login --use-device-code")
    );
}
