pub mod accounts;
pub mod actions;
pub mod ai;
pub mod app;
pub mod az;
pub mod boards;
pub mod clone;
pub mod code;
pub mod config;
pub mod fix;
pub mod i18n;
pub mod model;
pub mod new_pr;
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
    setup: setup::Setup,
    panel: panel::Panel,
    new_pr: new_pr::NewPr,
}

impl Plugin for AzureRepos {
    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "check-connection" => self.setup.open_and_check(),
            "accounts" => setup::open_accounts(),
            "setup" => setup::open(),
            "about" => setup::open_about(),
            "copy-command" => {
                if let Some(fix) = arg.and_then(Fix::from_id) {
                    fix.copy();
                }
            }
            "copy-diagnostics" => {
                let organization = config::effective(remote::pick(&remotes(ctx))).organization;
                fix::copy_text(&fix::diagnostics(organization.as_deref()));
            }
            "create" => self.new_pr.open(ctx),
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
            new_pr::VIEW => {
                if self.new_pr.handle(&message, ctx) {
                    self.reload(ctx);
                    self.apps.relist(&mut self.panel, ctx);
                }
            }
            clone::VIEW => clone::handle_message(&message),
            setup::VIEW | setup::ACCOUNTS_VIEW | setup::ABOUT_VIEW => {
                self.setup.handle(view, &message, ctx)
            }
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
