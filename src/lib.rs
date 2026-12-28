pub mod actions;
pub mod az;
pub mod clone;
pub mod config;
pub mod fix;
pub mod i18n;
pub mod panel;
pub mod remote;

use fix::Fix;
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, Invocation, NotificationLevel, Plugin, host, register_plugin};

const TITLE: &str = "Azure Repos";

#[derive(Default)]
pub struct AzureRepos {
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
        if self.panel.ensure(ctx) {
            host::refresh_view(panel::VIEW);
        }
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
                if actions::vote(&pr, id == "approve", repo.as_ref(), ctx) {
                    self.reload(ctx);
                }
            }
        }
        Ok(())
    }

    fn reload(&mut self, ctx: &Invocation) {
        self.panel.refresh(ctx);
        host::refresh_view(panel::VIEW);
    }
}

fn remotes(ctx: &Invocation) -> Vec<(String, String)> {
    ctx.project()
        .and_then(|p| p.vcs_remotes().ok())
        .unwrap_or_default()
}

fn check_connection(ctx: &Invocation) {
    let project = ctx.project();
    let remotes = project
        .as_ref()
        .and_then(|p| p.vcs_remotes().ok())
        .unwrap_or_default();
    let Some(organization) = config::effective(remote::pick(&remotes)).organization else {
        host::notify(
            NotificationLevel::Warning,
            TITLE,
            i18n::t("no-organization"),
        );
        return;
    };
    let organization = format!("--organization={organization}");
    match az::json::<serde_json::Value>(
        &["devops", "project", "list", &organization],
        project.as_ref(),
    ) {
        Ok(_) => host::notify(NotificationLevel::Info, TITLE, i18n::t("connected")),
        Err(error) => az::report(&error),
    }
}

impl Views for AzureRepos {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        ctx: &Invocation,
    ) -> Result<View, Error> {
        match view {
            panel::VIEW => Ok(self.panel.show(ctx)),
            _ => Err(Error::NotFound(view.into())),
        }
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if view == clone::VIEW
            && let ViewEvent::Message(message) = &event
        {
            clone::handle_message(message);
            return Ok(());
        }
        if view == panel::VIEW {
            if event == ViewEvent::Button("create".into()) {
                if actions::create(ctx) {
                    self.reload(ctx);
                }
                return Ok(());
            }
            self.panel.handle(event, ctx);
        }
        Ok(())
    }
}

register_plugin!(AzureRepos, views);
