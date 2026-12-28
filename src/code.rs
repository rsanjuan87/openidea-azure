//! The code tab: the repository's branches, tags and commits.

use crate::app::{After, Problem, Request};
use crate::az::AzError;
use crate::model::{Action, Detail, Item, Mark, Row};
use crate::remote::AzureRepo;
use crate::scope::Scope;
use crate::util::{array, encode, link, text};
use crate::{actions, fix, i18n};
use openidea_plugin::Invocation;
use serde_json::Value;

fn repository(scope: &Scope) -> Result<&AzureRepo, Problem> {
    scope
        .repo
        .as_ref()
        .ok_or_else(|| Problem::new(i18n::t("no-azure-remote")))
}

/// The newest commits of the repository, or of one branch.
fn commits(scope: &Scope, repo: &AzureRepo, branch: Option<&str>) -> Result<Value, AzError> {
    let route = [
        ("project", repo.project.as_str()),
        ("repositoryId", repo.repository.as_str()),
    ];
    let mut query = vec![("searchCriteria.$top", "50")];
    if let Some(branch) = branch {
        query.push(("searchCriteria.itemVersion.version", branch));
    }
    scope.invoke("git", "commits", &route, &query, None)
}

fn subject(commit: &Value) -> &str {
    text(&commit["comment"]).lines().next().unwrap_or_default()
}

fn author(commit: &Value) -> String {
    let date: String = text(&commit["author"]["date"]).chars().take(10).collect();
    let id: String = text(&commit["commitId"]).chars().take(8).collect();
    format!("{id} · {} · {date}", text(&commit["author"]["name"]))
}

pub fn list(scope: &Scope, filter: &str) -> Result<Vec<Item>, Problem> {
    let repo = repository(scope)?;
    let checkout = i18n::t("do-checkout").to_owned();
    if filter == "commits" {
        let found = commits(scope, repo, None)?;
        return Ok(array(&found["value"])
            .iter()
            .map(|c| {
                let mut item = Item::new(
                    text(&c["commitId"]),
                    subject(c),
                    Mark::new("commit", "Commit"),
                );
                item.subtitle = author(c);
                item.person = text(&c["author"]["name"]).to_owned();
                item.checkout = checkout.clone();
                item
            })
            .collect());
    }
    let (prefix, icon) = if filter == "tags" {
        ("tags/", "tag")
    } else {
        ("heads/", "branch")
    };
    let project = format!("--project={}", repo.project);
    let repository = format!("--repository={}", repo.repository);
    let filter_arg = format!("--filter={prefix}");
    let refs = scope.json(&[
        "repos",
        "ref",
        "list",
        &scope.org(),
        &project,
        &repository,
        &filter_arg,
    ])?;
    Ok(array(&refs)
        .iter()
        .filter_map(|r| {
            let name = text(&r["name"])
                .strip_prefix("refs/")?
                .strip_prefix(prefix)?;
            let mut item = Item::new(
                name,
                name,
                Mark::new(icon, i18n::t(&format!("filter-{filter}"))),
            );
            item.subtitle = text(&r["objectId"]).chars().take(8).collect();
            item.checkout = checkout.clone();
            Some(item)
        })
        .collect())
}

pub fn detail(scope: &Scope, filter: &str, id: &str) -> Result<Detail, AzError> {
    let mut detail = Detail {
        title: id.to_owned(),
        actions: Action::menus(&["checkout", "browser", "copy-link", "copy-name"]),
        ..Default::default()
    };
    let Some(repo) = scope.repo.as_ref() else {
        return Ok(detail);
    };
    if filter == "commits" {
        let route = [
            ("project", repo.project.as_str()),
            ("repositoryId", repo.repository.as_str()),
            ("commitId", id),
        ];
        let commit = scope.invoke("git", "commits", &route, &[], None)?;
        detail.title = subject(&commit).to_owned();
        detail.subtitle = author(&commit);
        detail.person = text(&commit["author"]["name"]).to_owned();
        detail.text(i18n::t("sec-description"), text(&commit["comment"]));
    } else if filter == "branches" {
        let found = commits(scope, repo, Some(id))?;
        let rows = array(&found["value"])
            .iter()
            .take(15)
            .map(|c| {
                let mut row = Row::person(text(&c["author"]["name"]));
                row.text = subject(c).to_owned();
                row.meta = author(c);
                row
            })
            .collect();
        detail.rows(i18n::t("filter-commits"), rows);
    }
    Ok(detail)
}

fn web_url(scope: &Scope, filter: &str, id: &str) -> String {
    let Some(repo) = scope.repo.as_ref() else {
        return scope.organization.clone();
    };
    let base = format!(
        "{}/{}/_git/{}",
        scope.organization,
        encode(&repo.project),
        encode(&repo.repository)
    );
    match filter {
        "commits" => format!("{base}/commit/{}", encode(id)),
        "tags" => format!("{base}?version=GT{}", encode(id)),
        _ => format!("{base}?version=GB{}", encode(id)),
    }
}

pub fn act(
    scope: &Scope,
    filter: &str,
    request: &Request,
    ctx: &Invocation,
) -> Result<After, AzError> {
    let id = request.id;
    match request.action {
        "checkout" if filter == "branches" => actions::checkout_branch(id, ctx),
        "checkout" => actions::checkout_detached(id, filter == "tags", None, ctx),
        "copy-name" => fix::copy_text(id),
        action => {
            link(action, &web_url(scope, filter, id));
        }
    }
    Ok(After::Stay)
}
