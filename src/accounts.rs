//! Who `az` is signed in as, and which `az`, on the machine of the project.

use crate::az::{self, AzError};
use crate::util::{array, text};
use openidea_plugin::{Project, host};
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
pub fn path(project: Option<&Project>) -> String {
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

pub fn list(project: Option<&Project>) -> Result<Vec<Account>, AzError> {
    let args = [
        "account",
        "list",
        "--query",
        "[].{user:user.name,name:name,isDefault:isDefault}",
    ];
    Ok(group(&az::json::<Value>(&args, project)?))
}
