//! The pipelines tab: runs and definitions.

use crate::app::{After, Problem, Request};
use crate::az::AzError;
use crate::model::{Action, Detail, Item, Mark, Row};
use crate::scope::Scope;
use crate::util::{array, ask, confirm, encode, link, text};
use crate::{actions, i18n};
use openidea_plugin::Invocation;
use serde_json::{Value, json};

fn state(run: &Value) -> Mark {
    let (icon, key) = match (text(&run["status"]), text(&run["result"])) {
        (_, "succeeded") => ("ok", "run-succeeded"),
        (_, "failed") => ("fail", "run-failed"),
        (_, "partiallySucceeded") => ("pending", "run-partial"),
        (_, "canceled" | "skipped") => ("canceled", "run-canceled"),
        ("inProgress", _) => ("running", "run-running"),
        _ => ("pending", "run-waiting"),
    };
    Mark::new(icon, i18n::t(key))
}

fn branch(run: &Value) -> &str {
    let full = text(&run["sourceBranch"]);
    full.strip_prefix("refs/heads/").unwrap_or(full)
}

fn web(scope: &Scope, page: &str) -> String {
    format!(
        "{}/{}/_build{page}",
        scope.organization,
        encode(&scope.name)
    )
}

fn run_item(run: &Value) -> Item {
    let title = format!(
        "{} {}",
        text(&run["definition"]["name"]),
        text(&run["buildNumber"])
    );
    let mut item = Item::new(run["id"].to_string(), title, state(run));
    item.subtitle = format!(
        "{} · {}",
        branch(run),
        text(&run["requestedFor"]["displayName"])
    );
    item.checkout = i18n::t("do-checkout").to_owned();
    item.person = text(&run["requestedFor"]["displayName"]).to_owned();
    item
}

fn runs(scope: &Scope, extra: &[&str]) -> Result<Value, AzError> {
    let org = scope.org();
    let project = format!("--project={}", scope.name);
    let mut args = vec![
        "pipelines",
        "runs",
        "list",
        &org,
        &project,
        "--query-order=QueueTimeDesc",
    ];
    args.extend(extra);
    scope.json(&args)
}

fn show(scope: &Scope, id: &str) -> Result<Value, AzError> {
    let project = format!("--project={}", scope.name);
    scope.json(&[
        "pipelines",
        "runs",
        "show",
        &scope.org(),
        &project,
        &format!("--id={id}"),
    ])
}

pub fn list(scope: &Scope, filter: &str) -> Result<Vec<Item>, Problem> {
    if filter == "runs" {
        return Ok(array(&runs(scope, &["--top=50"])?)
            .iter()
            .map(run_item)
            .collect());
    }
    let project = format!("--project={}", scope.name);
    let all = scope.json(&["pipelines", "list", &scope.org(), &project, "--top=200"])?;
    Ok(array(&all)
        .iter()
        .map(|p| {
            let mut item = Item::new(
                p["id"].to_string(),
                text(&p["name"]),
                Mark::new("pipeline", "Pipeline"),
            );
            item.subtitle = text(&p["path"]).to_owned();
            item
        })
        .collect())
}

pub fn detail(scope: &Scope, filter: &str, id: &str) -> Result<Detail, AzError> {
    if filter != "runs" {
        let recent = runs(scope, &["--top=10", &format!("--pipeline-ids={id}")])?;
        let mut detail = Detail {
            title: array(&recent).first().map_or_else(
                || format!("#{id}"),
                |r| text(&r["definition"]["name"]).to_owned(),
            ),
            actions: Action::menus(&["run", "browser", "copy-link"]),
            ..Default::default()
        };
        let rows = array(&recent)
            .iter()
            .map(|r| {
                Row::new(format!("{} · {}", text(&r["buildNumber"]), branch(r))).icon(state(r).icon)
            })
            .collect();
        detail.rows(i18n::t("sec-runs"), rows);
        return Ok(detail);
    }
    let run = show(scope, id)?;
    let mut ids = vec!["checkout"];
    ids.push(if text(&run["status"]) == "completed" {
        "rerun"
    } else {
        "cancel"
    });
    ids.extend(["browser", "copy-link"]);
    let item = run_item(&run);
    let commit: String = text(&run["sourceVersion"]).chars().take(8).collect();
    let mut detail = Detail {
        title: item.title,
        subtitle: format!("{} · {commit}", item.subtitle),
        person: item.person,
        chips: vec![branch(&run).to_owned()],
        marks: vec![state(&run)],
        actions: Action::menus(&ids),
        sections: Vec::new(),
    };

    let route = [("project", scope.name.as_str()), ("buildId", id)];
    let timeline = scope.invoke("build", "timeline", &route, &[], None)?;
    let mut records: Vec<&Value> = array(&timeline["records"]).iter().collect();
    records.sort_by_key(|r| r["order"].as_i64().unwrap_or_default());
    let mut approvals = Vec::new();
    let mut stages = Vec::new();
    for record in records {
        let name = text(&record["name"]);
        let kind = text(&record["type"]);
        let waiting = text(&record["state"]) != "completed";
        if kind == "Checkpoint.Approval" && waiting {
            let id = text(&record["id"]);
            approvals.push(
                Row::new(name)
                    .icon("pending")
                    .action(Action::new("approve-run", i18n::t("do-approve")).value(id))
                    .action(Action::new("reject-run", i18n::t("do-reject")).value(id)),
            );
        } else if matches!(kind, "Stage" | "Job" | "Task") {
            let record_state = json!({ "status": record["state"], "result": record["result"] });
            let indent = match kind {
                "Stage" => "",
                "Job" => "  ",
                _ => "    ",
            };
            let mut row = Row::new(format!("{indent}{name}")).icon(state(&record_state).icon);
            if let Some(log) = record["log"]["id"].as_u64() {
                row = row.action(Action::new("log", i18n::t("do-log")).value(log.to_string()));
            }
            stages.push(row);
        }
    }
    detail.rows(i18n::t("sec-approvals"), approvals);
    detail.rows(i18n::t("sec-stages"), stages);

    // Not every organization or run has test results: their absence is not an error.
    let build = [("buildId", id)];
    let summary = scope.invoke(
        "testresults",
        "resultsummarybybuild",
        &[("project", &scope.name)],
        &build,
        None,
    );
    if let Ok(summary) = summary {
        let outcomes = &summary["aggregatedResultsAnalysis"]["resultsByOutcome"];
        let rows = outcomes
            .as_object()
            .into_iter()
            .flatten()
            .map(|(outcome, value)| {
                let icon = match outcome.as_str() {
                    "Passed" => "ok",
                    "Failed" => "fail",
                    _ => "none",
                };
                Row::new(format!("{outcome}: {}", value["count"])).icon(icon)
            })
            .collect();
        detail.rows(i18n::t("sec-tests"), rows);
    }
    Ok(detail)
}

/// The last lines of one log of a run.
pub fn log(scope: &Scope, run: &str, log: &str) -> Result<String, AzError> {
    let route = [
        ("project", scope.name.as_str()),
        ("buildId", run),
        ("logId", log),
    ];
    let answer = scope.invoke("build", "logs", &route, &[], None)?;
    let lines: Vec<&str> = array(&answer["value"]).iter().map(text).collect();
    Ok(lines[lines
        .len()
        .saturating_sub(crate::config::number("logLines", 500, 5000) as usize)..]
        .join("\n"))
}

/// Queues a run of a pipeline on a branch the person names.
fn queue(scope: &Scope, pipeline: &str, branch: &str) -> Result<After, AzError> {
    let Some(branch) = ask("ask-branch", Some(branch)) else {
        return Ok(After::Stay);
    };
    let project = format!("--project={}", scope.name);
    let id = format!("--id={pipeline}");
    let branch = format!("--branch={branch}");
    scope.json(&["pipelines", "run", &scope.org(), &project, &id, &branch])?;
    Ok(After::List)
}

pub fn act(
    scope: &Scope,
    filter: &str,
    request: &Request,
    ctx: &Invocation,
) -> Result<After, AzError> {
    let id = request.id;
    if filter != "runs" {
        if request.action == "run" {
            return queue(scope, id, "main");
        }
        link(request.action, &web(scope, &format!("?definitionId={id}")));
        return Ok(After::Stay);
    }
    if link(
        request.action,
        &web(scope, &format!("/results?buildId={id}")),
    ) {
        return Ok(After::Stay);
    }
    match request.action {
        "checkout" => {
            let run = show(scope, id)?;
            let from = Some(text(&run["sourceBranch"])).filter(|r| r.starts_with("refs/pull/"));
            actions::checkout_detached(text(&run["sourceVersion"]), false, from, ctx);
        }
        "rerun" => {
            let run = show(scope, id)?;
            return queue(scope, &run["definition"]["id"].to_string(), branch(&run));
        }
        "cancel" => {
            if !confirm("confirm-cancel", &format!("#{id}")) {
                return Ok(After::Stay);
            }
            let route = [("project", scope.name.as_str()), ("buildId", id)];
            let body = json!({ "status": "cancelling" });
            scope.invoke("build", "builds", &route, &[], Some(("PATCH", &body)))?;
            return Ok(After::List);
        }
        answer @ ("approve-run" | "reject-run") => {
            let (question, status) = if answer == "approve-run" {
                ("confirm-approve-run", "approved")
            } else {
                ("confirm-reject-run", "rejected")
            };
            if !confirm(question, &format!("{} #{id}", scope.name)) {
                return Ok(After::Stay);
            }
            let body = json!([{ "approvalId": request.value, "status": status }]);
            let route = [("project", scope.name.as_str())];
            scope.invoke(
                "pipelinesApproval",
                "approvals",
                &route,
                &[],
                Some(("PATCH", &body)),
            )?;
            return Ok(After::Detail);
        }
        _ => {}
    }
    Ok(After::Stay)
}
