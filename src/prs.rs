//! The pull request tab.

use crate::app::{After, Problem, Request};
use crate::az::{self, AzError, PullRequest};
use crate::model::{Action, Detail, Item, Mark, Reply, Row};
use crate::panel::Panel;
use crate::scope::Scope;
use crate::util::{array, ask, confirm, link};
use crate::{TITLE, actions, config, i18n};
use openidea_plugin::{Invocation, NotificationLevel, PickItem, host};
use serde_json::{Value, json};

fn state(pr: &PullRequest) -> Mark {
    let (icon, key) = match pr.status.as_str() {
        "completed" => ("pr-completed", "state-completed"),
        "abandoned" => ("pr-abandoned", "state-abandoned"),
        _ if pr.draft => ("pr-draft", "draft"),
        _ => ("pr-open", "state-active"),
    };
    Mark::new(icon, i18n::t(key))
}

/// Conflicts, policy and votes: what the list knows without asking again.
fn marks(pr: &PullRequest) -> Vec<Mark> {
    let mut marks = Vec::new();
    match pr.merge_status.as_str() {
        "conflicts" => marks.push(Mark::new("conflict", i18n::t("conflicts"))),
        "rejectedByPolicy" | "failure" => marks.push(Mark::new("fail", i18n::t("blocked"))),
        _ => {}
    }
    if pr.auto_complete {
        marks.push(Mark::new("auto", i18n::t("auto-complete")));
    }
    if pr.votes.iter().any(|(_, v)| *v <= -10) {
        marks.push(Mark::new("fail", i18n::t("vote-rejected")));
    } else if pr.votes.iter().any(|(_, v)| *v < 0) {
        marks.push(Mark::new("pending", i18n::t("vote-waiting")));
    } else if pr.votes.iter().any(|(_, v)| *v > 0) {
        marks.push(Mark::new("ok", i18n::t("vote-approved")));
    }
    marks
}

pub fn list(panel: &mut Panel, filter: &str, ctx: &Invocation) -> Result<Vec<Item>, Problem> {
    panel.filter = filter.to_owned();
    panel.refresh(ctx);
    if let Some(problem) = &panel.problem {
        return Err(Problem {
            text: problem.clone(),
            fixes: panel.fixes.clone(),
        });
    }
    Ok(panel
        .prs
        .iter()
        .map(|pr| {
            let mut item = Item::new(
                pr.id.to_string(),
                format!("#{} {}", pr.id, pr.title),
                state(pr),
            );
            item.subtitle = [
                format!("{} → {}", pr.source, pr.target),
                pr.author.clone(),
                pr.created.clone(),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            item.person = pr.author.clone();
            item.marks = marks(pr);
            item.checkout = i18n::t("do-checkout").to_owned();
            item
        })
        .collect())
}

/// The route of a REST call about this pull request.
fn route<'a>(scope: &'a Scope, pr: &'a PullRequest, id: &'a str) -> [(&'a str, &'a str); 3] {
    let repo = scope.repo.as_ref().map_or("", |r| r.repository.as_str());
    let repository = if pr.repository_id.is_empty() {
        repo
    } else {
        &pr.repository_id
    };
    [
        ("project", &scope.name),
        ("repositoryId", repository),
        ("pullRequestId", id),
    ]
}

pub fn detail(panel: &mut Panel, scope: &Scope, id: &str) -> Result<Option<Detail>, AzError> {
    let Some(mut pr) = panel.find(Some(id)).cloned() else {
        return Ok(None);
    };
    pr.description = whole_description(scope, pr.id)?;
    let org = scope.org();
    let id_arg = format!("--id={}", pr.id);
    let mut detail = Detail {
        title: format!("#{} {}", pr.id, pr.title),
        subtitle: [pr.author.as_str(), &pr.created]
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        person: pr.author.clone(),
        chips: vec![pr.source.clone(), pr.target.clone()],
        marks: marks(&pr),
        actions: actions_of(&pr),
        sections: Vec::new(),
    };
    detail.marks.insert(
        if detail.marks.is_empty() { 0 } else { 1 }.min(detail.marks.len()),
        state(&pr),
    );

    let policies = scope.json(&["repos", "pr", "policy", "list", &org, &id_arg])?;
    let checks = array(&policies)
        .iter()
        .map(|p| {
            let name = p["configuration"]["type"]["displayName"]
                .as_str()
                .unwrap_or_default();
            let blocking = p["configuration"]["isBlocking"].as_bool().unwrap_or(false);
            let status = p["status"].as_str().unwrap_or_default();
            let icon = match status {
                "approved" => "ok",
                "rejected" | "broken" => "fail",
                _ => "pending",
            };
            let optional = if blocking {
                String::new()
            } else {
                format!(" ({})", i18n::t("optional"))
            };
            Row::new(format!("{name}{optional}")).icon(icon)
        })
        .collect();
    detail.rows(i18n::t("sec-checks"), checks);

    let reviewers = pr
        .votes
        .iter()
        .map(|(name, vote)| {
            let (icon, key) = match vote {
                v if *v >= 10 => ("ok", "vote-approved"),
                v if *v > 0 => ("ok", "vote-suggestions"),
                v if *v <= -10 => ("fail", "vote-rejected"),
                v if *v < 0 => ("pending", "vote-waiting"),
                _ => ("none", "vote-none"),
            };
            let mut row = Row::person(name.as_str()).icon(icon);
            row.text = i18n::t(key).to_owned();
            row
        })
        .collect();
    detail.rows(i18n::t("sec-reviewers"), reviewers);

    let linked = scope.json(&["repos", "pr", "work-item", "list", &org, &id_arg])?;
    let work_items = array(&linked)
        .iter()
        .map(|w| {
            let title = w["fields"]["System.Title"].as_str().unwrap_or_default();
            Row::new(format!("#{} {title}", w["id"])).icon("work-item")
        })
        .collect();
    detail.rows(i18n::t("sec-work-items"), work_items);

    let number = pr.id.to_string();
    let threads = scope.invoke(
        "git",
        "pullRequestThreads",
        &route(scope, &pr, &number),
        &[],
        None,
    )?;
    let comments = array(&threads["value"])
        .iter()
        .filter_map(thread_row)
        .collect();
    detail.rows(i18n::t("sec-comments"), comments);

    detail.text(
        i18n::t("sec-description"),
        pr.description.clone().unwrap_or_default(),
    );
    Ok(Some(detail))
}

/// The list cuts descriptions at 400 characters; one pull request has it all.
fn whole_description(scope: &Scope, id: u64) -> Result<Option<String>, AzError> {
    let args = ["repos", "pr", "show", &scope.org(), &format!("--id={id}")];
    Ok(az::pull_request(&args, scope.project.as_ref())?.description)
}

/// What completing will do, shown before it is done.
pub fn completion_summary(
    about: &str,
    target: &str,
    squash: bool,
    delete: bool,
    reason: Option<&str>,
) -> String {
    let answer = |yes: bool| i18n::t(if yes { "yes" } else { "no" }).to_lowercase();
    let mut summary = format!(
        "{about}\n→ {target}\n{}: {}\n{}: {}",
        i18n::t("sum-squash"),
        answer(squash),
        i18n::t("sum-delete"),
        answer(delete)
    );
    if let Some(reason) = reason {
        summary.push_str(&format!("\n{}: {reason}", i18n::t("sum-bypass")));
    }
    summary
}

/// What stands in the way of completing, one line each.
pub fn warnings(merge_status: &str, votes: &[i32], draft: bool, checks: &[String]) -> Vec<String> {
    let mut warnings = Vec::new();
    if merge_status == "conflicts" {
        warnings.push(i18n::t("conflicts").to_owned());
    }
    if draft {
        warnings.push(i18n::t("draft").to_owned());
    }
    if votes.iter().any(|v| *v <= -10) {
        warnings.push(i18n::t("vote-rejected").to_owned());
    } else if votes.iter().any(|v| *v < 0) {
        warnings.push(i18n::t("vote-waiting").to_owned());
    }
    warnings.extend(
        checks
            .iter()
            .map(|name| format!("{}: {name}", i18n::t("sec-checks"))),
    );
    warnings
}

/// The required checks that have not passed.
fn unmet_checks(scope: &Scope, id: u64) -> Result<Vec<String>, AzError> {
    let policies = scope.json(&[
        "repos",
        "pr",
        "policy",
        "list",
        &scope.org(),
        &format!("--id={id}"),
    ])?;
    Ok(array(&policies)
        .iter()
        .filter(|p| p["configuration"]["isBlocking"] == true && p["status"] != "approved")
        .map(|p| {
            p["configuration"]["type"]["displayName"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect())
}

/// Completes now or when the policies pass, after asking how and warning.
fn finish(scope: &Scope, pr: &PullRequest, about: &str, action: &str) -> Result<After, AzError> {
    let checks = unmet_checks(scope, pr.id)?;
    let mut auto = action == "autocomplete";
    if action == "complete" && !checks.is_empty() {
        let choices = [
            PickItem::new("auto", i18n::t("do-autocomplete")),
            PickItem::new("now", i18n::t("do-complete")),
        ];
        match host::pick(i18n::t("ask-auto"), &choices).ok().flatten() {
            Some(choice) => auto = choice == "auto",
            None => return Ok(After::Stay),
        }
    }
    let reason = match action {
        "bypass" => match ask("ask-reason", None) {
            Some(reason) => Some(reason),
            None => return Ok(After::Stay),
        },
        _ => None,
    };
    let chosen =
        |key: &str, question: &str| config::completion_choice(key).or_else(|| choose(question));
    let Some(squash) = chosen("completeSquash", "ask-squash") else {
        return Ok(After::Stay);
    };
    let Some(delete) = chosen("completeDeleteBranch", "ask-delete-branch") else {
        return Ok(After::Stay);
    };
    let mut summary = completion_summary(about, &pr.target, squash, delete, reason.as_deref());
    let votes: Vec<i32> = pr.votes.iter().map(|(_, v)| *v).collect();
    for warning in warnings(&pr.merge_status, &votes, pr.draft, &checks) {
        summary.push_str(&format!("\n⚠ {warning}"));
    }
    let question = if auto {
        "confirm-autocomplete"
    } else {
        "confirm-complete"
    };
    if !confirm(question, &summary) {
        return Ok(After::Stay);
    }
    let org = scope.org();
    let id = format!("--id={}", pr.id);
    let squash = format!("--squash={squash}");
    let delete = format!("--delete-source-branch={delete}");
    let how = if auto {
        "--auto-complete=true"
    } else {
        "--status=completed"
    };
    let mut args = vec!["repos", "pr", "update", &org, &id, how, &squash, &delete];
    let reason = reason.map(|r| format!("--bypass-policy-reason={r}"));
    if let Some(reason) = &reason {
        args.extend(["--bypass-policy=true", reason]);
    }
    scope.json(&args)?;
    Ok(After::List)
}

/// Starts a comment thread on a listed pull request.
pub fn comment(panel: &Panel, scope: &Scope, id: &str, text: &str) -> Result<(), AzError> {
    let Some(pr) = panel.find(Some(id)) else {
        return Err(AzError::Failed(format!("no active pull request {id}")));
    };
    let number = pr.id.to_string();
    let body = new_thread(text);
    scope
        .invoke(
            "git",
            "pullRequestThreads",
            &route(scope, pr, &number),
            &[],
            Some(("POST", &body)),
        )
        .map(drop)
}

fn new_thread(text: &str) -> Value {
    json!({ "comments": [{ "parentCommentId": 0, "content": text, "commentType": 1 }], "status": 1 })
}

/// A thread people wrote in; the ones Azure writes itself are left out.
fn thread_row(thread: &Value) -> Option<Row> {
    if thread["isDeleted"].as_bool() == Some(true) {
        return None;
    }
    let mut comments = array(&thread["comments"])
        .iter()
        .filter(|c| c["commentType"] != "system" && c["isDeleted"].as_bool() != Some(true))
        .map(|c| Reply {
            person: c["author"]["displayName"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            text: c["content"].as_str().unwrap_or_default().to_owned(),
        });
    let first = comments.next()?;
    let mut row = Row::person(first.person);
    row.text = first.text;
    row.replies = comments.collect();
    if let Some(path) = thread["threadContext"]["filePath"].as_str() {
        let line = thread["threadContext"]["rightFileStart"]["line"].as_u64();
        row.meta = line.map_or_else(|| path.to_owned(), |line| format!("{path}:{line}"));
    }
    let id = thread["id"].to_string();
    let resolved = !matches!(
        thread["status"].as_str(),
        None | Some("active") | Some("pending")
    );
    let toggle = if resolved { "reopen" } else { "resolve" };
    Some(
        row.icon(if resolved { "ok" } else { "" })
            .action(Action::new("reply", i18n::t("reply")).value(&id))
            .action(Action::new(toggle, i18n::t(toggle)).value(&id)),
    )
}

fn actions_of(pr: &PullRequest) -> Vec<Action> {
    let mut ids: Vec<&'static str> = vec!["checkout", "show-changes"];
    if pr.status == "active" {
        ids.extend(["approve", "suggest", "wait", "reject", "reset"]);
        ids.push(if pr.auto_complete {
            "cancel-autocomplete"
        } else {
            "autocomplete"
        });
        ids.extend([
            "complete",
            "bypass",
            "comment",
            "add-reviewer",
            "add-work-item",
            "add-label",
        ]);
        ids.extend(["edit-title", "edit-description"]);
        ids.push(if pr.draft { "publish" } else { "draft" });
        ids.push("abandon");
    } else if pr.status == "abandoned" {
        ids.push("reactivate");
    }
    ids.extend(["browser", "copy-link"]);
    Action::menus(&ids)
}

/// Yes or no, or `None` when dismissed.
fn choose(key: &str) -> Option<bool> {
    let choices = [
        PickItem::new("no", i18n::t("no")),
        PickItem::new("yes", i18n::t("yes")),
    ];
    host::pick(i18n::t(key), &choices)
        .ok()
        .flatten()
        .map(|c| c == "yes")
}

pub fn act(
    panel: &mut Panel,
    scope: &Scope,
    request: &Request,
    ctx: &Invocation,
) -> Result<After, AzError> {
    if request.action == "create" {
        return Ok(if actions::create(ctx) {
            After::List
        } else {
            After::Stay
        });
    }
    panel.ensure(ctx);
    let Some(pr) = panel.find(Some(request.id)).cloned() else {
        return Ok(After::Stay);
    };
    let repo = panel.repo.clone();
    let about = repo
        .as_ref()
        .map_or_else(String::new, |r| format!("{}/{}\n", r.project, r.repository))
        + &format!("#{} {}", pr.id, pr.title);
    let number = pr.id.to_string();
    let org = scope.org();
    let id = format!("--id={}", pr.id);
    let update = |flags: &[String]| -> Result<After, AzError> {
        let mut args = vec!["repos", "pr", "update", &org, &id];
        args.extend(flags.iter().map(String::as_str));
        scope.json(&args)?;
        Ok(After::List)
    };
    let update_if = |key: &str, flags: &[&str]| -> Result<After, AzError> {
        if !confirm(key, &about) {
            return Ok(After::Stay);
        }
        update(&flags.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>())
    };
    let add = |kind: &str, flag: &str, key: &str| -> Result<After, AzError> {
        let Some(value) = ask(key, None) else {
            return Ok(After::Stay);
        };
        let mut args = vec!["repos", "pr", kind, "add", &org, &id, flag];
        args.extend(value.split_whitespace().filter(|v| !v.starts_with('-')));
        scope.json(&args)?;
        Ok(After::List)
    };
    let route = route(scope, &pr, &number);
    match request.action {
        "checkout" => actions::checkout(&pr, ctx),
        "show-changes" => actions::show_changes(&pr, repo.as_ref(), ctx),
        action @ ("browser" | "copy-link") => {
            link(action, &pr.web_url);
        }
        vote @ ("approve" | "suggest" | "wait" | "reject" | "reset") => {
            if actions::vote(&pr, vote, repo.as_ref(), ctx) {
                return Ok(After::List);
            }
        }
        action @ ("autocomplete" | "complete" | "bypass") => {
            return finish(scope, &pr, &about, action);
        }
        "cancel-autocomplete" => {
            return update_if("confirm-autocomplete-off", &["--auto-complete=false"]);
        }
        "abandon" => return update_if("confirm-abandon", &["--status=abandoned"]),
        "reactivate" => return update_if("confirm-reactivate", &["--status=active"]),
        "draft" => return update_if("confirm-draft", &["--draft=true"]),
        "publish" => return update_if("confirm-publish", &["--draft=false"]),
        "edit-title" => {
            let Some(title) = ask("ask-title", Some(&pr.title)) else {
                return Ok(After::Stay);
            };
            return update(&[format!("--title={title}")]);
        }
        "edit-description" => {
            let whole = whole_description(scope, pr.id)?;
            let current = whole.as_deref();
            // The editor is filled with at most 4096 bytes: saving would cut the rest.
            if current.is_some_and(|text| text.len() > 4096) {
                host::notify(NotificationLevel::Warning, TITLE, i18n::t("too-long"));
                return Ok(After::Stay);
            }
            let Some(text) = host::input_multiline(i18n::t("ask-description"), current)
                .ok()
                .flatten()
            else {
                return Ok(After::Stay);
            };
            return update(&[format!("--description={text}")]);
        }
        "add-reviewer" => return add("reviewer", "--reviewers", "ask-reviewer"),
        "add-work-item" => return add("work-item", "--work-items", "ask-work-item"),
        "add-label" => {
            let Some(name) = ask("ask-label", None) else {
                return Ok(After::Stay);
            };
            let body = json!({ "name": name });
            scope.invoke(
                "git",
                "pullRequestLabels",
                &route,
                &[],
                Some(("POST", &body)),
            )?;
            return Ok(After::Detail);
        }
        "comment" | "reply" | "resolve" | "reopen" => {
            let mut with_thread = route.to_vec();
            if request.action != "comment" {
                with_thread.push(("threadId", request.value));
            }
            let (resource, method, body) = match request.action {
                "resolve" => ("pullRequestThreads", "PATCH", json!({ "status": "fixed" })),
                "reopen" => ("pullRequestThreads", "PATCH", json!({ "status": "active" })),
                action => {
                    let Some(text) = host::input_multiline(i18n::t("ask-comment"), None)
                        .ok()
                        .flatten()
                    else {
                        return Ok(After::Stay);
                    };
                    if text.trim().is_empty() {
                        return Ok(After::Stay);
                    }
                    if action == "reply" {
                        (
                            "pullRequestThreadComments",
                            "POST",
                            json!({ "content": text, "parentCommentId": 1 }),
                        )
                    } else {
                        ("pullRequestThreads", "POST", new_thread(&text))
                    }
                }
            };
            scope.invoke("git", resource, &with_thread, &[], Some((method, &body)))?;
            return Ok(After::Detail);
        }
        _ => {}
    }
    Ok(After::Stay)
}
