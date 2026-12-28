//! The pull requests of the list, as the page and the commands see them.

use crate::az::{self, AzError, PullRequest};
use crate::fix::{self, Fix};
use crate::remote::{self, AzureRepo};
use crate::{config, i18n};
use openidea_plugin::Invocation;

#[derive(Default)]
pub struct Panel {
    pub prs: Vec<PullRequest>,
    pub selected: Option<u64>,
    /// `active` (default), `mine`, `review` or `completed`.
    pub filter: String,
    /// The repository the list belongs to.
    pub repo: Option<AzureRepo>,
    /// Why there is no list, as shown to the user.
    pub problem: Option<String>,
    pub fixes: Vec<Fix>,
    /// The project root and repository the state was loaded for.
    loaded: Option<(Option<String>, Option<AzureRepo>)>,
}

impl Panel {
    pub fn refresh(&mut self, ctx: &Invocation) {
        self.loaded = Some(current(ctx));
        self.prs.clear();
        self.repo = None;
        self.fixes.clear();
        let project = ctx.project();
        let remotes = match project.as_ref().map(|p| p.vcs_remotes()) {
            Some(Ok(remotes)) => remotes,
            Some(Err(error)) => return self.fail(error.to_string()),
            None => Vec::new(),
        };
        self.repo = remote::pick(&remotes);
        let Some(repo) = self.repo.clone() else {
            return self.fail(i18n::t("no-azure-remote").to_owned());
        };
        let config = config::effective(Some(repo.clone()));
        let status = if self.filter == "completed" { "completed" } else { "active" };
        let mut args = vec![
            "repos".to_owned(),
            "pr".to_owned(),
            "list".to_owned(),
            format!("--organization={}", config.organization.unwrap_or_default()),
            format!("--project={}", repo.project),
            format!("--repository={}", repo.repository),
            format!("--status={status}"),
            "--top=100".to_owned(),
        ];
        let person = match self.filter.as_str() {
            "mine" => Some("--creator"),
            "review" => Some("--reviewer"),
            _ => None,
        };
        if let Some(flag) = person {
            match az::json::<String>(&["account", "show", "--query", "user.name"], project.as_ref()) {
                Ok(name) => args.push(format!("{flag}={name}")),
                Err(error) => return self.fail_az(&error),
            }
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match az::pull_requests(&args, project.as_ref()) {
            Ok(mut prs) => {
                for pr in prs.iter_mut().filter(|pr| pr.web_url.is_empty()) {
                    pr.web_url = web_url(&repo, pr.id);
                }
                self.prs = prs;
                self.problem = None;
            }
            Err(error) => self.fail_az(&error),
        }
    }

    fn fail_az(&mut self, error: &AzError) {
        self.fixes = fix::for_error(error);
        self.problem = Some(i18n::explain(error));
    }

    fn fail(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    /// Loads the list unless it already is the one of the invoking window's
    /// project: one instance serves every window and is dropped when idle.
    /// True when it loaded.
    pub fn ensure(&mut self, ctx: &Invocation) -> bool {
        if self.loaded.as_ref() == Some(&current(ctx)) {
            return false;
        }
        self.selected = None;
        self.refresh(ctx);
        true
    }

    /// The pull request an item key such as `pr:7` names.
    pub fn find(&self, key: Option<&str>) -> Option<&PullRequest> {
        let id = match key {
            Some(key) => key.strip_prefix("pr:").unwrap_or(key).parse().ok()?,
            None => self.selected?,
        };
        self.prs.iter().find(|pr| pr.id == id)
    }

}

fn current(ctx: &Invocation) -> (Option<String>, Option<AzureRepo>) {
    let project = ctx.project();
    let root = project.as_ref().and_then(|p| p.root().ok());
    let remotes = project
        .and_then(|p| p.vcs_remotes().ok())
        .unwrap_or_default();
    (root, remote::pick(&remotes))
}

pub fn web_url(repo: &AzureRepo, id: u64) -> String {
    let encode = |text: &str| -> String {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    format!(
        "{}/{}/_git/{}/pullrequest/{id}",
        repo.organization,
        encode(&repo.project),
        encode(&repo.repository)
    )
}
