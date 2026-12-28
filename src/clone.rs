//! The "Azure Repos" source of the clone dialog.

use crate::{az, config, i18n};
use openidea_plugin::host;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const VIEW: &str = "cloneSources/azure";

#[derive(Deserialize)]
struct Request {
    op: String,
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

/// Answers the page's `{"op":"list"}`.
pub fn handle_message(message: &str) {
    if !serde_json::from_str::<Request>(message).is_ok_and(|r| r.op == "list") {
        return;
    }
    let reply = match list() {
        Ok(items) => json!({ "op": "repos", "items": items }),
        Err(text) => json!({ "op": "error", "text": text }),
    };
    if let Err(error) = host::post_view_message(VIEW, &reply.to_string()) {
        host::notify(
            openidea_plugin::NotificationLevel::Error,
            crate::TITLE,
            &error.to_string(),
        );
    }
}

/// Every repository of the organization, by project and name.
fn list() -> Result<Vec<Item>, String> {
    let Some(organization) = config::effective(None).organization else {
        return Err(i18n::t("no-organization").to_owned());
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
    let found: Repositories = az::json(&args, None).map_err(|e| i18n::explain(&e))?;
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
