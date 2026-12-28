//! The "Azure DevOps" source of the clone dialog.

use crate::az::{self, AzError};
use crate::fix::{self, Fix};
use crate::{config, i18n};
use openidea_plugin::host;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const VIEW: &str = "cloneSources/azure";

#[derive(Deserialize)]
struct Request {
    op: String,
    #[serde(default)]
    id: Option<String>,
}

#[derive(Deserialize)]
struct Repositories {
    value: Vec<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name: String,
    remote_url: String,
    project: Project,
}

#[derive(Deserialize)]
struct Project {
    name: String,
}

#[derive(Serialize)]
struct Item {
    project: String,
    name: String,
    url: String,
}

/// Answers the page's `{"op":"list"}` and `{"op":"install"}`. The dialog has no
/// terminal, so the installation runs here and the list follows.
pub fn handle_message(message: &str) {
    let Ok(request) = serde_json::from_str::<Request>(message) else {
        return;
    };
    let result = match request.op.as_str() {
        "list" => list(),
        "install" => az::run(&az::INSTALL_ARGS, None)
            .map_err(Failure::from)
            .and_then(|_| list()),
        "copy" => {
            if let Some(fix) = request.id.as_deref().and_then(Fix::from_id) {
                fix.copy();
            }
            return;
        }
        _ => return,
    };
    let reply = match result {
        Ok(items) => json!({ "op": "repos", "items": items }),
        Err(failure) => json!({
            "op": "error",
            "text": failure.text,
            "install": failure.install,
            "installLabel": i18n::t("install"),
            "commands": failure.fixes.iter().map(|fix| json!({
                "id": fix.id(), "line": fix.line(), "label": i18n::t("copy"),
            })).collect::<Vec<_>>(),
        }),
    };
    if let Err(error) = host::post_view_message(VIEW, &reply.to_string()) {
        host::notify(
            openidea_plugin::NotificationLevel::Error,
            crate::TITLE,
            &error.to_string(),
        );
    }
}

struct Failure {
    text: String,
    /// The extension is missing, so the page offers to install it.
    install: bool,
    /// Commands the page shows to copy.
    fixes: Vec<Fix>,
}

impl From<AzError> for Failure {
    fn from(error: AzError) -> Self {
        Self {
            text: i18n::explain(&error),
            install: error == AzError::NoExtension,
            fixes: fix::for_error(&error),
        }
    }
}

/// Every repository of the organization, by project and name.
fn list() -> Result<Vec<Item>, Failure> {
    let Some(organization) = config::effective(None).organization else {
        return Err(Failure {
            text: i18n::t("no-organization").to_owned(),
            install: false,
            fixes: Vec::new(),
        });
    };
    let organization = format!("--organization={organization}");
    let args = [
        "devops",
        "invoke",
        "--area=git",
        "--resource=repositories",
        &organization,
        "--api-version=7.1",
    ];
    let found: Repositories = az::json(&args, None)?;
    let mut items: Vec<Item> = found
        .value
        .into_iter()
        .map(|r| Item {
            project: r.project.name,
            name: r.name,
            url: r.remote_url,
        })
        .collect();
    items.sort_by_key(|i| (i.project.to_lowercase(), i.name.to_lowercase()));
    Ok(items)
}
