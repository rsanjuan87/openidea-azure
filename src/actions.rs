//! What the user can do with a pull request.

use crate::az::{self, PullRequest};
use crate::remote::{self, AzureRepo};
use crate::{TITLE, i18n};
use openidea_plugin::{Invocation, NotificationLevel, PickItem, Project, RevisionComparison, host};

fn warn(body: &str) {
    host::notify(NotificationLevel::Error, TITLE, body);
}

/// Opens the IDE's comparison of what the pull request adds to its target.
pub fn show_changes(pr: &PullRequest, repo: Option<&AzureRepo>, ctx: &Invocation) {
    let Some(project) = ctx.project() else { return };
    let (Some(source), Some(target)) = (&pr.source_commit, &pr.target_commit) else {
        return warn(i18n::t("no-commits"));
    };
    if let Err(error) = compare(pr, source, target, repo, &project) {
        warn(&format!("{} {error}", i18n::t("changes-failed")));
    }
}

fn compare(
    pr: &PullRequest,
    source: &str,
    target: &str,
    repo: Option<&AzureRepo>,
    project: &Project,
) -> Result<(), String> {
    project.vcs_fetch().map_err(|e| e.to_string())?;
    let out = project
        .run_process(
            "git",
            &[
                "merge-base".to_owned(),
                target.to_owned(),
                source.to_owned(),
            ],
            None,
        )
        .map_err(|e| e.to_string())?;
    if out.status != Some(0) {
        return Err(out.stderr.trim().to_owned());
    }
    host::open_revision_comparison(&RevisionComparison {
        repository: repository_root(repo, project)?,
        left: out.stdout.trim().to_owned(),
        right: source.to_owned(),
        left_label: Some(pr.target.clone()),
        right_label: Some(pr.source.clone()),
    })
    .map_err(|e| e.to_string())
}

/// The worktree whose Azure remote is the listed repository, else the project.
fn repository_root(repo: Option<&AzureRepo>, project: &Project) -> Result<String, String> {
    let roots = project.vcs_roots().unwrap_or_default();
    let matching = roots.into_iter().find(|root| {
        let info = project.vcs_repository_at(root).ok().flatten();
        info.is_some_and(|info| remote::pick(&info.remotes).as_ref() == repo)
    });
    match matching {
        Some(root) => Ok(root),
        None => project.root().map_err(|e| e.to_string()),
    }
}

pub fn checkout(pr: &PullRequest, ctx: &Invocation) {
    let Some(project) = ctx.project() else { return };
    let id = format!("--id={}", pr.id);
    match az::run(&["repos", "pr", "checkout", &id], Some(&project)) {
        Ok(_) => host::notify(
            NotificationLevel::Info,
            TITLE,
            &format!("{} {}", i18n::t("checked-out"), pr.source),
        ),
        Err(error) => warn(&i18n::explain(&error)),
    }
}

/// Asks for the fields of a new pull request and creates it; true when it did.
pub fn create(ctx: &Invocation) -> bool {
    let Some(project) = ctx.project() else {
        return false;
    };
    let remotes = project.vcs_remotes().unwrap_or_default();
    let Some(repo) = remote::pick(&remotes) else {
        warn(i18n::t("no-azure-remote"));
        return false;
    };
    let Some(args) = ask_new(&repo, &project) else {
        return false;
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match az::json::<serde_json::Value>(&args, Some(&project)) {
        Ok(_) => {
            host::notify(NotificationLevel::Info, TITLE, i18n::t("created"));
            true
        }
        Err(error) => {
            warn(&i18n::explain(&error));
            false
        }
    }
}

/// The `az` arguments of a new pull request, or `None` when the user backs out.
fn ask_new(repo: &AzureRepo, project: &Project) -> Option<Vec<String>> {
    let ask = |key: &str, value: Option<&str>| host::input(i18n::t(key), value).ok().flatten();
    let required = |key: &str, value: Option<&str>| {
        ask(key, value)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let current = project
        .run_process(
            "git",
            &[
                "rev-parse".to_owned(),
                "--abbrev-ref".to_owned(),
                "HEAD".to_owned(),
            ],
            None,
        )
        .ok()
        .filter(|out| out.status == Some(0))
        .map(|out| out.stdout.trim().to_owned());
    let source = required("ask-source", current.as_deref())?;
    let target = required("ask-target", None)?;
    let title = required("ask-title", None)?;
    let description = ask("ask-description", None)?;
    let choices = [
        PickItem::new("no", i18n::t("no")),
        PickItem::new("yes", i18n::t("yes")),
    ];
    let draft = host::pick(i18n::t("ask-draft"), &choices).ok().flatten()? == "yes";
    let summary = format!("{source} → {target}\n{title}");
    if !host::confirm(i18n::t("confirm-create"), &summary).unwrap_or(false) {
        return None;
    }
    Some(vec![
        "repos".into(),
        "pr".into(),
        "create".into(),
        format!("--organization={}", repo.organization),
        format!("--project={}", repo.project),
        format!("--repository={}", repo.repository),
        format!("--source-branch={source}"),
        format!("--target-branch={target}"),
        format!("--title={title}"),
        format!("--description={description}"),
        format!("--draft={draft}"),
    ])
}

/// Approves or rejects after confirming; true when the vote was sent.
pub fn vote(pr: &PullRequest, approve: bool, repo: Option<&AzureRepo>, ctx: &Invocation) -> bool {
    let (Some(project), Some(repo)) = (ctx.project(), repo) else {
        return false;
    };
    let question = i18n::t(if approve {
        "confirm-approve"
    } else {
        "confirm-reject"
    });
    if !host::confirm(question, &format!("#{} {}", pr.id, pr.title)).unwrap_or(false) {
        return false;
    }
    let organization = format!("--organization={}", repo.organization);
    let id = format!("--id={}", pr.id);
    let vote = format!("--vote={}", if approve { "approve" } else { "reject" });
    let args = ["repos", "pr", "set-vote", &organization, &id, &vote];
    match az::json::<serde_json::Value>(&args, Some(&project)) {
        Ok(_) => true,
        Err(error) => {
            warn(&i18n::explain(&error));
            false
        }
    }
}
