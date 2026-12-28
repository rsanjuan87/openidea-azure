mod common;

use azure_repos::AzureRepos;
use azure_repos::az::AzError;
use azure_repos::i18n;
use common::*;
use openidea_plugin::mock::MockHost;
use serde_json::{Value, json};

/// Answers `az` by the command it gets: pull request 7 and what hangs off it.
fn answering(host: &MockHost, pr: String) {
    host.on_process("az", move |args, _| {
        let line = args.join(" ");
        Ok(ok(&if line.starts_with("repos pr list") {
            format!("[{pr}]")
        } else if line.starts_with("repos pr show") {
            pr.clone()
        } else if line.starts_with("repos pr policy list") {
            r#"[{"status":"rejected","configuration":{"isBlocking":true,"type":{"displayName":"Build"}}}]"#.into()
        } else if line.starts_with("repos pr work-item list") {
            r#"[{"id":4012,"fields":{"System.Title":"Login"}}]"#.into()
        } else if line.contains("pullRequestThreads") {
            r#"{"value":[{"id":3,"status":"active","comments":[{"author":{"displayName":"Eva"},"content":"Why?","commentType":"text"}]},
                        {"id":4,"comments":[{"author":{"displayName":"x"},"content":"pushed","commentType":"system"}]}]}"#.into()
        } else if line.starts_with("account show") {
            "\"me@acme.com\"".into()
        } else {
            "{}".into()
        }))
    });
}

fn conflicting() -> String {
    PR.replace(
        r#""isDraft":false,"#,
        r#""isDraft":false,"mergeStatus":"conflicts","status":"active","#,
    )
}

#[test]
fn lists_pull_requests_with_state_icons() {
    let host = azure();
    answering(&host, conflicting());
    let page = send(&mut AzureRepos::default(), &host, json!({"op":"ready"}));
    assert_eq!(
        all(&page["tabs"], "id"),
        ["prs", "pipelines", "boards", "code"]
    );
    let item = &page["items"][0];
    assert_eq!(
        (item["id"].as_str(), item["icon"].as_str()),
        (Some("7"), Some("pr-open"))
    );
    assert_eq!(all(&item["marks"], "icon"), ["conflict", "ok"]);
    assert_eq!(item["subtitle"], "feature/x → main · Ana");
    assert!(page["detail"].is_null());
    assert!(
        !item["checkout"].as_str().unwrap().is_empty(),
        "the row offers checkout"
    );
}

#[test]
fn a_draft_shows_its_own_icon() {
    let host = azure();
    answering(&host, PR.replace(r#""isDraft":false"#, r#""isDraft":true"#));
    let page = send(&mut AzureRepos::default(), &host, json!({"op":"ready"}));
    assert_eq!(page["items"][0]["icon"], "pr-draft");
}

#[test]
fn selecting_a_pull_request_fills_the_detail_panel() {
    let host = azure();
    answering(&host, conflicting());
    let mut plugin = AzureRepos::default();
    send(&mut plugin, &host, json!({"op":"ready"}));
    let page = send(&mut plugin, &host, json!({"op":"select","id":"7"}));
    let detail = &page["detail"];
    assert_eq!(page["selected"], "7");
    assert_eq!(all(&detail["marks"], "icon")[0], "conflict");
    let titles = all(&detail["sections"], "title");
    for key in [
        "sec-checks",
        "sec-reviewers",
        "sec-work-items",
        "sec-comments",
        "sec-description",
    ] {
        assert!(
            titles.contains(&i18n::t(key).to_string()),
            "{key} in {titles:?}"
        );
    }
    let text = detail.to_string();
    assert!(
        text.contains("Build")
            && text.contains("Luis")
            && text.contains("#4012 Login")
            && text.contains("Why?")
    );
    assert!(!text.contains("pushed"), "system threads are left out");
    for action in [
        "checkout",
        "show-changes",
        "approve",
        "reject",
        "complete",
        "comment",
        "browser",
        "copy-link",
    ] {
        assert!(
            all(&detail["actions"], "id").iter().any(|a| a == action),
            "{action}"
        );
    }
}

#[test]
fn the_checkout_button_switches_branch() {
    let host = azure();
    answering(&host, conflicting());
    host.on_process("git", |_, _| Ok(ok("")));
    let mut plugin = AzureRepos::default();
    send(&mut plugin, &host, json!({"op":"ready"}));
    send(
        &mut plugin,
        &host,
        json!({"op":"do","action":"checkout","id":"7"}),
    );
    assert_eq!(
        runs(&host, "git")[0],
        "fetch origin +refs/heads/feature/x:refs/remotes/origin/feature/x"
    );
    assert!(runs(&host, "git").contains(&"switch feature/x".to_string()));
}

#[test]
fn filters_ask_azure_for_the_signed_in_person() {
    let host = azure();
    answering(&host, conflicting());
    let mut plugin = AzureRepos::default();
    send(&mut plugin, &host, json!({"op":"ready"}));
    for (filter, expected) in [
        ("mine", "--creator=me@acme.com"),
        ("review", "--reviewer=me@acme.com"),
        ("completed", "--status=completed"),
    ] {
        let page = send(&mut plugin, &host, json!({"op":"filter","value":filter}));
        let last = runs(&host, "az")
            .into_iter()
            .rfind(|r| r.starts_with("repos pr list"))
            .unwrap();
        assert!(last.contains(expected), "{last}");
        assert!(
            page["filters"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["id"] == filter && f["active"] == true)
        );
    }
}

#[test]
fn a_failure_is_shown_with_the_commands_that_fix_it() {
    let host = azure();
    host.on_process("az", |_, _| Ok(fail("Please run 'az login'")));
    let page = send(&mut AzureRepos::default(), &host, json!({"op":"ready"}));
    let message = page["message"].as_str().unwrap();
    assert!(message.starts_with(&i18n::explain(&AzError::NotLoggedIn("x".into()))[..10]));
    assert_eq!(
        all(&page["commands"], "line"),
        ["az login --use-device-code", "az login"]
    );
}

#[test]
fn says_when_there_is_no_azure_remote() {
    let host = azure();
    host.set_vcs_remotes(&[("origin", "https://github.com/a/b.git")]);
    let page = send(&mut AzureRepos::default(), &host, json!({"op":"ready"}));
    assert_eq!(page["message"], Value::from(i18n::t("no-azure-remote")));
}

#[test]
fn palette_commands_act_on_the_pull_request_selected_in_the_page() {
    use openidea_plugin::Plugin;
    let host = azure();
    answering(&host, conflicting());
    host.on_process("git", |_, _| Ok(ok("")));
    let mut plugin = AzureRepos::default();
    send(&mut plugin, &host, json!({"op":"ready"}));
    send(&mut plugin, &host, json!({"op":"select","id":"7"}));
    plugin
        .run_command("checkout", &host.invocation(), None)
        .unwrap();
    assert!(runs(&host, "git").contains(&"switch feature/x".to_string()));
}

#[test]
fn the_actions_of_a_pull_request_are_grouped_in_menus() {
    let host = azure();
    answering(&host, conflicting());
    let mut plugin = AzureRepos::default();
    send(&mut plugin, &host, json!({"op":"ready"}));
    let page = send(&mut plugin, &host, json!({"op":"select","id":"7"}));
    let actions = page["detail"]["actions"].as_array().unwrap();
    let in_group = |group: &str| -> Vec<&str> {
        let wanted = if group.is_empty() { "" } else { i18n::t(group) };
        let found = actions
            .iter()
            .filter(|a| a["group"].as_str() == Some(wanted));
        found.map(|a| a["id"].as_str().unwrap()).collect()
    };
    assert_eq!(in_group(""), ["checkout", "show-changes", "comment"]);
    assert_eq!(
        in_group("menu-vote"),
        ["approve", "suggest", "wait", "reject", "reset"]
    );
    assert_eq!(
        in_group("menu-complete"),
        ["autocomplete", "complete", "bypass"]
    );
    assert_eq!(
        in_group("menu-add"),
        ["add-reviewer", "add-work-item", "add-label"]
    );
    assert!(in_group("menu-more").contains(&"abandon"));
    let dangerous: Vec<&str> = actions
        .iter()
        .filter(|a| a["danger"] == true)
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(dangerous, ["reject", "bypass", "abandon"]);
}
