//! Which organization and project the plugin works against.

use crate::remote::AzureRepo;
use openidea_plugin::host;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub organization: Option<String>,
    pub project: Option<String>,
    pub repository: Option<String>,
}

/// Selecting a pull request opens its changes unless turned off.
pub fn open_changes_on_select() -> bool {
    host::setting_bool("openChangesOnSelect").unwrap_or(true)
}

/// A completion choice the settings answer; `None` to ask.
pub fn completion_choice(key: &str) -> Option<bool> {
    match host::setting_string(key)?.as_str() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// A number from the settings, within bounds.
pub fn number(key: &str, default: u32, max: u32) -> u32 {
    host::setting_number(key).map_or(default, |n| (n as u32).clamp(1, max))
}

/// Accepts `acme` or an Azure DevOps URL; returns `https://dev.azure.com/acme`.
pub fn normalize_organization(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('/');
    let name = match text.split_once("://") {
        None => text,
        Some(("https", rest)) => match rest.split_once('/') {
            Some(("dev.azure.com", path)) => path,
            None => rest.strip_suffix(".visualstudio.com")?,
            _ => return None,
        },
        Some(_) => return None,
    };
    valid_organization(name).then(|| format!("https://dev.azure.com/{name}"))
}

/// Whether `name` can be an organization's. It goes into command lines the
/// person pastes in a terminal, so nothing a shell reads passes.
pub fn valid_organization(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The repository's remote when there is one, else the settings.
pub fn effective(remote: Option<AzureRepo>) -> Config {
    match remote {
        Some(remote) => Config {
            organization: Some(remote.organization),
            project: Some(remote.project),
            repository: Some(remote.repository),
        },
        None => Config {
            organization: host::setting_string("organization")
                .and_then(|o| normalize_organization(&o)),
            project: host::setting_string("project").filter(|p| !p.trim().is_empty()),
            repository: None,
        },
    }
}
