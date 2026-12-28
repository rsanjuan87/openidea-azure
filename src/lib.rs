pub mod accounts;
pub mod actions;
pub mod ai;
pub mod app;
pub mod az;
pub mod boards;
pub mod clone;
pub mod code;
pub mod config;
pub mod download;
pub mod fix;
pub mod i18n;
pub mod model;
pub mod panel;
pub mod pipelines;
pub mod prs;
pub mod remote;
pub mod scope;
pub mod setup;
pub mod util;
pub mod yaml;

use fix::Fix;
use openidea_plugin::providers::{CompletionItem, Document, Providers};
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, Invocation, NotificationLevel, Plugin, host, register_plugin};
use openidea_plugin::{McpProvider, Position};

const TITLE: &str = "Azure DevOps";

#[derive(Default)]
pub struct AzureRepos {
    apps: app::Apps,
    panel: panel::Panel,
}

impl Plugin for AzureRepos {
    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "check-connection" => check_connection(ctx),
            "accounts" | "setup" => setup::open(),
            "copy-command" => {
                if let Some(fix) = arg.and_then(Fix::from_id) {
                    fix.copy();
                }
            }
            "copy-diagnostics" => {
                let organization = config::effective(remote::pick(&remotes(ctx))).organization;
                fix::copy_text(&fix::diagnostics(organization.as_deref()));
            }
            "create" => {
                if actions::create(ctx) {
                    self.reload(ctx);
                }
            }
            "open-in-browser" | "show-changes" | "checkout" | "approve" | "reject" => {
                self.on_pull_request(id, ctx, arg)?
            }
            _ => match Fix::from_id(id) {
                Some(fix) => fix.run(),
                None => return Err(Error::NotFound(id.into())),
            },
        }
        Ok(None)
    }
}

impl AzureRepos {
    /// Runs a command on the pull request named by `arg`, else the selected one.
    fn on_pull_request(
        &mut self,
        id: &str,
        ctx: &Invocation,
        arg: Option<&str>,
    ) -> Result<(), Error> {
        self.panel.ensure(ctx);
        let Some(pr) = self.panel.find(arg).cloned() else {
            host::notify(NotificationLevel::Warning, TITLE, i18n::t("select-pr"));
            return Ok(());
        };
        let repo = self.panel.repo.clone();
        match id {
            "open-in-browser" => host::open_url(&pr.web_url)?,
            "show-changes" => actions::show_changes(&pr, repo.as_ref(), ctx),
            "checkout" => actions::checkout(&pr, ctx),
            _ => {
                if actions::vote(&pr, id, repo.as_ref(), ctx) {
                    self.reload(ctx);
                }
            }
        }
        Ok(())
    }

    fn reload(&mut self, ctx: &Invocation) {
        self.panel.refresh(ctx);
    }
}

fn remotes(ctx: &Invocation) -> Vec<(String, String)> {
    ctx.project()
        .and_then(|p| p.vcs_remotes().ok())
        .unwrap_or_default()
}

/// Answered in a dialog, with the `az` that was asked.
pub fn check_connection(ctx: &Invocation) {
    let project = ctx.project();
    let remotes = project
        .as_ref()
        .and_then(|p| p.vcs_remotes().ok())
        .unwrap_or_default();
    let Some(organization) = config::effective(remote::pick(&remotes)).organization else {
        let body = i18n::t("no-organization");
        return answer(NotificationLevel::Warning, i18n::t("not-connected"), body);
    };
    let argument = format!("--organization={organization}");
    let listed =
        az::json::<serde_json::Value>(&["devops", "project", "list", &argument], project.as_ref());
    // Only shown: a failure leaves them out.
    let version = az::json::<serde_json::Value>(&["version"], project.as_ref())
        .ok()
        .and_then(|v| v["azure-cli"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let tool = format!("az {version} · {}", accounts::path(project.as_ref()));
    match listed {
        Ok(_) => {
            let title = format!("✅ {}", i18n::t("connected"));
            let body = format!("{organization}\n{tool}\n\n{}", i18n::t("az-path-help"));
            answer(NotificationLevel::Info, &title, &body);
        }
        Err(error) => {
            let body = format!("{}\n\n{tool}", i18n::explain(&error));
            answer(NotificationLevel::Error, i18n::t("not-connected"), &body);
            // Its buttons run or copy what fixes it.
            az::report(&error);
        }
    }
}

fn answer(level: NotificationLevel, title: &str, body: &str) {
    if host::message(level, title, body).is_err() {
        host::notify(level, title, body);
    }
}

impl Views for AzureRepos {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        _ctx: &Invocation,
    ) -> Result<View, Error> {
        Err(Error::NotFound(view.into()))
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        let ViewEvent::Message(message) = event else {
            return Ok(());
        };
        match view {
            clone::VIEW => clone::handle_message(&message),
            setup::VIEW => setup::handle(&message, ctx),
            _ if self.apps.handle(view, &message, &mut self.panel, ctx) => {}
            _ => return Err(Error::NotFound(view.into())),
        }
        Ok(())
    }
}

impl McpProvider for AzureRepos {
    fn call(&mut self, tool: &str, arguments: &str, ctx: &Invocation) -> Result<String, Error> {
        ai::call(tool, arguments, ctx)
    }
}

impl Providers for AzureRepos {
    fn completion(
        &mut self,
        doc: &Document,
        at: Position,
        _trigger: Option<&str>,
    ) -> Vec<CompletionItem> {
        yaml::completion(doc, at)
    }
}

register_plugin!(AzureRepos, views, mcp, providers);
