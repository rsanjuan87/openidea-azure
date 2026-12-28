mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

const SHA: &str = "4444444444444444444444444444444444444444";

fn answering(pr: String) -> MockHost {
    let host = azure();
    host.on_process("git", |args, _| {
        Ok(if args[0] == "rev-parse" || args[0] == "cat-file" {
            fail("")
        } else {
            ok("")
        })
    });
    host.on_process("az", move |args, _| {
        let line = args.join(" ");
        Ok(ok(&if line.starts_with("repos pr list") {
            format!("[{pr}]")
        } else if line.starts_with("repos pr show") {
            pr.replace("short text", "the whole long text")
        } else if line.starts_with("boards query") {
            r#"[{"id":7,"fields":{"System.Title":"Other thing","System.State":"New","System.WorkItemType":"Task"}}]"#.into()
        } else if line.starts_with("boards work-item show") {
            r#"{"id":7,"fields":{"System.Title":"Other thing"},"relations":[]}"#.into()
        } else if line.starts_with("pipelines runs") {
            let run = format!(r#"{{"id":41,"sourceBranch":"refs/pull/3/merge","sourceVersion":"{SHA}","definition":{{"id":9}}}}"#);
            if line.starts_with("pipelines runs list") { format!("[{run}]") } else { run }
        } else {
            "{}".into()
        }))
    });
    host
}

fn pr() -> String {
    PR.replace("Adds login", "short text")
}

fn act(plugin: &mut AzureRepos, host: &MockHost, page: &Value, action: &str, id: &str) -> Value {
    send(
        plugin,
        host,
        json!({"op":"do","action":action,"id":id,"context":page["context"]}),
    )
}

fn az_runs(host: &MockHost, start: &str) -> Vec<String> {
    runs(host, "az")
        .into_iter()
        .filter(|r| r.contains(start))
        .collect()
}

/// The page of a work item, and then the plugin forgets it (idle reclaim, or
/// another window moved the shared instance to another tab).
#[test]
fn an_action_acts_on_what_the_page_shows_not_on_what_the_plugin_remembers() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let boards = send(&mut plugin, &host, json!({"op":"ready","view":"boards"}));
    let mut fresh = AzureRepos::default();
    host.answer_next_prompt(Some(&["New title"]));
    act(&mut fresh, &host, &boards, "edit-title", "7");
    assert_eq!(az_runs(&host, "boards work-item update").len(), 1);
    assert!(az_runs(&host, "repos pr update").is_empty());
}

#[test]
fn an_action_from_another_repository_does_nothing() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/acme/Other/_git/web")]);
    host.answer_next_prompt(Some(&["ok"]));
    act(&mut plugin, &host, &page, "abandon", "7");
    assert!(az_runs(&host, "repos pr update").is_empty());
}

#[test]
fn an_action_on_an_item_no_longer_listed_does_nothing() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready","view":"boards"}));
    host.answer_next_prompt(Some(&["ok"]));
    act(&mut plugin, &host, &page, "delete", "99");
    assert!(az_runs(&host, "work-item delete").is_empty());
}

#[test]
fn editing_a_description_starts_from_the_whole_text() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    let selected = send(
        &mut plugin,
        &host,
        json!({"op":"select","id":"7","context":page["context"]}),
    );
    assert!(
        selected["detail"]
            .to_string()
            .contains("the whole long text")
    );
    host.answer_next_prompt(Some(&["edited"]));
    act(&mut plugin, &host, &selected, "edit-description", "7");
    assert!(az_runs(&host, "repos pr update")[0].contains("--description=edited"));
}

#[test]
fn preview_apis_are_asked_as_preview() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready","view":"boards"}));
    send(
        &mut plugin,
        &host,
        json!({"op":"select","id":"7","context":page["context"]}),
    );
    assert!(az_runs(&host, "--resource=comments")[0].contains("--api-version=7.1-preview"));
}

#[test]
fn a_fork_is_checked_out_from_the_fork() {
    let fork = r#""forkSource":{"name":"refs/heads/main","repository":{"remoteUrl":"https://dev.azure.com/acme/Web/_git/fork"}},"#;
    let host =
        answering(pr().replace(r#""isDraft":false,"#, &format!(r#""isDraft":false,{fork}"#)));
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    act(&mut plugin, &host, &page, "checkout", "7");
    assert_eq!(
        runs(&host, "git"),
        [
            "fetch https://dev.azure.com/acme/Web/_git/fork refs/heads/feature/x",
            "rev-parse --verify --quiet refs/heads/pr-7",
            "switch -c pr-7 FETCH_HEAD",
        ]
    );
}

#[test]
fn completing_shows_what_will_happen() {
    let host = answering(pr());
    let body =
        azure_repos::prs::completion_summary("Web/api\n#7 T", "main", false, true, Some("hotfix"));
    for part in ["Web/api", "#7 T", "main", "hotfix"] {
        assert!(body.contains(part), "{part} in {body}");
    }
    assert_ne!(
        body,
        azure_repos::prs::completion_summary("Web/api\n#7 T", "main", true, false, Some("hotfix"))
    );
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    for answer in ["no", "yes"] {
        host.answer_next_prompt(Some(&[answer]));
    }
    host.answer_next_prompt(None);
    act(&mut plugin, &host, &page, "complete", "7");
    assert!(
        az_runs(&host, "repos pr update").is_empty(),
        "nothing without the confirmation"
    );
}

#[test]
fn a_value_that_az_would_read_from_a_file_is_refused() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    host.answer_next_prompt(Some(&["@secrets.txt"]));
    act(&mut plugin, &host, &page, "edit-title", "7");
    assert!(az_runs(&host, "repos pr update").is_empty());
}

#[test]
fn several_work_items_are_separate_values() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready"}));
    host.answer_next_prompt(Some(&["12 13"]));
    act(&mut plugin, &host, &page, "add-work-item", "7");
    assert!(az_runs(&host, "work-item add")[0].contains("--work-items 12 13"));
}

#[test]
fn a_validation_run_fetches_its_merge_commit() {
    let host = answering(pr());
    let mut plugin = AzureRepos::default();
    let page = send(&mut plugin, &host, json!({"op":"ready","view":"pipelines"}));
    host.answer_next_prompt(Some(&["ok"]));
    act(&mut plugin, &host, &page, "checkout", "41");
    assert!(
        runs(&host, "git").contains(&"fetch origin refs/pull/3/merge".to_string()),
        "{:?}",
        runs(&host, "git")
    );
}
