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
        warn(&error);
    }
}

fn compare(
    pr: &PullRequest,
    source: &str,
    target: &str,
    repo: Option<&AzureRepo>,
    project: &Project,
) -> Result<(), String> {
    let remote = azure_remote(project)?;
    let unavailable = |error: String| format!("{} {error}", i18n::t("commits-unavailable"));
    // Full ref names can't be read as options.
    let target_ref = format!("refs/heads/{}", pr.target);
    let source_ref = format!("refs/heads/{}", pr.source);
    az::git(project, &["fetch", &remote, &target_ref, &source_ref]).map_err(unavailable)?;
    let base = az::git(project, &["merge-base", target, source]).map_err(unavailable)?;
    host::open_revision_comparison(&RevisionComparison {
        repository: repository_root(repo, project)?,
        left: base.trim().to_owned(),
        right: source.to_owned(),
        left_label: Some(pr.target.clone()),
        right_label: Some(pr.source.clone()),
    })
    .map_err(|e| e.to_string())
}

/// The name of the remote the listed pull requests come from.
fn azure_remote(project: &Project) -> Result<String, String> {
    let remotes = project.vcs_remotes().map_err(|e| e.to_string())?;
    match remote::pick_named(&remotes) {
        Some((name, _)) if !name.starts_with('-') => Ok(name),
        _ => Err(i18n::t("no-azure-remote").to_owned()),
    }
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

/// Switches to the pull request's branch with git itself: `az repos pr checkout`
/// reports success even when git fails, and then pulls into the current branch.
pub fn checkout(pr: &PullRequest, ctx: &Invocation) {
    let (Some(url), Some(project)) = (&pr.fork, ctx.project()) else {
        return checkout_branch(&pr.source, ctx);
    };
    let branch = format!("pr-{}", pr.id);
    report_checkout(switch_to_fork(url, &pr.source, &branch, &project), &branch);
}

/// A fork's branch is fetched from the fork: its name may also exist here.
fn switch_to_fork(url: &str, source: &str, branch: &str, project: &Project) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("git@") {
        return Err(format!("{} {url}", i18n::t("bad-branch")));
    }
    az::git(project, &["fetch", url, &format!("refs/heads/{source}")])?;
    let local = format!("refs/heads/{branch}");
    if az::git(project, &["rev-parse", "--verify", "--quiet", &local]).is_ok() {
        az::git(project, &["switch", branch])?;
        az::git(project, &["merge", "--ff-only", "FETCH_HEAD"])?;
    } else {
        az::git(project, &["switch", "-c", branch, "FETCH_HEAD"])?;
    }
    Ok(())
}

/// Stops at the first git command that fails; nothing is forced.
pub fn switch_to(branch: &str, project: &Project) -> Result<(), String> {
    if branch.starts_with('-') {
        return Err(format!("{} {branch}", i18n::t("bad-branch")));
    }
    let remote = azure_remote(project)?;
    let tracking = format!("{remote}/{branch}");
    az::git(
        project,
        &[
            "fetch",
            &remote,
            &format!("+refs/heads/{branch}:refs/remotes/{tracking}"),
        ],
    )?;
    let local = format!("refs/heads/{branch}");
    if az::git(project, &["rev-parse", "--verify", "--quiet", &local]).is_ok() {
        az::git(project, &["switch", branch])?;
        az::git(project, &["merge", "--ff-only", &tracking])?;
    } else {
        az::git(project, &["switch", "-c", branch, "--track", &tracking])?;
    }
    Ok(())
}

/// Checks out a remote branch and says how it went.
pub fn checkout_branch(branch: &str, ctx: &Invocation) {
    let Some(project) = ctx.project() else { return };
    report_checkout(switch_to(branch, &project), branch);
}

/// Checks out a commit or a tag, detached: asked first, since new commits there
/// belong to no branch.
pub fn checkout_detached(what: &str, tag: bool, from: Option<&str>, ctx: &Invocation) {
    let Some(project) = ctx.project() else { return };
    if what.starts_with('-') {
        return warn(&format!("{} {what}", i18n::t("bad-branch")));
    }
    if !host::confirm(i18n::t("confirm-detached"), what).unwrap_or(false) {
        return;
    }
    let done = azure_remote(&project).and_then(|remote| {
        if tag {
            az::git(&project, &["fetch", &remote, &format!("refs/tags/{what}")])?;
            az::git(&project, &["switch", "--detach", "FETCH_HEAD^{commit}"])?;
        } else {
            // A commit may only be known to the server so far.
            if az::git(&project, &["cat-file", "-e", &format!("{what}^{{commit}}")]).is_err() {
                let mut fetch = vec!["fetch", &remote];
                fetch.extend(from.filter(|r| r.starts_with("refs/")));
                az::git(&project, &fetch)?;
            }
            az::git(&project, &["switch", "--detach", what])?;
        }
        Ok(())
    });
    report_checkout(done, what);
}

/// Switches to a new local branch, or to it when it exists.
pub fn checkout_new(branch: &str, ctx: &Invocation) {
    let Some(project) = ctx.project() else { return };
    if branch.starts_with('-') {
        return warn(&format!("{} {branch}", i18n::t("bad-branch")));
    }
    let local = format!("refs/heads/{branch}");
    let done = if az::git(&project, &["rev-parse", "--verify", "--quiet", &local]).is_ok() {
        az::git(&project, &["switch", branch])
    } else {
        az::git(&project, &["switch", "-c", branch])
    };
    report_checkout(done.map(drop), branch);
}

fn report_checkout(done: Result<(), String>, what: &str) {
    match done {
        Ok(()) => host::notify(
            NotificationLevel::Info,
            TITLE,
            &format!("{} {what}", i18n::t("checked-out")),
        ),
        Err(error) => warn(&error),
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
            az::report(&error);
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
    let current = az::git(project, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .map(|out| out.trim().to_owned());
    let source = required("ask-source", current.as_deref())?;
    let target = required("ask-target", None)?;
    let title = required("ask-title", None)?;
    let description = ask("ask-description", None)?;
    let choices = [
        PickItem::new("no", i18n::t("no")),
        PickItem::new("yes", i18n::t("yes")),
    ];
    let draft = host::pick(i18n::t("ask-draft"), &choices).ok().flatten()? == "yes";
    let summary = format!(
        "{}/{}\n{source} → {target}\n{title}",
        repo.project, repo.repository
    );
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

/// Votes after confirming; `vote` is the page's or command's word for it.
pub fn vote(pr: &PullRequest, vote: &str, repo: Option<&AzureRepo>, ctx: &Invocation) -> bool {
    let (Some(project), Some(repo)) = (ctx.project(), repo) else {
        return false;
    };
    let (question, value) = match vote {
        "approve" => ("confirm-approve", "approve"),
        "suggest" => ("confirm-suggest", "approve-with-suggestions"),
        "wait" => ("confirm-wait", "wait-for-author"),
        "reset" => ("confirm-reset", "reset"),
        _ => ("confirm-reject", "reject"),
    };
    let summary = format!(
        "{}/{}\n#{} {}",
        repo.project, repo.repository, pr.id, pr.title
    );
    if !host::confirm(i18n::t(question), &summary).unwrap_or(false) {
        return false;
    }
    let organization = format!("--organization={}", repo.organization);
    let id = format!("--id={}", pr.id);
    let value = format!("--vote={value}");
    let args = ["repos", "pr", "set-vote", &organization, &id, &value];
    match az::json::<serde_json::Value>(&args, Some(&project)) {
        Ok(_) => true,
        Err(error) => {
            az::report(&error);
            false
        }
    }
}
