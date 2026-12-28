//! Runs the Azure CLI and reads what it answers.

use crate::{fix, i18n};
use openidea_plugin::{Error, NotificationLevel, Project, host};
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Debug, PartialEq, Eq)]
pub enum AzError {
    Missing,
    NoExtension,
    /// Holds what `az` said.
    NotLoggedIn(String),
    /// The system's credential store refused to open, as it does over SSH.
    KeyringLocked(String),
    Restricted,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequest {
    pub id: u64,
    pub title: String,
    pub source: String,
    pub target: String,
    pub author: String,
    pub draft: bool,
    /// `active`, `completed` or `abandoned`.
    pub status: String,
    /// `succeeded`, `conflicts`, `rejectedByPolicy`, `queued`...
    pub merge_status: String,
    pub auto_complete: bool,
    pub repository_id: String,
    /// `2026-12-20`.
    pub created: String,
    /// The clone URL of the fork the source branch lives in.
    pub fork: Option<String>,
    pub description: Option<String>,
    pub source_commit: Option<String>,
    pub target_commit: Option<String>,
    pub votes: Vec<(String, i32)>,
    pub web_url: String,
}

/// Turns what `az` printed on failure into something the user can act on.
pub fn classify(stderr: &str) -> AzError {
    let message = stderr.trim();
    let lower = message.to_ascii_lowercase();
    let has = |needle: &str| lower.contains(needle);
    if has("requires the extension") || has("is misspelled or not recognized") {
        AzError::NoExtension
    } else if has("-25308")
        || has("interaction is not allowed")
        || has("keyringlocked")
        || has("unlock the keyring")
    {
        AzError::KeyringLocked(reason(message))
    } else if has("az login")
        || has("az devops login")
        || has("tf400813")
        || has("run the login command")
    {
        AzError::NotLoggedIn(reason(message))
    } else {
        AzError::Failed(message.to_owned())
    }
}

/// The last line `az` printed, which says what went wrong, shortened.
fn reason(message: &str) -> String {
    let line = message
        .lines()
        .rfind(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim();
    line.trim_start_matches("ERROR:")
        .trim()
        .chars()
        .take(300)
        .collect()
}

fn host_error(error: Error) -> AzError {
    let message = error.to_string();
    if message.contains("was not found on PATH") {
        AzError::Missing
    } else if message.contains("not trusted") {
        AzError::Restricted
    } else {
        AzError::Failed(message)
    }
}

pub const INSTALL_ARGS: [&str; 4] = ["extension", "add", "--name", "azure-devops"];

/// Shows why `az` failed, with buttons for the commands that fix it.
pub fn report(error: &AzError) {
    let body = i18n::explain(error);
    let actions = fix::notification_actions(error);
    let shown = !actions.is_empty()
        && host::notify_with_actions(NotificationLevel::Error, crate::TITLE, &body, &actions)
            .is_ok();
    if !shown {
        host::notify(NotificationLevel::Error, crate::TITLE, &body);
    }
}

/// Added so `az` never stops to ask a question or colours its output.
const ENV: [(&str, &str); 2] = [
    ("AZURE_EXTENSION_USE_DYNAMIC_INSTALL", "no"),
    ("AZURE_CORE_NO_COLOR", "true"),
];

/// Runs `az` with `args` where the project is (the server of a remote one).
pub fn run(args: &[&str], project: Option<&Project>) -> Result<String, AzError> {
    run_with_input(args, project, None)
}

fn run_with_input(
    args: &[&str],
    project: Option<&Project>,
    stdin: Option<&str>,
) -> Result<String, AzError> {
    // `az` replaces `@path` with the file's content, which would then be uploaded.
    let reads_a_file =
        |a: &&str| a.starts_with('@') || a.split_once('=').is_some_and(|(_, v)| v.starts_with('@'));
    if args.iter().any(reads_a_file) {
        return Err(AzError::Failed(crate::i18n::t("at-sign").to_owned()));
    }
    let _task = task();
    let mut env = ENV.to_vec();
    let out = loop {
        let mut command = host::Command::new("az").args(args);
        for (name, value) in &env {
            command = command.env(name, value);
        }
        match host::run_command(&command, project, stdin) {
            Ok(out) => break out,
            Err(error) => {
                // The host refuses a variable the shell already exports: keep the shell's.
                let message = error.to_string();
                let before = env.len();
                env.retain(|(name, _)| {
                    !(message.contains(name) && message.contains("already exists"))
                });
                if env.len() == before {
                    return Err(host_error(error));
                }
            }
        }
    };
    if out.status == Some(0) {
        Ok(out.stdout)
    } else {
        Err(classify(&out.stderr))
    }
}

/// While one is open the host allows the call 60 seconds instead of 5.
fn task() -> host::Task {
    host::begin_task(i18n::t("working"), true)
}

/// Runs `git` in the project; `Err` holds what it printed.
pub fn git(project: &Project, args: &[&str]) -> Result<String, String> {
    let _task = task();
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let out = project
        .run_process("git", &args, None)
        .map_err(|e| e.to_string())?;
    if out.status == Some(0) {
        Ok(out.stdout)
    } else {
        Err(out.stderr.trim().to_owned())
    }
}

pub fn json<T: DeserializeOwned>(args: &[&str], project: Option<&Project>) -> Result<T, AzError> {
    json_with_input(args, project, None)
}

pub fn json_with_input<T: DeserializeOwned>(
    args: &[&str],
    project: Option<&Project>,
    stdin: Option<&str>,
) -> Result<T, AzError> {
    let mut args = args.to_vec();
    args.extend(["--output", "json"]);
    let out = run_with_input(&args, project, stdin)?;
    // Anything `az` says before the document (notices) is skipped.
    let start = out
        .match_indices(['{', '[', '"'])
        .map(|(i, _)| i)
        .find(|&i| i == 0 || out[..i].ends_with('\n'))
        .unwrap_or(0);
    let document = out[start..].trim();
    serde_json::from_str(if document.is_empty() {
        "null"
    } else {
        document
    })
    .map_err(|e| AzError::Failed(format!("az: {e}")))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPullRequest {
    pull_request_id: u64,
    title: String,
    source_ref_name: String,
    target_ref_name: String,
    created_by: RawPerson,
    #[serde(default)]
    is_draft: Option<bool>,
    description: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    merge_status: Option<String>,
    #[serde(default)]
    creation_date: Option<String>,
    #[serde(default)]
    fork_source: Option<RawFork>,
    #[serde(default)]
    auto_complete_set_by: Option<serde_json::Value>,
    last_merge_source_commit: Option<RawCommit>,
    last_merge_target_commit: Option<RawCommit>,
    #[serde(default)]
    reviewers: Option<Vec<RawReviewer>>,
    repository: RawRepository,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPerson {
    display_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCommit {
    commit_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawReviewer {
    display_name: String,
    #[serde(default)]
    vote: i32,
}

#[derive(Deserialize)]
struct RawFork {
    repository: Option<RawForkRepository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawForkRepository {
    remote_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRepository {
    web_url: Option<String>,
    id: Option<String>,
}

impl From<RawPullRequest> for PullRequest {
    fn from(raw: RawPullRequest) -> Self {
        let branch = |name: String| {
            name.strip_prefix("refs/heads/")
                .map(str::to_owned)
                .unwrap_or(name)
        };
        let repository = raw.repository;
        // `az repos pr list` leaves `webUrl` empty; the panel fills it in from the remote.
        let web_url = repository
            .web_url
            .map(|url| format!("{url}/pullrequest/{}", raw.pull_request_id))
            .unwrap_or_default();
        Self {
            id: raw.pull_request_id,
            title: raw.title,
            source: branch(raw.source_ref_name),
            target: branch(raw.target_ref_name),
            author: raw.created_by.display_name,
            draft: raw.is_draft.unwrap_or(false),
            status: raw.status.unwrap_or_else(|| "active".to_owned()),
            merge_status: raw.merge_status.unwrap_or_default(),
            auto_complete: raw.auto_complete_set_by.is_some_and(|v| !v.is_null()),
            repository_id: repository.id.unwrap_or_default(),
            created: raw
                .creation_date
                .unwrap_or_default()
                .chars()
                .take(10)
                .collect(),
            fork: raw
                .fork_source
                .and_then(|f| f.repository)
                .and_then(|r| r.remote_url),
            description: raw.description,
            source_commit: raw.last_merge_source_commit.map(|c| c.commit_id),
            target_commit: raw.last_merge_target_commit.map(|c| c.commit_id),
            votes: raw
                .reviewers
                .unwrap_or_default()
                .into_iter()
                .map(|r| (r.display_name, r.vote))
                .collect(),
            web_url,
        }
    }
}

pub fn pull_requests(
    args: &[&str],
    project: Option<&Project>,
) -> Result<Vec<PullRequest>, AzError> {
    let raw: Vec<RawPullRequest> = json(args, project)?;
    Ok(raw.into_iter().map(PullRequest::from).collect())
}

/// One pull request, as `az repos pr show` prints it.
pub fn pull_request(args: &[&str], project: Option<&Project>) -> Result<PullRequest, AzError> {
    json::<RawPullRequest>(args, project).map(PullRequest::from)
}
