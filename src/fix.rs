//! The commands that solve an `az` failure: each can be launched or copied.

use crate::az::AzError;
use crate::{TITLE, i18n};
use openidea_plugin::{NotificationAction, NotificationLevel, host};

/// The plugin command that copies the fix named by its argument.
pub const COPY_COMMAND: &str = "copy-command";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    InstallExtension,
    Login,
    LoginDevice,
    UnlockKeychain,
}

impl Fix {
    const ALL: [Fix; 4] = [
        Self::InstallExtension,
        Self::Login,
        Self::LoginDevice,
        Self::UnlockKeychain,
    ];

    /// Also the id of the plugin command that launches it.
    pub fn id(self) -> &'static str {
        match self {
            Self::InstallExtension => "install-extension",
            Self::Login => "login",
            Self::LoginDevice => "login-device",
            Self::UnlockKeychain => "unlock-keychain",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fix| fix.id() == id)
    }

    /// Exactly what to type in a terminal of the project's machine.
    pub fn line(self) -> &'static str {
        match self {
            Self::InstallExtension => "az extension add --name azure-devops",
            Self::Login => "az login",
            Self::LoginDevice => "az login --use-device-code",
            Self::UnlockKeychain => "security unlock-keychain",
        }
    }

    pub fn run_label(self) -> String {
        format!("{} {}", i18n::t("run"), self.line())
    }

    pub fn copy_label(self) -> String {
        format!("{} {}", i18n::t("copy"), self.line())
    }

    /// Launches it in a terminal where the project is; when that isn't
    /// possible (permission refused), offers to copy it instead.
    pub fn run(self) {
        let mut words = self.line().split(' ').map(str::to_owned);
        let program = words.next().unwrap_or_default();
        let args: Vec<String> = words.collect();
        if let Err(error) = host::open_terminal(self.line(), &program, &args) {
            let copy = NotificationAction::new(self.copy_label(), COPY_COMMAND).argument(self.id());
            let body = error.to_string();
            if host::notify_with_actions(NotificationLevel::Error, TITLE, &body, &[copy]).is_err() {
                host::notify(NotificationLevel::Error, TITLE, &body);
            }
        }
    }

    pub fn copy(self) {
        copy_text(self.line());
    }
}

pub fn copy_text(text: &str) {
    match host::copy_to_clipboard(text) {
        Ok(()) => host::notify(
            NotificationLevel::Info,
            TITLE,
            &format!("{}\n{text}", i18n::t("copied")),
        ),
        Err(error) => host::notify(NotificationLevel::Error, TITLE, &format!("{error}\n{text}")),
    }
}

/// What can be done about `error`, the recommended one first.
pub fn for_error(error: &AzError) -> Vec<Fix> {
    match error {
        AzError::NoExtension => vec![Fix::InstallExtension],
        AzError::NotLoggedIn(_) => vec![Fix::LoginDevice, Fix::Login],
        // Only macOS words the refusal this way; other keyrings have no such command.
        AzError::KeyringLocked(reason)
            if reason.contains("-25308") || reason.contains("interaction is not allowed") =>
        {
            vec![Fix::UnlockKeychain, Fix::LoginDevice]
        }
        AzError::KeyringLocked(_) => vec![Fix::LoginDevice],
        AzError::Missing | AzError::Restricted | AzError::Failed(_) => Vec::new(),
    }
}

/// Buttons of a notification (the host takes three): launch each fix, copy the first.
pub fn notification_actions(error: &AzError) -> Vec<NotificationAction> {
    let fixes = for_error(error);
    let run = fixes
        .iter()
        .take(2)
        .map(|fix| NotificationAction::new(fix.run_label(), fix.id()));
    let copy = fixes
        .first()
        .map(|fix| NotificationAction::new(fix.copy_label(), COPY_COMMAND).argument(fix.id()));
    run.chain(copy).collect()
}

/// The commands that show why signing in fails, ready to paste.
pub fn diagnostics(organization: Option<&str>) -> String {
    let organization = organization.unwrap_or("https://dev.azure.com/<org>");
    format!(
        "uname\naz account show --query user.name -o tsv\naz devops project list --organization {organization} -o table"
    )
}
