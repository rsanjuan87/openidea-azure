mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::Views;

const SOURCE: &str = "1111111111111111111111111111111111111111";
const TARGET: &str = "2222222222222222222222222222222222222222";
const BASE: &str = "3333333333333333333333333333333333333333";

/// A host with the panel loaded and showing pull request 7 as `pr`.
fn loaded(pr: &str) -> (MockHost, AzureRepos) {
    let host = host();
    host.set_project_root(Some("/work/api"));
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/acme/Web/_git/api")]);
    let list = format!("[{pr}]");
    host.on_process("az", move |args, _| {
        Ok(match args.get(2).map(String::as_str) {
            Some("checkout") => fail("error: Your local changes would be overwritten"),
            _ => ok(&list),
        })
    });
    let mut plugin = AzureRepos::default();
    plugin
        .render("pull-requests", None, &host.invocation())
        .unwrap();
    (host, plugin)
}

fn pr() -> String {
    PR.replace("aaaa", SOURCE).replace("bbbb", TARGET)
}

fn invoke(plugin: &mut AzureRepos, host: &MockHost, command: &str) {
    plugin
        .run_command(command, &host.invocation(), Some("pr:7"))
        .unwrap();
}

#[test]
fn show_changes_compares_against_the_merge_base() {
    let (host, mut plugin) = loaded(&pr());
    host.on_process("git", |_, _| Ok(ok(&format!("{BASE}\n"))));
    invoke(&mut plugin, &host, "show-changes");
    assert_eq!(
        runs(&host, "git"),
        [
            "fetch origin refs/heads/main refs/heads/feature/x".to_string(),
            format!("merge-base {TARGET} {SOURCE}")
        ]
    );
    let comparison = &host.revision_comparisons()[0];
    assert_eq!(
        (comparison.left.as_str(), comparison.right.as_str()),
        (BASE, SOURCE)
    );
}

#[test]
fn show_changes_explains_missing_commits() {
    let (host, mut plugin) = loaded(&pr());
    host.on_process("git", |_, _| Ok(fail("fatal: Not a valid commit name")));
    invoke(&mut plugin, &host, "show-changes");
    assert!(host.revision_comparisons().is_empty());
    assert!(
        host.notifications()[0]
            .body
            .contains("Not a valid commit name")
    );

    let (host, mut plugin) =
        loaded(&PR.replace(r#""lastMergeSourceCommit":{"commitId":"aaaa"},"#, ""));
    invoke(&mut plugin, &host, "show-changes");
    assert!(host.revision_comparisons().is_empty());
    assert_eq!(host.notifications().len(), 1);
    assert!(runs(&host, "git").is_empty());
}

/// Makes `git` succeed except for the commands starting with one of `failing`.
fn git_fails(host: &MockHost, failing: &'static [&'static str]) {
    host.on_process("git", move |args, _| {
        Ok(
            match failing.iter().any(|f| args.join(" ").starts_with(f)) {
                true => fail("error: Your local changes would be overwritten"),
                false => ok(""),
            },
        )
    });
}

#[test]
fn checkout_creates_a_tracking_branch_from_the_azure_remote() {
    let (host, mut plugin) = loaded(&pr());
    host.set_vcs_remotes(&[
        ("origin", "https://github.com/a/b.git"),
        ("azure", "https://dev.azure.com/acme/Web/_git/api"),
    ]);
    git_fails(&host, &["rev-parse"]);
    invoke(&mut plugin, &host, "checkout");
    assert_eq!(
        runs(&host, "git"),
        [
            "fetch azure +refs/heads/feature/x:refs/remotes/azure/feature/x",
            "rev-parse --verify --quiet refs/heads/feature/x",
            "switch -c feature/x --track azure/feature/x",
        ]
    );
    assert!(host.notifications()[0].body.contains("feature/x"));
    assert!(!host.tasks().is_empty(), "slow calls run in a task");
}

#[test]
fn checkout_fast_forwards_an_existing_branch() {
    let (host, mut plugin) = loaded(&pr());
    git_fails(&host, &[]);
    invoke(&mut plugin, &host, "checkout");
    assert_eq!(
        runs(&host, "git")[2..],
        ["switch feature/x", "merge --ff-only origin/feature/x"]
    );
}

#[test]
fn checkout_stops_at_the_first_failure() {
    let (host, mut plugin) = loaded(&pr());
    git_fails(&host, &["switch"]);
    invoke(&mut plugin, &host, "checkout");
    assert_eq!(
        runs(&host, "git").last().unwrap(),
        "switch feature/x",
        "no merge after a failed switch"
    );
    let notifications = host.notifications();
    assert_eq!(notifications.len(), 1);
    assert!(notifications[0].body.contains("would be overwritten"));
}

#[test]
fn a_branch_that_looks_like_an_option_is_refused() {
    let (host, mut plugin) = loaded(&pr().replace("refs/heads/feature/x", "refs/heads/--force"));
    git_fails(&host, &[]);
    invoke(&mut plugin, &host, "checkout");
    assert!(runs(&host, "git").is_empty());
    assert_eq!(host.notifications().len(), 1);
}

#[test]
fn another_project_never_acts_on_the_previous_list() {
    let (host, mut plugin) = loaded(&pr());
    host.set_project_root(Some("/work/other"));
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/zeta/Ops/_git/tools")]);
    answer(&host, &[Some("ok")]);
    invoke(&mut plugin, &host, "approve");
    let vote = runs(&host, "az")
        .into_iter()
        .find(|r| r.contains("set-vote"))
        .unwrap();
    assert!(
        vote.contains("--organization=https://dev.azure.com/zeta"),
        "{vote}"
    );
    assert!(
        runs(&host, "az")
            .iter()
            .any(|r| r.contains("--repository=tools"))
    );
}

#[test]
fn menu_commands_work_after_the_plugin_was_reloaded() {
    let (host, _) = loaded(&pr());
    invoke(&mut AzureRepos::default(), &host, "open-in-browser");
    assert_eq!(host.opened_urls().len(), 1);
}

#[test]
fn a_command_with_no_pull_request_says_so() {
    let (host, mut plugin) = loaded(&pr());
    plugin
        .run_command("checkout", &host.invocation(), None)
        .unwrap();
    assert_eq!(host.notifications().len(), 1);
}

fn answer(host: &MockHost, answers: &[Option<&str>]) {
    for a in answers {
        match a {
            Some(text) => host.answer_next_prompt(Some(&[text])),
            None => host.answer_next_prompt(None),
        }
    }
}

fn created(host: &MockHost) -> Vec<Vec<String>> {
    let runs = host.process_runs().into_iter();
    runs.filter(|r| r.args.get(2).is_some_and(|a| a == "create"))
        .map(|r| r.args)
        .collect()
}

#[test]
fn creates_a_pull_request_from_the_answers() {
    let (host, mut plugin) = loaded(&pr());
    host.on_process("git", |_, _| Ok(ok("feature/y\n")));
    answer(
        &host,
        &[
            Some("feature/y"),
            Some("main"),
            Some("-urgente"),
            Some("body"),
            Some("yes"),
            Some("ok"),
        ],
    );
    plugin
        .run_command("create", &host.invocation(), None)
        .unwrap();
    assert_eq!(
        created(&host),
        [[
            "repos",
            "pr",
            "create",
            "--organization=https://dev.azure.com/acme",
            "--project=Web",
            "--repository=api",
            "--source-branch=feature/y",
            "--target-branch=main",
            "--title=-urgente",
            "--description=body",
            "--draft=true",
            "--output",
            "json"
        ]]
    );
}

#[test]
fn cancelling_or_leaving_the_title_empty_creates_nothing() {
    let all = [
        Some("feature/y"),
        Some("main"),
        Some("Title"),
        Some("body"),
        Some("no"),
        Some("ok"),
    ];
    for cancelled in [0, 1, 2, 3, 4, 5] {
        let (host, mut plugin) = loaded(&pr());
        host.on_process("git", |_, _| Ok(ok("feature/y\n")));
        let mut answers = all.to_vec();
        answers[cancelled] = None;
        answer(&host, &answers[..=cancelled]);
        plugin
            .run_command("create", &host.invocation(), None)
            .unwrap();
        assert!(created(&host).is_empty(), "cancelled step {cancelled}");
    }
    let (host, mut plugin) = loaded(&pr());
    host.on_process("git", |_, _| Ok(ok("feature/y\n")));
    answer(&host, &[Some("feature/y"), Some("main"), Some("  ")]);
    plugin
        .run_command("create", &host.invocation(), None)
        .unwrap();
    assert!(created(&host).is_empty());
}

#[test]
fn votes_only_after_confirming() {
    let votes = |host: &MockHost| -> Vec<String> {
        runs(host, "az")
            .into_iter()
            .filter(|r| r.contains("set-vote"))
            .collect()
    };
    for (command, vote) in [("approve", "approve"), ("reject", "reject")] {
        let (host, mut plugin) = loaded(&pr());
        answer(&host, &[None]);
        invoke(&mut plugin, &host, command);
        assert!(votes(&host).is_empty());
        answer(&host, &[Some("ok")]);
        invoke(&mut plugin, &host, command);
        assert_eq!(
            votes(&host),
            [format!(
                "repos pr set-vote --organization=https://dev.azure.com/acme --id=7 --vote={vote} --output json"
            )]
        );
    }
}
