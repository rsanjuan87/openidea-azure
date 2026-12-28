//! Runs the Azure CLI and reads what it answers.

use crate::i18n;
use openidea_plugin::{Error, NotificationAction, NotificationLevel, Project, host};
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

pub const INSTALL_COMMAND: &str = "install-extension";
pub const INSTALL_ARGS: [&str; 4] = ["extension", "add", "--name", "azure-devops"];

/// Shows why `az` failed; a missing extension comes with a button that installs it.
pub fn report(error: &AzError) {
    let body = i18n::explain(error);
    if *error == AzError::NoExtension {
        let install = NotificationAction::new(i18n::t("install"), INSTALL_COMMAND);
        if host::notify_with_actions(NotificationLevel::Error, crate::TITLE, &body, &[install])
            .is_ok()
        {
            return;
        }
    }
    host::notify(NotificationLevel::Error, crate::TITLE, &body);
}

/// Runs the installation in a terminal of the project's machine, where its output shows.
pub fn install_in_terminal() -> Result<(), Error> {
    host::open_terminal("az extension add", "az", &INSTALL_ARGS.map(str::to_owned))
}

/// Added so `az` never stops to ask a question or colours its output.
const ENV: [(&str, &str); 2] = [
    ("AZURE_EXTENSION_USE_DYNAMIC_INSTALL", "no"),
    ("AZURE_CORE_NO_COLOR", "true"),
];

/// Runs `az` with `args` where the project is (the server of a remote one).
pub fn run(args: &[&str], project: Option<&Project>) -> Result<String, AzError> {
    let _task = task();
    let mut env = ENV.to_vec();
    let out = loop {
        let mut command = host::Command::new("az").args(args);
        for (name, value) in &env {
            command = command.env(name, value);
        }
        match host::run_command(&command, project, None) {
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
    let mut args = args.to_vec();
    args.extend(["--output", "json"]);
    let out = run(&args, project)?;
    // Anything `az` says before the document (notices) is skipped.
    let start = out
        .match_indices(['{', '['])
        .map(|(i, _)| i)
        .find(|&i| i == 0 || out[..i].ends_with('\n'))
        .unwrap_or(0);
    serde_json::from_str(&out[start..]).map_err(|e| AzError::Failed(format!("az: {e}")))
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
#[serde(rename_all = "camelCase")]
struct RawRepository {
    web_url: Option<String>,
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
