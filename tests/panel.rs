mod common;

use azure_repos::az::AzError;
use azure_repos::{AzureRepos, i18n};
use common::*;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{Body, TreeItem, View, ViewEvent, Views};
use openidea_plugin::{Error, Plugin};

fn azure() -> MockHost {
    let host = host();
    host.set_project_root(Some("/work/api"));
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/acme/Web/_git/api")]);
    host
}

fn render(plugin: &mut AzureRepos, host: &MockHost) -> View {
    plugin
        .render("pull-requests", None, &host.invocation())
        .unwrap()
}

fn tree(view: View) -> Vec<TreeItem> {
    match view.body {
        Body::Tree(items) => items,
        other => panic!("not a tree: {other:?}"),
    }
}

#[test]
fn lists_the_active_pull_requests_of_the_remote() {
    let host = azure();
    host.on_process("az", |_, _| Ok(ok(&format!("[{PR}]"))));
    let mut plugin = AzureRepos::default();
    let items = tree(render(&mut plugin, &host));
    assert_eq!(
        runs(&host, "az"),
        [
            "repos pr list --organization=https://dev.azure.com/acme --project=Web --repository=api --status=active --top=100 --output json"
        ]
    );
    assert_eq!(items[0].key, "pr:7");
    assert_eq!(items[0].detail.as_deref(), Some("feature/x → main · Ana"));
    render(&mut plugin, &host);
    assert_eq!(
        runs(&host, "az").len(),
        1,
        "rendering again does not reload"
    );
    plugin
        .handle(
            "pull-requests",
            ViewEvent::Button("refresh".into()),
            &host.invocation(),
        )
        .unwrap();
    assert_eq!(runs(&host, "az").len(), 2);
}

#[test]
fn selecting_shows_description_and_votes() {
    let host = azure();
    host.on_process("az", |_, _| Ok(ok(&format!("[{PR}]"))));
    let mut plugin = AzureRepos::default();
    render(&mut plugin, &host);
    plugin
        .handle(
            "pull-requests",
            ViewEvent::Select("pr:7".into()),
            &host.invocation(),
        )
        .unwrap();
    let labels: Vec<String> = tree(render(&mut plugin, &host))
        .into_iter()
        .filter(|i| i.parent.as_deref() == Some("pr:7"))
        .map(|i| i.label)
        .collect();
    assert_eq!(labels, ["Adds login", "Luis: ✓"]);
}

#[test]
fn says_when_there_is_nothing_or_no_azure_remote() {
    let host = azure();
    host.on_process("az", |_, _| Ok(ok("[]")));
    let view = render(&mut AzureRepos::default(), &host);
    assert_eq!(view.body, Body::Message(i18n::t("no-pull-requests").into()));

    host.set_vcs_remotes(&[("origin", "https://github.com/a/b.git")]);
    let view = render(&mut AzureRepos::default(), &host);
    assert_eq!(view.body, Body::Message(i18n::t("no-azure-remote").into()));
    assert_eq!(runs(&host, "az").len(), 1);
}

#[test]
fn shows_why_it_could_not_list() {
    for (answer, error) in [
        (
            fail("please run az login"),
            AzError::NotLoggedIn("please run az login".into()),
        ),
        (
            fail("requires the extension azure-devops"),
            AzError::NoExtension,
        ),
    ] {
        let host = azure();
        host.on_process("az", move |_, _| Ok(answer.clone()));
        let view = render(&mut AzureRepos::default(), &host);
        assert_eq!(view.body, Body::Message(i18n::explain(&error)));
    }
    let host = azure();
    host.on_process("az", |_, _| {
        Err(Error::Denied(
            "project is not trusted for process execution".into(),
        ))
    });
    let view = render(&mut AzureRepos::default(), &host);
    assert_eq!(
        view.body,
        Body::Message(i18n::explain(&AzError::Restricted))
    );
}

#[test]
fn opens_the_pull_request_in_the_browser() {
    let host = azure();
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/acme/Mi%20Web/_git/api")]);
    host.on_process("az", |_, _| {
        Ok(ok(&format!(
            "[{}]",
            PR.replace(
                r#""webUrl":"https://dev.azure.com/acme/Web/_git/api""#,
                r#""webUrl":null"#
            )
        )))
    });
    let mut plugin = AzureRepos::default();
    render(&mut plugin, &host);
    plugin
        .run_command("open-in-browser", &host.invocation(), Some("pr:7"))
        .unwrap();
    assert_eq!(
        host.opened_urls(),
        ["https://dev.azure.com/acme/Mi%20Web/_git/api/pullrequest/7"]
    );
}

#[test]
fn a_missing_extension_adds_an_install_button() {
    let host = azure();
    host.on_process("az", |_, _| Ok(fail("requires the extension azure-devops")));
    let mut plugin = AzureRepos::default();
    let view = render(&mut plugin, &host);
    assert!(view.toolbar.iter().any(|b| b.id == "install-extension"));
    plugin
        .handle(
            "pull-requests",
            ViewEvent::Button("install-extension".into()),
            &host.invocation(),
        )
        .unwrap();
    assert_eq!(
        host.terminals()[0].args,
        ["extension", "add", "--name", "azure-devops"]
    );

    host.on_process("az", |_, _| Ok(ok("[]")));
    plugin
        .handle(
            "pull-requests",
            ViewEvent::Button("refresh".into()),
            &host.invocation(),
        )
        .unwrap();
    assert!(
        !render(&mut plugin, &host)
            .toolbar
            .iter()
            .any(|b| b.id == "install-extension")
    );
}
