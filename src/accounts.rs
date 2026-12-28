//! Who `az` is signed in as, and which `az`, on the machine of the project.

use crate::az::{self, AzError};
use crate::fix::Fix;
use crate::util::{array, text};
use crate::{TITLE, i18n};
use openidea_plugin::{Invocation, NotificationLevel, PickItem, Project, host};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub struct Subscription {
    name: String,
    active: bool,
}

#[derive(Serialize)]
pub struct Account {
    user: String,
    subscriptions: Vec<Subscription>,
}

pub struct Overview {
    /// Empty when it could not be asked.
    pub path: String,
    pub version: String,
    pub accounts: Vec<Account>,
}

impl Overview {
    /// What the page draws.
    pub fn dialog(&self) -> Value {
        serde_json::json!({
            "title": i18n::t("accounts"),
            "path": self.path,
            "version": self.version,
            "accounts": self.accounts,
            "unknown": i18n::t("az-path-unknown"),
            "empty": i18n::t("no-accounts"),
            "active": i18n::t("active-subscription"),
            "add": i18n::t("add-account"),
            "choose": i18n::t("choose-az"),
            "close": i18n::t("close"),
        })
    }
}

/// The accounts with their subscriptions, the active one first.
fn group(list: &Value) -> Vec<Account> {
    let mut accounts: Vec<Account> = Vec::new();
    for entry in array(list) {
        let user = text(&entry["user"]);
        let subscription = Subscription {
            name: text(&entry["name"]).to_owned(),
            active: entry["isDefault"] == true,
        };
        match accounts.iter_mut().find(|a| a.user == user) {
            Some(account) => account.subscriptions.push(subscription),
            None => accounts.push(Account {
                user: user.to_owned(),
                subscriptions: vec![subscription],
            }),
        }
    }
    for account in &mut accounts {
        account.subscriptions.sort_by_key(|s| !s.active);
    }
    accounts.sort_by_key(|a| !a.subscriptions.iter().any(|s| s.active));
    accounts
}

/// Where the `az` of the PATH is; the IDE does not tell which one it was given.
fn path(project: Option<&Project>) -> String {
    for finder in ["which", "where"] {
        let command = host::Command::new(finder).args(["az"]);
        if let Ok(out) = host::run_command(&command, project, None)
            && out.status == Some(0)
        {
            return out
                .stdout
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
        }
    }
    String::new()
}

pub fn overview(ctx: &Invocation) -> Result<Overview, AzError> {
    let project = ctx.project();
    let args = [
        "account",
        "list",
        "--query",
        "[].{user:user.name,name:name,isDefault:isDefault}",
    ];
    let list = az::json::<Value>(&args, project.as_ref())?;
    // Only shown: a failure leaves it blank.
    let version = az::json::<Value>(&["version"], project.as_ref())
        .map(|v| text(&v["azure-cli"]).to_owned())
        .unwrap_or_default();
    Ok(Overview {
        path: path(project.as_ref()),
        version,
        accounts: group(&list),
    })
}

/// The native list, for the places outside the panel.
pub fn show(ctx: &Invocation) {
    let overview = match overview(ctx) {
        Ok(overview) => overview,
        Err(error) => return az::report(&error),
    };
    let mut items: Vec<PickItem> = overview
        .accounts
        .iter()
        .map(|account| {
            let names: Vec<String> = account
                .subscriptions
                .iter()
                .map(|s| format!("{}{}", if s.active { "✓ " } else { "" }, s.name))
                .collect();
            PickItem::new(&account.user, &account.user).description(&names.join(" · "))
        })
        .collect();
    if items.is_empty() {
        host::notify(NotificationLevel::Warning, TITLE, i18n::t("no-accounts"));
    }
    let path = if overview.path.is_empty() {
        i18n::t("az-path-unknown")
    } else {
        &overview.path
    };
    items.push(PickItem::new("path", &format!("az {}", overview.version)).description(path));
    items.push(PickItem::new("add", i18n::t("add-account")));
    if host::pick(i18n::t("accounts"), &items)
        .ok()
        .flatten()
        .as_deref()
        == Some("add")
    {
        add();
    }
}

pub fn add() {
    Fix::LoginDevice.run();
}
