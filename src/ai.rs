//! What the IDE's agents can do, as tools of its MCP server.

use crate::model::Item;
use crate::panel::Panel;
use crate::scope::Scope;
use crate::{boards, pipelines, prs};
use openidea_plugin::{Error, Invocation};
use serde_json::{Value, json};

pub fn call(tool: &str, arguments: &str, ctx: &Invocation) -> Result<String, Error> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| Error::Invalid(e.to_string()))?;
    let id = |key: &str| {
        let number = arguments[key]
            .as_u64()
            .ok_or_else(|| Error::Invalid(format!("{key} must be a number")))?;
        Ok::<_, Error>(number.to_string())
    };
    // Checked before anything is asked of Azure.
    let wanted = match tool {
        "get_pull_request" | "comment_pull_request" | "get_work_item" => id("id")?,
        "get_run_log" => id("run")?,
        "list_pull_requests" | "list_work_items" | "list_pipeline_runs" => String::new(),
        _ => return Err(Error::NotFound(format!("no tool {tool:?}"))),
    };
    let scope =
        Scope::of(ctx).ok_or_else(|| Error::Invalid("no Azure DevOps organization".into()))?;
    let mut panel = Panel::default();
    let answer = match tool {
        "list_pull_requests" => {
            listed(prs::list(&mut panel, "active", ctx).map_err(|p| failed(p.text))?)
        }
        "list_work_items" => listed(boards::list(&scope, "assigned").map_err(|p| failed(p.text))?),
        "list_pipeline_runs" => {
            listed(pipelines::list(&scope, "runs").map_err(|p| failed(p.text))?)
        }
        "get_work_item" => json!(boards::detail(&scope, &wanted).map_err(az)?),
        "get_run_log" => json!(pipelines::log(&scope, &wanted, &id("log")?).map_err(az)?),
        _ => {
            panel.ensure(ctx);
            if let Some(problem) = &panel.problem {
                return Err(failed(problem.clone()));
            }
            if tool == "comment_pull_request" {
                let text = arguments["text"].as_str().filter(|t| !t.trim().is_empty());
                let text = text.ok_or_else(|| Error::Invalid("text is required".into()))?;
                prs::comment(&panel, &scope, &wanted, text).map_err(az)?;
                json!("commented")
            } else {
                let detail = prs::detail(&mut panel, &scope, &wanted).map_err(az)?;
                json!(
                    detail.ok_or_else(|| Error::NotFound(format!(
                        "no active pull request {wanted}"
                    )))?
                )
            }
        }
    };
    Ok(answer.to_string())
}

fn listed(items: Vec<Item>) -> Value {
    items
        .iter()
        .map(|i| json!({ "id": i.id, "title": i.title, "about": i.subtitle }))
        .collect()
}

fn failed(text: String) -> Error {
    Error::Invalid(text)
}

fn az(error: crate::az::AzError) -> Error {
    failed(crate::i18n::explain(&error))
}
