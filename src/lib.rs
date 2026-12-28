pub mod az;
pub mod config;
pub mod i18n;
pub mod remote;

use openidea_plugin::{Error, Invocation, NotificationLevel, Plugin, host, register_plugin};

const TITLE: &str = "Azure Repos";

#[derive(Default)]
pub struct AzureRepos;

impl Plugin for AzureRepos {
    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "check-connection" => check_connection(ctx),
            "login" => host::open_terminal("az login", "az", &["login".to_owned()])?,
            _ => return Err(Error::NotFound(id.into())),
        }
        Ok(None)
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

register_plugin!(AzureRepos);
