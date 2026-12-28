mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::Plugin;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{ViewEvent, Views};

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

/// The ids of the commands the page offers.
fn offered(host: &MockHost, plugin: &mut AzureRepos) -> Vec<String> {
    let page = send(plugin, host, serde_json::json!({"op":"ready"}));
    assert!(page["message"].is_string());
    all(&page["commands"], "id")
}

#[test]
fn signing_in_can_be_run_or_copied_from_the_notification() {
    let host = host();
    azure_repos::az::report(&azure_repos::az::AzError::NotLoggedIn(String::new()));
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
fn a_locked_macos_keychain_can_be_unlocked_from_the_page() {
    let host = failing(LOCKED);
    let mut plugin = AzureRepos::default();
    assert_eq!(
        offered(&host, &mut plugin),
        ["unlock-keychain", "login-device"]
    );
    let press = |plugin: &mut AzureRepos, message: &str| {
        plugin
            .handle(VIEW, ViewEvent::Message(message.into()), &host.invocation())
            .unwrap();
    };
    press(&mut plugin, r#"{"op":"do","action":"unlock-keychain"}"#);
    assert_eq!(
        (
            host.terminals()[0].program.as_str(),
            host.terminals()[0].args.len()
        ),
        ("security", 1)
    );
    press(&mut plugin, r#"{"op":"copy","id":"unlock-keychain"}"#);
    assert_eq!(
        host.clipboard().as_deref(),
        Some("security unlock-keychain")
    );
}

#[test]
fn a_linux_keyring_does_not_offer_the_macos_command() {
    let host = failing("secretstorage.exceptions.LockedException: Failed to unlock the keyring");
    assert_eq!(offered(&host, &mut AzureRepos::default()), ["login-device"]);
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

#[test]
fn a_remote_cannot_add_lines_to_the_diagnostic_commands() {
    for url in [
        "https://dev.azure.com/acme%0AREVIEW_MARKER%0A/p/_git/r",
        "https://dev.azure.com/acme%3BREVIEW_MARKER/p/_git/r",
        "https://dev.azure.com/$(REVIEW_MARKER)/p/_git/r",
        "https://acme%0AREVIEW_MARKER.visualstudio.com/p/_git/r",
        "git@ssh.dev.azure.com:v3/acme%0AREVIEW_MARKER/p/r",
    ] {
        let host = host();
        host.set_project_root(Some("/work/api"));
        host.set_vcs_remotes(&[("origin", url)]);
        command(&host, "copy-diagnostics", None);
        assert_eq!(
            host.clipboard().unwrap(),
            "uname\naz account show --query user.name -o tsv\n\
             az devops project list --organization https://dev.azure.com/<org> -o table",
            "{url}"
        );
    }
}

#[test]
fn the_diagnostic_commands_take_only_a_valid_organization() {
    for organization in [
        "https://dev.azure.com/acme\nREVIEW_MARKER",
        "https://dev.azure.com/acme; REVIEW_MARKER",
        "REVIEW_MARKER",
    ] {
        let copied = azure_repos::fix::diagnostics(Some(organization));
        assert!(!copied.contains("REVIEW_MARKER"), "{copied}");
    }
}

#[test]
fn a_remote_with_control_characters_or_a_false_organization_is_not_azure() {
    use azure_repos::remote::parse;
    for url in [
        "https://dev.azure.com/acme%0Ax/Web/_git/api",
        "https://dev.azure.com/my%20org/Web/_git/api",
        "https://dev.azure.com/acme/Web%0Ax/_git/api",
        "https://dev.azure.com/acme/Web/_git/api%0Dx",
    ] {
        assert_eq!(parse(url), None, "{url:?}");
    }
}
