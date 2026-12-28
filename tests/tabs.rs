mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

const SHA: &str = "4444444444444444444444444444444444444444";

fn answering() -> MockHost {
    let host = azure();
    host.on_process("git", |args, _| {
        Ok(match args[0].as_str() {
            "rev-parse" => fail(""),
            _ => ok(""),
        })
    });
    host.on_process("az", |args, stdin| {
        let line = args.join(" ");
        let run = format!(
            r#"{{"id":41,"buildNumber":"20261228.1","status":"completed","result":"failed","sourceBranch":"refs/heads/main","sourceVersion":"{SHA}","definition":{{"id":9,"name":"CI"}},"requestedFor":{{"displayName":"Ana"}}}}"#
        );
        let _ = stdin;
        Ok(ok(&if line.starts_with("pipelines runs list") {
            format!("[{run}]")
        } else if line.starts_with("pipelines runs show") {
            run
        } else if line.starts_with("pipelines list") {
            r#"[{"id":9,"name":"CI","path":"\\"}]"#.into()
        } else if line.contains("--resource=timeline") {
            r#"{"records":[{"id":"s","type":"Stage","name":"Build","state":"completed","result":"failed","order":1},
                {"id":"j","type":"Job","name":"Linux","state":"completed","result":"failed","order":2,"log":{"id":5}},
                {"id":"ap","type":"Checkpoint.Approval","name":"Deploy","state":"inProgress","order":3}]}"#.into()
        } else if line.contains("--resource=logs") {
            r#"{"count":2,"value":["compiling","error: boom"]}"#.into()
        } else if line.starts_with("boards query") {
            r#"[{"id":12,"fields":{"System.Title":"Fix Login!","System.State":"Active","System.WorkItemType":"Bug","System.AssignedTo":{"displayName":"Ana"}}},
                {"id":13,"fields":{"System.Title":"Docs","System.State":"New","System.WorkItemType":"Task"}}]"#.into()
        } else if line.starts_with("boards work-item show") {
            r#"{"id":12,"fields":{"System.Title":"Fix Login!","System.State":"Active","System.WorkItemType":"Bug","System.Description":"<div>It <b>fails</b> &amp; stops</div>"},"relations":[]}"#.into()
        } else if line.contains("--resource=comments") {
            r#"{"comments":[{"text":"<p>Seen</p>","createdBy":{"displayName":"Eva"}}]}"#.into()
        } else if line.starts_with("repos ref list") {
            format!(r#"[{{"name":"refs/heads/main","objectId":"{SHA}"}},{{"name":"refs/heads/feature/y","objectId":"{SHA}"}}]"#)
        } else if line.contains("--resource=commits") {
            format!(r#"{{"value":[{{"commitId":"{SHA}","comment":"Add thing\n\nbody","author":{{"name":"Ana","date":"2026-12-01T10:00:00Z"}}}}]}}"#)
        } else {
            "{}".into()
        }))
    });
    host
}

fn open(host: &MockHost, plugin: &mut AzureRepos, tab: &str) -> Value {
    send(plugin, host, json!({"op":"ready","view":tab}))
}

fn titles(value: &Value) -> Vec<String> {
    all(value, "title")
}

fn az_line(host: &MockHost, start: &str) -> String {
    let runs = runs(host, "az");
    runs.iter()
        .rfind(|r| r.starts_with(start) || r.contains(start))
        .unwrap_or_else(|| panic!("{start} in {runs:?}"))
        .clone()
}

#[test]
fn pipeline_runs_show_stages_approvals_and_logs() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = open(&host, &mut plugin, "pipelines");
    assert_eq!(
        (
            page["items"][0]["icon"].as_str(),
            page["items"][0]["id"].as_str()
        ),
        (Some("fail"), Some("41"))
    );
    let page = send(
        &mut plugin,
        &host,
        json!({"view":"pipelines","op":"select","id":"41"}),
    );
    let detail = page["detail"].to_string();
    assert!(
        detail.contains("Build") && detail.contains("Linux") && detail.contains(r#""id":"log""#),
        "{detail}"
    );
    assert!(
        detail.contains(r#""id":"approve-run""#) && detail.contains(r#""value":"ap""#),
        "{detail}"
    );
    let page = send(
        &mut plugin,
        &host,
        json!({"view":"pipelines","op":"do","action":"log","id":"41","value":"5"}),
    );
    assert!(page["detail"].to_string().contains("error: boom"));
}

#[test]
fn a_run_checks_out_its_commit_after_confirming() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    open(&host, &mut plugin, "pipelines");
    host.answer_next_prompt(Some(&["ok"]));
    send(
        &mut plugin,
        &host,
        json!({"view":"pipelines","op":"do","action":"checkout","id":"41"}),
    );
    assert!(
        runs(&host, "git").contains(&format!("switch --detach {SHA}")),
        "{:?}",
        runs(&host, "git")
    );
}

#[test]
fn approving_a_deployment_sends_the_approval_on_stdin() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    open(&host, &mut plugin, "pipelines");
    host.answer_next_prompt(Some(&["ok"]));
    send(
        &mut plugin,
        &host,
        json!({"view":"pipelines","op":"do","action":"approve-run","id":"41","value":"ap"}),
    );
    let line = az_line(&host, "--resource=approvals");
    assert!(
        line.contains("--http-method=PATCH") && line.contains("--in-file=/dev/stdin"),
        "{line}"
    );
}

#[test]
fn work_items_form_a_board_and_move_between_columns() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    open(&host, &mut plugin, "boards");
    let page = send(
        &mut plugin,
        &host,
        json!({"view":"boards","op":"filter","value":"board"}),
    );
    assert_eq!(page["board"], json!(["New", "Active"]));
    assert_eq!(titles(&page["items"])[0], "#12 Fix Login!");
    send(
        &mut plugin,
        &host,
        json!({"view":"boards","op":"do","action":"move","id":"13","value":"Active"}),
    );
    let line = az_line(&host, "boards work-item update");
    assert!(
        line.contains("--id=13") && line.contains("--state=Active"),
        "{line}"
    );
}

#[test]
fn a_work_item_shows_its_text_without_html() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    open(&host, &mut plugin, "boards");
    let page = send(
        &mut plugin,
        &host,
        json!({"view":"boards","op":"select","id":"12"}),
    );
    let detail = page["detail"].to_string();
    assert!(
        detail.contains("It fails & stops") && detail.contains("Eva") && detail.contains("Seen"),
        "{detail}"
    );
}

#[test]
fn a_work_item_without_a_branch_offers_to_create_one() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    open(&host, &mut plugin, "boards");
    host.answer_next_prompt(Some(&["12-fix-login"]));
    send(
        &mut plugin,
        &host,
        json!({"view":"boards","op":"do","action":"checkout","id":"12"}),
    );
    assert!(
        runs(&host, "git").contains(&"switch -c 12-fix-login".to_string()),
        "{:?}",
        runs(&host, "git")
    );
}

#[test]
fn code_lists_branches_and_commits_to_check_out() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    let page = open(&host, &mut plugin, "code");
    assert_eq!(titles(&page["items"]), ["main", "feature/y"]);
    send(
        &mut plugin,
        &host,
        json!({"view":"code","op":"do","action":"checkout","id":"feature/y"}),
    );
    assert!(
        runs(&host, "git").contains(&"switch -c feature/y --track origin/feature/y".to_string())
    );
    let page = send(
        &mut plugin,
        &host,
        json!({"view":"code","op":"filter","value":"commits"}),
    );
    assert_eq!(titles(&page["items"]), ["Add thing"]);
    host.answer_next_prompt(Some(&["ok"]));
    send(
        &mut plugin,
        &host,
        json!({"view":"code","op":"do","action":"checkout","id":SHA}),
    );
    assert!(runs(&host, "git").contains(&format!("switch --detach {SHA}")));
}

#[test]
fn a_branch_name_that_is_an_option_is_refused() {
    let host = answering();
    let mut plugin = AzureRepos::default();
    open(&host, &mut plugin, "code");
    send(
        &mut plugin,
        &host,
        json!({"view":"code","op":"do","action":"checkout","id":"--force"}),
    );
    assert!(runs(&host, "git").is_empty());
}
