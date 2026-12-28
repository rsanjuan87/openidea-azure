//! The boards tab: work items as lists and as a board of their states.

use crate::app::{After, Problem, Request};
use crate::az::AzError;
use crate::model::{Action, Detail, Item, Mark, Row};
use crate::scope::Scope;
use crate::util::{array, ask, confirm, decode, encode, link, pick, plain, text};
use crate::{actions, i18n};
use openidea_plugin::Invocation;
use serde_json::Value;

/// The usual order of states; any other comes after, as first seen.
const STATES: [&str; 10] = [
    "New",
    "To Do",
    "Approved",
    "Committed",
    "Active",
    "Doing",
    "In Progress",
    "Resolved",
    "Done",
    "Closed",
];

fn item(work: &Value) -> Item {
    let fields = &work["fields"];
    let kind = text(&fields["System.WorkItemType"]);
    let state = text(&fields["System.State"]);
    let id = work["id"].to_string();
    let title = format!("#{id} {}", text(&fields["System.Title"]));
    let mut item = Item::new(id, title, Mark::new("work-item", kind));
    let assigned = text(&fields["System.AssignedTo"]["displayName"]);
    item.subtitle = [kind, state, assigned]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    item.column = state.to_owned();
    item.person = assigned.to_owned();
    item.checkout = i18n::t("do-checkout").to_owned();
    item
}

pub fn columns(items: &[Item]) -> Vec<String> {
    let mut columns: Vec<String> = Vec::new();
    for item in items {
        if !columns.contains(&item.column) {
            columns.push(item.column.clone());
        }
    }
    columns.sort_by_key(|c| STATES.iter().position(|s| s == c).unwrap_or(STATES.len()));
    columns
}

pub fn list(scope: &Scope, filter: &str) -> Result<Vec<Item>, Problem> {
    let which = match filter {
        "assigned" => {
            "[System.AssignedTo] = @Me AND [System.State] <> 'Closed' AND [System.State] <> 'Removed'"
        }
        "recent" => "[System.ChangedDate] >= @Today - 14",
        _ => "[System.ChangedDate] >= @Today - 90 AND [System.State] <> 'Removed'",
    };
    let wiql = format!(
        "SELECT [System.Id], [System.Title], [System.State], [System.WorkItemType], [System.AssignedTo] \
         FROM WorkItems WHERE [System.TeamProject] = '{}' AND {which} ORDER BY [System.ChangedDate] DESC",
        scope.name.replace('\'', "''")
    );
    let project = format!("--project={}", scope.name);
    let found = scope.json(&[
        "boards",
        "query",
        &scope.org(),
        &project,
        &format!("--wiql={wiql}"),
    ])?;
    Ok(array(&found).iter().take(200).map(item).collect())
}

fn show(scope: &Scope, id: &str) -> Result<Value, AzError> {
    scope.json(&[
        "boards",
        "work-item",
        "show",
        &scope.org(),
        &format!("--id={id}"),
        "--expand=all",
    ])
}

/// The repository and branch of each `vstfs:///Git/Ref/...` link of a work item.
fn linked_branches(work: &Value) -> Vec<(String, String)> {
    array(&work["relations"])
        .iter()
        .filter_map(|relation| {
            let url = text(&relation["url"]).strip_prefix("vstfs:///Git/Ref/")?;
            let reference = decode(url);
            let mut parts = reference.splitn(3, '/');
            let (_, repository, branch) = (parts.next()?, parts.next()?, parts.next()?);
            Some((repository.to_owned(), branch.strip_prefix("GB")?.to_owned()))
        })
        .collect()
}

/// The linked branch of this window's repository.
fn linked_here(scope: &Scope, work: &Value) -> Result<Option<String>, AzError> {
    let links = linked_branches(work);
    let Some(repo) = scope.repo.as_ref().filter(|_| !links.is_empty()) else {
        return Ok(None);
    };
    let project = format!("--project={}", repo.project);
    let repository = format!("--repository={}", repo.repository);
    let shown = scope.json(&["repos", "show", &scope.org(), &project, &repository])?;
    let id = text(&shown["id"]);
    Ok(links
        .into_iter()
        .find(|(r, _)| id.is_empty() || r.eq_ignore_ascii_case(id))
        .map(|(_, branch)| branch))
}

/// `12-fix-login` for work item 12, "Fix Login!".
fn branch_name(id: &str, title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(6)
        .map(str::to_lowercase)
        .collect();
    format!("{id}-{}", words.join("-"))
        .trim_end_matches('-')
        .to_owned()
}

pub fn detail(scope: &Scope, id: &str) -> Result<Detail, AzError> {
    let work = show(scope, id)?;
    let shown = item(&work);
    let ids = [
        "checkout",
        "state",
        "assign-me",
        "assign",
        "add-comment",
        "edit-title",
        "browser",
        "copy-link",
        "delete",
    ];
    let mut detail = Detail {
        title: shown.title,
        subtitle: shown.subtitle,
        person: shown.person,
        actions: Action::menus(&ids),
        ..Default::default()
    };
    let branches = linked_branches(&work)
        .into_iter()
        .map(|(_, b)| Row::new(b).icon("branch"))
        .collect();
    detail.rows(i18n::t("sec-branch"), branches);
    detail.text(
        i18n::t("sec-description"),
        plain(text(&work["fields"]["System.Description"])),
    );
    let route = [("project", scope.name.as_str()), ("workItemId", id)];
    let answer = scope.invoke("wit", "comments", &route, &[], None);
    let rows = match &answer {
        Ok(answer) => array(&answer["comments"])
            .iter()
            .map(|c| {
                let author = text(&c["createdBy"]["displayName"]);
                let mut row = Row::person(author);
                row.text = plain(text(&c["text"]));
                row
            })
            .collect(),
        Err(error) => vec![Row::new(i18n::explain(error)).icon("fail")],
    };
    detail.rows(i18n::t("sec-comments"), rows);
    Ok(detail)
}

fn update(scope: &Scope, id: &str, flag: &str) -> Result<After, AzError> {
    scope.json(&[
        "boards",
        "work-item",
        "update",
        &scope.org(),
        &format!("--id={id}"),
        flag,
    ])?;
    Ok(After::List)
}

pub fn act(scope: &Scope, request: &Request, ctx: &Invocation) -> Result<After, AzError> {
    let id = request.id;
    let url = format!(
        "{}/{}/_workitems/edit/{id}",
        scope.organization,
        encode(&scope.name)
    );
    let project = format!("--project={}", scope.name);
    match request.action {
        "create" => {
            let Some(kind) = pick(
                "ask-type",
                &["Task", "Bug", "User Story", "Product Backlog Item", "Issue"],
            ) else {
                return Ok(After::Stay);
            };
            let Some(title) = ask("ask-title", None) else {
                return Ok(After::Stay);
            };
            let kind = format!("--type={kind}");
            let title = format!("--title={title}");
            scope.json(&[
                "boards",
                "work-item",
                "create",
                &scope.org(),
                &project,
                &kind,
                &title,
            ])?;
            return Ok(After::List);
        }
        "move" => return update(scope, id, &format!("--state={}", request.value)),
        "checkout" => {
            let work = show(scope, id)?;
            if let Some(branch) = linked_here(scope, &work)? {
                actions::checkout_branch(&branch, ctx);
            } else {
                let suggested = branch_name(id, text(&work["fields"]["System.Title"]));
                if let Some(branch) = ask("ask-new-branch", Some(&suggested)) {
                    actions::checkout_new(&branch, ctx);
                }
            }
        }
        "state" => {
            let work = show(scope, id)?;
            let route = [
                ("project", scope.name.as_str()),
                ("type", text(&work["fields"]["System.WorkItemType"])),
            ];
            let answer = scope.invoke("wit", "workItemTypeStates", &route, &[], None)?;
            let states: Vec<&str> = array(&answer["value"])
                .iter()
                .map(|s| text(&s["name"]))
                .collect();
            if let Some(state) = pick("ask-state", &states) {
                return update(scope, id, &format!("--state={state}"));
            }
        }
        "assign-me" => {
            let me = scope.json(&["account", "show", "--query", "user.name"])?;
            return update(scope, id, &format!("--assigned-to={}", text(&me)));
        }
        "assign" => {
            if let Some(person) = ask("ask-reviewer", None) {
                return update(scope, id, &format!("--assigned-to={person}"));
            }
        }
        "edit-title" => {
            if let Some(title) = ask("ask-title", None) {
                return update(scope, id, &format!("--title={title}"));
            }
        }
        "add-comment" => {
            if let Some(comment) = ask("ask-comment", None) {
                update(scope, id, &format!("--discussion={comment}"))?;
                return Ok(After::Detail);
            }
        }
        "delete" => {
            if confirm("confirm-delete", &format!("{} #{id}", scope.name)) {
                let id = format!("--id={id}");
                scope.json(&[
                    "boards",
                    "work-item",
                    "delete",
                    &scope.org(),
                    &project,
                    &id,
                    "--yes",
                ])?;
                return Ok(After::List);
            }
        }
        action => {
            link(action, &url);
        }
    }
    Ok(After::Stay)
}
