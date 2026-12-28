mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{Body, ViewEvent, Views};

const LOCKED: &str = "ERROR: (-25308, 'Unknown Error')";

fn command(host: &MockHost, id: &str, arg: Option<&str>) {
    AzureRepos::default()
        .run_command(id, &host.invocation(), arg)
        .unwrap();
}

/// A project with an Azure remote where every `az` call fails with `stderr`.
fn failing(stderr: &'static str) -> MockHost {
    let host = host();
    host.set_project_root(Some("/work/api"));
    host.set_vcs_remotes(&[("origin", "https://dev.azure.com/acme/Web/_git/api")]);
    host.on_process("az", move |_, _| Ok(fail(stderr)));
    host
}

fn buttons(host: &MockHost, plugin: &mut AzureRepos) -> Vec<String> {
    let view = plugin
        .render("pull-requests", None, &host.invocation())
        .unwrap();
    assert!(matches!(view.body, Body::Message(_)));
    view.toolbar.into_iter().map(|b| b.id).collect()
}

#[test]
fn signing_in_can_be_run_or_copied_from_the_notification() {
    let host = failing("Please run 'az login'");
    command(&host, "check-connection", None);
    let sent = host.notifications_with_actions();
    let actions: Vec<(&str, Option<&str>)> = sent[0]
        .actions
        .iter()
        .map(|a| (a.command.as_str(), a.argument.as_deref()))
        .collect();
    assert_eq!(
        actions,
        [
            ("login-device", None),
            ("login", None),
            ("copy-command", Some("login-device"))
        ]
    );
    assert!(
        sent[0].actions[0]
            .label
            .contains("az login --use-device-code")
    );
}

#[test]
fn copying_puts_the_exact_command_in_the_clipboard() {
    let host = host();
    for (id, line) in [
        ("install-extension", "az extension add --name azure-devops"),
        ("login", "az login"),
        ("login-device", "az login --use-device-code"),
        ("unlock-keychain", "security unlock-keychain"),
    ] {
        command(&host, "copy-command", Some(id));
        assert_eq!(host.clipboard().as_deref(), Some(line));
    }
}

#[test]
fn a_locked_macos_keychain_can_be_unlocked_from_the_panel() {
    let host = failing(LOCKED);
    let mut plugin = AzureRepos::default();
    let ids = buttons(&host, &mut plugin);
    for id in [
        "unlock-keychain",
        "copy:unlock-keychain",
        "login-device",
        "copy:login-device",
    ] {
        assert!(ids.iter().any(|b| b == id), "{id} in {ids:?}");
    }
    let press = |plugin: &mut AzureRepos, id: &str| {
        plugin
            .handle(
                "pull-requests",
                ViewEvent::Button(id.into()),
                &host.invocation(),
            )
            .unwrap();
    };
    press(&mut plugin, "unlock-keychain");
    assert_eq!(
        (
            host.terminals()[0].program.as_str(),
            host.terminals()[0].args.len()
        ),
        ("security", 1)
    );
    press(&mut plugin, "copy:unlock-keychain");
    assert_eq!(
        host.clipboard().as_deref(),
        Some("security unlock-keychain")
    );
}

#[test]
fn a_linux_keyring_does_not_offer_the_macos_command() {
    let host = failing("secretstorage.exceptions.LockedException: Failed to unlock the keyring");
    let ids = buttons(&host, &mut AzureRepos::default());
    assert!(ids.iter().any(|b| b == "login-device"));
    assert!(
        !ids.iter().any(|b| b.contains("unlock-keychain")),
        "{ids:?}"
    );
}

#[test]
fn a_command_that_cannot_be_launched_can_still_be_copied() {
    let host = MockHost::install().with_capabilities(&["clipboard"]);
    command(&host, "unlock-keychain", None);
    let sent = host.notifications_with_actions();
    assert_eq!(sent[0].actions[0].command, "copy-command");
    assert_eq!(
        sent[0].actions[0].argument.as_deref(),
        Some("unlock-keychain")
    );
}

#[test]
fn diagnostic_commands_are_copied_with_the_organization() {
    let host = host();
    host.set_setting("organization", "\"acme\"");
    command(&host, "copy-diagnostics", None);
    assert_eq!(
        host.clipboard().unwrap(),
        "uname\naz account show --query user.name -o tsv\n\
         az devops project list --organization https://dev.azure.com/acme -o table"
    );
}
