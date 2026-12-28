mod common;

use azure_repos::az::{self, AzError};
use common::*;
use openidea_plugin::mock::MockHost;

#[test]
fn classifies_az_failures() {
    use az::classify;
    assert_eq!(
        classify("ERROR: 'repos' is misspelled or not recognized by the system."),
        AzError::NoExtension
    );
    assert_eq!(
        classify("ERROR: The command requires the extension azure-devops."),
        AzError::NoExtension
    );
    assert_eq!(
        classify("ERROR: Please run 'az login' to setup account."),
        AzError::NotLoggedIn
    );
    assert_eq!(
        classify("TF400813: The user is not authorized"),
        AzError::NotLoggedIn
    );
    assert_eq!(classify(" boom\n"), AzError::Failed("boom".into()));
}

#[test]
fn never_lets_az_prompt_and_keeps_arguments_whole() {
    let host = host();
    host.on_process("az", |_, _| Ok(ok("done")));
    az::run(&["repos", "list", "--project=Mi Proyecto"], None).unwrap();
    let run = &host.process_runs()[0];
    assert_eq!(run.args, ["repos", "list", "--project=Mi Proyecto"]);
    assert!(
        run.env
            .contains(&("AZURE_EXTENSION_USE_DYNAMIC_INSTALL".into(), "no".into()))
    );
    assert!(
        run.env
            .contains(&("AZURE_CORE_NO_COLOR".into(), "true".into()))
    );
}

#[test]
fn a_failing_az_is_classified() {
    let host = host();
    host.on_process("az", |_, _| Ok(fail("Please run 'az login'")));
    assert_eq!(az::run(&["x"], None), Err(AzError::NotLoggedIn));
}

#[test]
fn reads_pull_requests() {
    let host = host();
    host.on_process("az", |_, _| Ok(ok(&format!("[{PR}]"))));
    let prs = az::pull_requests(&["repos", "pr", "list"], None).unwrap();
    assert_eq!(runs(&host, "az"), ["repos pr list --output json"]);
    let pr = &prs[0];
    assert_eq!(
        (
            pr.id,
            pr.source.as_str(),
            pr.target.as_str(),
            pr.author.as_str()
        ),
        (7, "feature/x", "main", "Ana")
    );
    assert_eq!(pr.source_commit.as_deref(), Some("aaaa"));
    assert_eq!(pr.votes, [("Luis".to_string(), 10)]);
    assert_eq!(
        pr.web_url,
        "https://dev.azure.com/acme/Web/_git/api/pullrequest/7"
    );
}

#[test]
fn a_missing_grant_is_an_error_not_a_panic() {
    let _host = MockHost::install();
    assert!(matches!(az::run(&["x"], None), Err(AzError::Failed(_))));
}

#[test]
fn a_variable_the_shell_already_exports_is_left_to_the_shell() {
    let host = host();
    let calls = std::cell::Cell::new(0);
    host.on_process("az", move |_, _| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            return Err(openidea_plugin::Error::Invalid(
                "environment variable \"AZURE_CORE_NO_COLOR\" already exists; only new variables may be added".into(),
            ));
        }
        Ok(ok("done"))
    });
    az::run(&["x"], None).unwrap();
    let names: Vec<String> = host.process_runs()[1]
        .env
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(names, ["AZURE_EXTENSION_USE_DYNAMIC_INSTALL"]);
}

#[test]
fn az_runs_in_a_task_so_it_has_more_than_five_seconds() {
    let host = host();
    host.on_process("az", |_, _| Ok(ok("done")));
    az::run(&["x"], None).unwrap();
    assert_eq!(host.tasks().len(), 1);
}
