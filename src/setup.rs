//! The accounts dialog.

use crate::fix::Fix;
use crate::{TITLE, accounts, i18n};
use openidea_plugin::{Invocation, NotificationLevel, host};
use serde_json::{Value, json};

pub const VIEW: &str = "azure-setup";

pub fn open() {
    if let Err(error) = host::reveal_view(VIEW) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    }
}

pub fn handle(message: &str, ctx: &Invocation) {
    let message: Value = serde_json::from_str(message).unwrap_or_default();
    match message["op"].as_str().unwrap_or_default() {
        "ready" => post(ctx),
        // The page closes itself so the terminal is seen.
        "login" => Fix::LoginDevice.run(),
        _ => {}
    }
}

fn post(ctx: &Invocation) {
    let (accounts, empty) = match accounts::list(ctx.project().as_ref()) {
        Ok(accounts) => (accounts, i18n::t("no-accounts").to_owned()),
        Err(error) => (Vec::new(), i18n::explain(&error)),
    };
    let state = json!({
        "accounts": accounts,
        "labels": {
            "title": i18n::t("accounts"),
            "add": i18n::t("add-account"),
            "empty": empty,
            "active": i18n::t("active-subscription"),
        },
    });
    if let Err(error) = host::post_view_message(VIEW, &state.to_string()) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    }
}
