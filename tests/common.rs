#![allow(dead_code)]
use openidea_plugin::ProcessOutput;
use openidea_plugin::mock::MockHost;

pub const CAPS: &[&str] = &[
    "process:az",
    "process:git",
    "process:security",
    "process:which",
    "process:where",
    "process:brew",
    "process:winget",
    "process:python3",
    "clipboard",
    "vcs.read",
    "vcs.write",
    "project.read",
];

pub const PR: &str = r#"{"pullRequestId":7,"title":"Add login","sourceRefName":"refs/heads/feature/x",
"targetRefName":"refs/heads/main","createdBy":{"displayName":"Ana"},"isDraft":false,
"description":"Adds login","lastMergeSourceCommit":{"commitId":"aaaa"},
"lastMergeTargetCommit":{"commitId":"bbbb"},"reviewers":[{"displayName":"Luis","vote":10}],
"repository":{"webUrl":"https://dev.azure.com/acme/Web/_git/api"}}"#;

pub fn host() -> MockHost {
    MockHost::install().with_capabilities(CAPS)
}

pub fn ok(stdout: &str) -> ProcessOutput {
    ProcessOutput {
        status: Some(0),
        stdout: stdout.into(),
        stderr: String::new(),
    }
}

pub fn fail(stderr: &str) -> ProcessOutput {
    ProcessOutput {
        status: Some(1),
        stdout: String::new(),
        stderr: stderr.into(),
    }
}

/// Arguments of every `program` run, joined with spaces.
pub fn runs(host: &MockHost, program: &str) -> Vec<String> {
    host.process_runs()
        .iter()
        .filter(|r| r.program == program)
        .map(|r| r.args.join(" "))
        .collect()
}

use azure_repos::AzureRepos;
use openidea_plugin::views::{ViewEvent, Views};
use serde_json::Value;

/// The panel a message goes to when it names none.
pub const VIEW: &str = "prs";

/// A project whose `origin` is the Azure repository acme/Web/api.
pub fn azure() -> MockHost {
    let host = host();
    host.set_project_root(Some("/work/api"));
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/acme/Web/_git/api")]);
    host
}

/// Sends a message of a panel's page and returns the state the plugin answered.
pub fn send(plugin: &mut AzureRepos, host: &MockHost, message: Value) -> Value {
    let view = message["view"]
        .as_str()
        .or_else(|| message["context"]["tab"].as_str())
        .unwrap_or(VIEW)
        .to_owned();
    plugin
        .handle(
            &view,
            ViewEvent::Message(message.to_string()),
            &host.invocation(),
        )
        .unwrap();
    let (answered, text) = host
        .view_messages()
        .pop()
        .expect("the plugin answered nothing");
    assert_eq!(answered, view);
    serde_json::from_str(&text).unwrap()
}

/// The `field` of every entry of the array `value`.
pub fn all(value: &Value, field: &str) -> Vec<String> {
    let entries = value.as_array().cloned().unwrap_or_default();
    entries
        .iter()
        .map(|e| e[field].as_str().unwrap_or_default().to_owned())
        .collect()
}
