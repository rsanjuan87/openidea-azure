//! What the user can do with a pull request.

use crate::az::{self, PullRequest};
use crate::remote::{self, AzureRepo};
use crate::{TITLE, i18n};
use openidea_plugin::{Invocation, NotificationLevel, Project, RevisionComparison, host};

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
