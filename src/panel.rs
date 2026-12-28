//! The pull request tool window.

use crate::az::{self, PullRequest};
use crate::fix::{self, Fix};
use crate::remote::{self, AzureRepo};
use crate::{config, i18n};
use openidea_plugin::views::{Body, Button, TreeItem, View, ViewEvent};
use openidea_plugin::{Invocation, host};

pub const VIEW: &str = "pull-requests";

#[derive(Default)]
pub struct Panel {
    pub prs: Vec<PullRequest>,
    pub selected: Option<u64>,
    /// The repository the list belongs to.
    pub repo: Option<AzureRepo>,
    /// Why there is no list, as shown to the user.
    problem: Option<String>,
    fixes: Vec<Fix>,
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
        let args = [
            "repos".to_owned(),
            "pr".to_owned(),
            "list".to_owned(),
            format!("--organization={}", config.organization.unwrap_or_default()),
            format!("--project={}", repo.project),
            format!("--repository={}", repo.repository),
            "--status=active".to_owned(),
            "--top=100".to_owned(),
        ];
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match az::pull_requests(&args, project.as_ref()) {
            Ok(mut prs) => {
                for pr in prs.iter_mut().filter(|pr| pr.web_url.is_empty()) {
                    pr.web_url = web_url(&repo, pr.id);
                }
                self.prs = prs;
                self.problem = None;
            }
            Err(error) => {
                self.fixes = fix::for_error(&error);
                self.fail(i18n::explain(&error));
            }
        }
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

    pub fn show(&mut self, ctx: &Invocation) -> View {
        self.ensure(ctx);
        self.render()
    }

    pub fn render(&self) -> View {
        let body = if let Some(problem) = &self.problem {
            Body::Message(problem.clone())
        } else if self.prs.is_empty() {
            Body::Message(i18n::t("no-pull-requests").to_owned())
        } else {
            Body::Tree(self.items())
        };
        let mut view = View::new(body)
            .button(Button::new("refresh", i18n::t("refresh")).icon("refresh"))
            .button(
                Button::new("create", i18n::t("create"))
                    .icon("add")
                    .enabled(self.repo.is_some()),
            );
        for fix in &self.fixes {
            view = view
                .button(Button::new(fix.id(), &fix.run_label()).icon("run"))
                .button(Button::new(
                    &format!("copy:{}", fix.id()),
                    &fix.copy_label(),
                ));
        }
        view
    }

    fn items(&self) -> Vec<TreeItem> {
        let mut items = Vec::new();
        for pr in &self.prs {
            let key = format!("pr:{}", pr.id);
            let open = self.selected == Some(pr.id);
            let draft = if pr.draft {
                format!("[{}] ", i18n::t("draft"))
            } else {
                String::new()
            };
            items.push(
                TreeItem::new(&key, &format!("#{} {draft}{}", pr.id, pr.title))
                    .detail(&format!("{} → {} · {}", pr.source, pr.target, pr.author))
                    .expandable(open),
            );
            if !open {
                continue;
            }
            if let Some(description) = pr.description.as_deref().filter(|d| !d.trim().is_empty()) {
                items.push(
                    TreeItem::new(&format!("description:{}", pr.id), description).parent(&key),
                );
            }
            for (index, (reviewer, vote)) in pr.votes.iter().enumerate() {
                let mark = match vote {
                    v if *v > 0 => "✓",
                    v if *v < 0 => "✗",
                    _ => "…",
                };
                items.push(
                    TreeItem::new(
                        &format!("vote:{}:{index}", pr.id),
                        &format!("{reviewer}: {mark}"),
                    )
                    .parent(&key),
                );
            }
        }
        items
    }

    /// The pull request an item key such as `pr:7` names.
    pub fn find(&self, key: Option<&str>) -> Option<&PullRequest> {
        let id = match key {
            Some(key) => key.strip_prefix("pr:")?.parse().ok()?,
            None => self.selected?,
        };
        self.prs.iter().find(|pr| pr.id == id)
    }

    pub fn handle(&mut self, event: ViewEvent, ctx: &Invocation) {
        let pr = |key: &str| key.strip_prefix("pr:").and_then(|id| id.parse().ok());
        match event {
            ViewEvent::Button(id) if id == "refresh" => self.refresh(ctx),
            ViewEvent::Button(id) => {
                if let Some(fix) = id.strip_prefix("copy:").and_then(Fix::from_id) {
                    fix.copy();
                } else if let Some(fix) = Fix::from_id(&id) {
                    fix.run();
                }
                return;
            }
            ViewEvent::Select(key) | ViewEvent::Expand(key) => match pr(&key) {
                Some(id) => self.selected = Some(id),
                None => return,
            },
            ViewEvent::Collapse(key) if pr(&key) == self.selected => self.selected = None,
            _ => return,
        }
        host::refresh_view(VIEW);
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

fn web_url(repo: &AzureRepo, id: u64) -> String {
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
