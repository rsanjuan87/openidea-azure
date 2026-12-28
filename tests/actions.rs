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
    assert_eq!(host.fetches(), 1);
    assert_eq!(
        runs(&host, "git"),
        [format!("merge-base {TARGET} {SOURCE}")]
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

#[test]
fn checkout_runs_once_and_reports_why_it_failed() {
    let (host, mut plugin) = loaded(&pr());
    invoke(&mut plugin, &host, "checkout");
    let checkouts: Vec<String> = runs(&host, "az")
        .into_iter()
        .filter(|r| r.contains("checkout"))
        .collect();
    assert_eq!(checkouts, ["repos pr checkout --id=7"]);
    assert!(
        host.notifications()[0]
            .body
            .contains("would be overwritten")
    );
}
