pub mod actions;
pub mod az;
pub mod clone;
pub mod config;
pub mod i18n;
pub mod panel;
pub mod remote;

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
            "login" => host::open_terminal("az login", "az", &["login".to_owned()])?,
            "login-device" => host::open_terminal(
                "az login",
                "az",
                &["login".to_owned(), "--use-device-code".to_owned()],
            )?,
            "open-in-browser" => {
                if let Some(pr) = self.panel.find(arg) {
                    host::open_url(&pr.web_url)?;
                }
            }
            "show-changes" => {
                if let Some(pr) = self.panel.find(arg) {
                    actions::show_changes(pr, self.panel.repo.as_ref(), ctx);
                }
            }
            "create" => {
                if actions::create(ctx) {
                    self.reload(ctx);
                }
            }
            "approve" | "reject" => {
                if let Some(pr) = self.panel.find(arg)
                    && actions::vote(pr, id == "approve", self.panel.repo.as_ref(), ctx)
                {
                    self.reload(ctx);
                }
            }
            "checkout" => {
                if let Some(pr) = self.panel.find(arg) {
                    actions::checkout(pr, ctx);
                }
            }
            _ => return Err(Error::NotFound(id.into())),
        }
        Ok(None)
    }
}

impl AzureRepos {
    fn reload(&mut self, ctx: &Invocation) {
        self.panel.refresh(ctx);
        host::refresh_view(panel::VIEW);
    }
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
        Err(error) => host::notify(NotificationLevel::Error, TITLE, &i18n::explain(&error)),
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
