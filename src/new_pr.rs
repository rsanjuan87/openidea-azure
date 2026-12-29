//! The new pull request dialog: the branches it offers, the texts it takes from
//! the commits, and the creation itself, pushing the source first when needed.

use crate::remote::{self, AzureRepo};
use crate::{TITLE, az, i18n, util};
use openidea_plugin::host::{self, Project};
use openidea_plugin::{Invocation, NotificationLevel};
use serde_json::{Value, json};

pub const VIEW: &str = "azure-new-pr";

/// What Azure takes as a description, in characters.
const DESCRIPTION_LIMIT: usize = 4000;

/// Shows the dialog when the project has an Azure remote.
pub fn reveal_for(ctx: &Invocation) {
    match target(ctx) {
        Some(_) => reveal(),
        None => warn(i18n::t("no-azure-remote")),
    }
}

/// Shows the dialog; its page asks for the branches once loaded.
fn reveal() {
    if let Err(error) = host::reveal_view(VIEW) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    }
}

#[derive(Default)]
pub struct NewPr {
    /// The branch whose menu opened the dialog, until the page asks.
    requested: Option<String>,
}

/// Where a dialog's message runs.
struct Target {
    project: Project,
    remote: String,
    repo: AzureRepo,
}

fn warn(text: &str) {
    host::notify(NotificationLevel::Warning, TITLE, text);
}

fn target(ctx: &Invocation) -> Option<Target> {
    let project = ctx.project()?;
    let remotes = project.vcs_remotes().unwrap_or_default();
    let (remote, repo) = remote::pick_named(&remotes)?;
    Some(Target {
        project,
        remote,
        repo,
    })
}

impl NewPr {
    /// Opens the dialog, on the branch of the Git menu when it came from one.
    pub fn open(&mut self, ctx: &Invocation) {
        self.requested = None;
        let Some(at) = target(ctx) else {
            return warn(i18n::t("no-azure-remote"));
        };
        if let Some(context) = ctx.git_action_context()
            && let Some(branch) = context.branch
        {
            // The project may be a folder inside its repository.
            let root = az::git(&at.project, &["rev-parse", "--show-toplevel"]).unwrap_or_default();
            let root = root.trim();
            let here = |other: &String| other.trim_end_matches('/') == root.trim_end_matches('/');
            if !context.repositories.is_empty() && !context.repositories.iter().any(here) {
                return warn(i18n::t("other-repository"));
            }
            let name = if branch.remote {
                match branch.name.strip_prefix(&format!("{}/", at.remote)) {
                    Some(name) => name.to_owned(),
                    None => return warn(i18n::t("no-azure-remote")),
                }
            } else {
                branch.name
            };
            self.requested = Some(name);
        }
        reveal();
    }

    /// Answers the page; true when a pull request was created.
    pub fn handle(&mut self, message: &str, ctx: &Invocation) -> bool {
        let message: Value = serde_json::from_str(message).unwrap_or_default();
        let field = |name: &str| message[name].as_str().unwrap_or_default().trim().to_owned();
        let Some(at) = target(ctx) else {
            post(json!({ "error": i18n::t("no-azure-remote") }));
            return false;
        };
        let (source, into) = (field("source"), field("target"));
        match field("op").as_str() {
            "ready" => {
                post(self.start(&at));
                false
            }
            "fill" => {
                let part = field("field");
                post(match fill(&at, &source, &into, &part) {
                    Ok(text) => json!({ "fill": { "field": part, "text": text } }),
                    Err(error) => json!({ "error": error }),
                });
                false
            }
            "create" => {
                let done = create(
                    &at,
                    &source,
                    &into,
                    &field("title"),
                    &field("description"),
                    message["draft"].as_bool().unwrap_or_default(),
                );
                match done {
                    Ok(true) => {
                        host::notify(NotificationLevel::Info, TITLE, i18n::t("created"));
                        post(json!({ "done": true }));
                        true
                    }
                    // Not pushed: the dialog stays as it was.
                    Ok(false) => {
                        post(json!({}));
                        false
                    }
                    Err(error) => {
                        post(json!({ "error": error }));
                        false
                    }
                }
            }
            _ => false,
        }
    }

    /// The first state: the branches and the two preselected.
    fn start(&mut self, at: &Target) -> Value {
        let git = |args: &[&str]| az::git(&at.project, args).unwrap_or_default();
        let prefix = format!("refs/remotes/{}/", at.remote);
        let refs = git(&[
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            prefix.trim_end_matches('/'),
        ]);
        let local: Vec<&str> = refs
            .lines()
            .filter_map(|r| r.strip_prefix("refs/heads/"))
            .collect();
        let remote: Vec<&str> = refs
            .lines()
            .filter_map(|r| r.strip_prefix(&prefix))
            .filter(|name| *name != "HEAD")
            .collect();
        let source = self.requested.take().unwrap_or_else(|| {
            let current = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
            let current = current.trim();
            if current == "HEAD" { "" } else { current }.to_owned()
        });
        let head = git(&[
            "symbolic-ref",
            "--quiet",
            &format!("refs/remotes/{}/HEAD", at.remote),
        ]);
        let into = head.trim().strip_prefix(&prefix).map_or_else(
            || {
                ["main", "master"]
                    .into_iter()
                    .find(|name| remote.contains(name))
                    .unwrap_or_default()
            },
            |name| name,
        );
        let labels = [
            ("source", "ask-source"),
            ("target", "ask-target"),
            ("title", "ask-title"),
            ("description", "ask-description"),
            ("draft", "draft"),
            ("fromBranch", "from-branch"),
            ("local", "branches-local"),
            ("remote", "branches-remote"),
            ("search", "search"),
            ("cancel", "cancel"),
            ("create", "create-button"),
        ];
        let labels: serde_json::Map<String, Value> = labels
            .iter()
            .map(|(name, key)| ((*name).to_owned(), i18n::t(key).into()))
            .collect();
        json!({ "labels": labels, "local": local, "remote": remote, "source": source, "target": into })
    }
}

fn post(state: Value) {
    if let Err(error) = host::post_view_message(VIEW, &state.to_string()) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    }
}

/// Refuses what cannot name the two branches of a pull request.
fn check(source: &str, into: &str) -> Result<(), String> {
    if source.is_empty() || into.is_empty() {
        return Err(i18n::t("fill-required").to_owned());
    }
    if let Some(name) = [source, into].iter().find(|name| name.starts_with('-')) {
        return Err(format!("{} {name}", i18n::t("bad-branch")));
    }
    if source == into {
        return Err(i18n::t("same-branch").to_owned());
    }
    Ok(())
}

/// The full ref of a branch, the local one or the server's first.
fn full_ref(at: &Target, name: &str, server_first: bool) -> Result<String, String> {
    let mut refs = [
        format!("refs/heads/{name}"),
        format!("refs/remotes/{}/{name}", at.remote),
    ];
    if server_first {
        refs.reverse();
    }
    refs.into_iter()
        .find(|r| az::git(&at.project, &["rev-parse", "--verify", "--quiet", r]).is_ok())
        .ok_or_else(|| format!("{} {name}", i18n::t("bad-branch")))
}

/// The title or description the commits of `source` that `into` lacks suggest.
fn fill(at: &Target, source: &str, into: &str, part: &str) -> Result<String, String> {
    check(source, into)?;
    let range = format!(
        "{}..{}",
        full_ref(at, into, true)?,
        full_ref(at, source, false)?
    );
    let args = ["log", "--reverse", "--format=%s%x1f%b%x1e", &range, "--"];
    let log = az::git(&at.project, &args)?;
    let commits: Vec<(&str, &str)> = log
        .split('\x1e')
        .filter_map(|c| c.trim().split_once('\x1f'))
        .map(|(subject, body)| (subject.trim(), body.trim()))
        .collect();
    let text = match (commits.as_slice(), part) {
        ([], _) => return Err(i18n::t("no-commits").to_owned()),
        ([(subject, _)], "title") => (*subject).to_owned(),
        (_, "title") => words(source),
        ([(subject, "")], _) => (*subject).to_owned(),
        ([(_, body)], _) => (*body).to_owned(),
        (many, _) => many.iter().map(bullet).collect::<Vec<_>>().join("\n"),
    };
    Ok(text.chars().take(DESCRIPTION_LIMIT).collect())
}

fn bullet((subject, body): &(&str, &str)) -> String {
    let mut out = format!("- {subject}");
    for line in body.lines() {
        out.push_str("\n  ");
        out.push_str(line);
    }
    out
}

/// `feature/add-login` as `Add login`.
fn words(branch: &str) -> String {
    let last = branch.rsplit('/').next().unwrap_or(branch);
    let text = last.replace(['-', '_'], " ");
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Pushes the source when the server lacks its commits; false when declined.
fn push(at: &Target, source: &str) -> Result<bool, String> {
    let local = format!("refs/heads/{source}");
    let git = |args: &[&str]| az::git(&at.project, args);
    // Only on the server: nothing to send.
    let Ok(tip) = git(&["rev-parse", "--verify", "--quiet", &local]) else {
        return Ok(true);
    };
    let listed = git(&["ls-remote", "--heads", &at.remote, &local])?;
    let server = listed.split_whitespace().next();
    let tip = tip.trim();
    // Without the server's commit git cannot tell whether it already has ours.
    if let Some(server) = server
        && git(&["cat-file", "-e", server]).is_err()
    {
        git(&["fetch", &at.remote, &local])?;
    }
    let sent = server.is_some_and(|server| {
        server == tip || git(&["merge-base", "--is-ancestor", tip, server]).is_ok()
    });
    if sent {
        return Ok(true);
    }
    if !util::confirm("confirm-push", source) {
        return Ok(false);
    }
    git(&["push", &at.remote, &format!("{local}:{local}")])?;
    Ok(true)
}

/// Creates the pull request; false when the push it needs was declined.
fn create(
    at: &Target,
    source: &str,
    into: &str,
    title: &str,
    description: &str,
    draft: bool,
) -> Result<bool, String> {
    check(source, into)?;
    if title.is_empty() {
        return Err(i18n::t("fill-required").to_owned());
    }
    if !push(at, source)? {
        return Ok(false);
    }
    let args = [
        "repos".to_owned(),
        "pr".to_owned(),
        "create".to_owned(),
        format!("--organization={}", at.repo.organization),
        format!("--project={}", at.repo.project),
        format!("--repository={}", at.repo.repository),
        format!("--source-branch={source}"),
        format!("--target-branch={into}"),
        format!("--title={title}"),
        format!("--description={description}"),
        format!("--draft={draft}"),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    az::json::<Value>(&args, Some(&at.project)).map_err(|error| i18n::explain(&error))?;
    Ok(true)
}
