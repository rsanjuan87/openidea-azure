//! Who `az` is signed in as, on the machine of the project.

use crate::az;
use crate::fix::Fix;
use crate::util::{array, text};
use crate::{TITLE, i18n};
use openidea_plugin::{Invocation, NotificationLevel, PickItem, host};

/// Lists the signed-in accounts and offers to add one.
pub fn show(ctx: &Invocation) {
    let args = [
        "account",
        "list",
        "--query",
        "[].{user:user.name,name:name,isDefault:isDefault}",
    ];
    let accounts = match az::json::<serde_json::Value>(&args, ctx.project().as_ref()) {
        Ok(accounts) => accounts,
        Err(error) => return az::report(&error),
    };
    let mut items: Vec<PickItem> = array(&accounts)
        .iter()
        .enumerate()
        .map(|(i, account)| {
            let mark = if account["isDefault"] == true {
                "✓ "
            } else {
                ""
            };
            let label = format!(
                "{mark}{} · {}",
                text(&account["user"]),
                text(&account["name"])
            );
            PickItem::new(&i.to_string(), &label)
        })
        .collect();
    if items.is_empty() {
        host::notify(NotificationLevel::Warning, TITLE, i18n::t("no-accounts"));
    }
    items.push(PickItem::new("add", i18n::t("add-account")));
    if host::pick(i18n::t("accounts"), &items)
        .ok()
        .flatten()
        .as_deref()
        == Some("add")
    {
        Fix::LoginDevice.run();
    }
}
