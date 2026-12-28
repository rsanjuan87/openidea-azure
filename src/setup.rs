//! The plugin's dialogs: the accounts, the `az` in use with getting it and the
//! connection, and the disclaimer with the donation links. The Settings window shows no terminal nor browser for a
//! plugin, so what needs one runs here and its output is shown.

use crate::az::AzError;
use crate::fix::{self, DOWNLOAD_PAGE};
use crate::{TITLE, accounts, az, config, i18n, remote};
use openidea_plugin::host::{self, Child};
use openidea_plugin::{Invocation, NotificationLevel};
use qrcode::{QrCode, render::svg};
use serde_json::{Value, json};

pub const VIEW: &str = "azure-setup";
pub const ACCOUNTS_VIEW: &str = "azure-accounts";
pub const ABOUT_VIEW: &str = "azure-about";

/// Where the author takes donations: id, name and link.
const DONATIONS: [(&str, &str, &str); 2] = [
    (
        "sponsors",
        "GitHub Sponsors",
        "https://github.com/sponsors/rsanjuan87",
    ),
    ("paypal", "PayPal", "https://paypal.me/rsanjuan87"),
];

/// What is kept of a job's output.
const LOG_LIMIT: usize = 16 * 1024;

/// A way to get `az`: its id, the program that does it and what it is given.
const METHODS: [(&str, &str, &[&str]); 2] = [
    ("brew", "brew", &["install", "azure-cli"]),
    (
        "winget",
        "winget",
        &["install", "-e", "--id", "Microsoft.AzureCLI"],
    ),
];

struct Job {
    /// The dialog that shows it.
    view: &'static str,
    title: String,
    child: Child,
    log: String,
    status: Option<i32>,
}

#[derive(Default)]
pub struct Setup {
    path: String,
    version: Option<String>,
    accounts: Vec<accounts::Account>,
    methods: Vec<&'static str>,
    /// Whether it worked, what to say and what would fix it.
    check: Option<(bool, String, Option<&'static str>)>,
    /// Asked for before the page was there to show it.
    check_wanted: bool,
    job: Option<Job>,
    /// The dialog that sent the last message.
    view: &'static str,
    /// The donation link last copied.
    copied: Option<&'static str>,
}

/// The link as a QR code, in SVG: black on white so any theme can be scanned.
fn qr(url: &str) -> String {
    QrCode::new(url).map_or_else(
        |_| String::new(),
        |code| code.render::<svg::Color>().min_dimensions(200, 200).build(),
    )
}

pub fn open() {
    reveal(VIEW);
}

pub fn open_accounts() {
    reveal(ACCOUNTS_VIEW);
}

pub fn open_about() {
    reveal(ABOUT_VIEW);
}

fn reveal(view: &str) {
    if let Err(error) = host::reveal_view(view) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    }
}

impl Setup {
    pub fn open_and_check(&mut self) {
        self.check_wanted = true;
        open();
    }

    pub fn handle(&mut self, view: &str, message: &str, ctx: &Invocation) {
        self.view = match view {
            ACCOUNTS_VIEW => ACCOUNTS_VIEW,
            ABOUT_VIEW => ABOUT_VIEW,
            _ => VIEW,
        };
        let message: Value = serde_json::from_str(message).unwrap_or_default();
        let value = message["value"].as_str().unwrap_or_default();
        match message["op"].as_str().unwrap_or_default() {
            "ready" if self.view == ABOUT_VIEW => self.copied = None,
            "copy" => {
                let Some((id, _, url)) = DONATIONS.iter().find(|d| d.0 == value) else {
                    return;
                };
                fix::copy_text(url);
                self.copied = Some(id);
            }
            "ready" => {
                self.load(ctx);
                if std::mem::take(&mut self.check_wanted) {
                    self.check(ctx);
                }
            }
            "check" => self.check(ctx),
            "login" => self.start(
                i18n::t("add-account"),
                "az",
                &["login", "--use-device-code"],
                ctx,
            ),
            "install" => {
                let offered = self.methods.contains(&value);
                if let Some((_, program, args)) = METHODS.iter().find(|m| offered && m.0 == value) {
                    self.start(i18n::t("installing"), program, args, ctx);
                }
            }
            "extension" => self.start(
                i18n::t("install-extension"),
                "az",
                &["extension", "add", "--name", "azure-devops"],
                ctx,
            ),
            "poll" => self.poll(ctx),
            "input" => {
                if let Some(job) = &self.job
                    && let Err(error) = job.child.write(&format!("{value}\n"))
                {
                    host::notify(NotificationLevel::Error, TITLE, &error.to_string());
                }
            }
            // Dropping the handle ends the program.
            "cancel" => self.job = None,
            "choose" => {
                // Shown only by a project window; the page says where else to look.
                let _ = host::open_permissions();
            }
            _ => return,
        }
        self.post();
    }

    fn load(&mut self, ctx: &Invocation) {
        let project = ctx.project();
        let version = az::json::<Value>(&["version"], project.as_ref());
        self.version = version
            .ok()
            .and_then(|v| v["azure-cli"].as_str().map(str::to_owned));
        self.methods.clear();
        self.accounts.clear();
        self.path.clear();
        if self.version.is_some() {
            self.path = accounts::path(project.as_ref());
            self.accounts = accounts::list(project.as_ref()).unwrap_or_default();
            return;
        }
        for (id, program, _) in METHODS {
            let command = host::Command::new(program).args(["--version"]);
            if host::run_command(&command, project.as_ref(), None)
                .is_ok_and(|out| out.status == Some(0))
            {
                self.methods.push(id);
            }
        }
    }

    fn check(&mut self, ctx: &Invocation) {
        let project = ctx.project();
        let remotes = project
            .as_ref()
            .and_then(|p| p.vcs_remotes().ok())
            .unwrap_or_default();
        let organization = config::effective(remote::pick(&remotes)).organization;
        self.check = Some(match organization {
            None => (false, i18n::t("no-organization").to_owned(), None),
            Some(organization) => {
                let argument = format!("--organization={organization}");
                match az::json::<Value>(&["devops", "project", "list", &argument], project.as_ref())
                {
                    Ok(_) => (
                        true,
                        format!("{} · {organization}", i18n::t("connected")),
                        None,
                    ),
                    Err(error) => {
                        let fix = matches!(error, AzError::NoExtension).then_some("extension");
                        (false, i18n::explain(&error), fix)
                    }
                }
            }
        });
    }

    fn start(&mut self, title: &str, program: &str, args: &[&str], ctx: &Invocation) {
        if self.job.as_ref().is_some_and(|j| j.status.is_none()) {
            return;
        }
        let mut command = host::Command::new(program).args(args.iter().copied());
        if program == "az" {
            // Otherwise it stops to ask which subscription to use.
            command = command.env("AZURE_CORE_LOGIN_EXPERIENCE_V2", "off");
        }
        match host::start(&command, ctx.project().as_ref()) {
            Ok(child) => {
                self.job = Some(Job {
                    view: self.view,
                    title: title.to_owned(),
                    child,
                    log: String::new(),
                    status: None,
                });
            }
            Err(error) => host::notify(NotificationLevel::Error, TITLE, &error.to_string()),
        }
    }

    fn poll(&mut self, ctx: &Invocation) {
        let Some(job) = self.job.as_mut().filter(|j| j.status.is_none()) else {
            return;
        };
        match job.child.poll(LOG_LIMIT as u32) {
            Ok(chunk) => {
                job.log.push_str(&chunk.stdout);
                job.log.push_str(&chunk.stderr);
                let mut start = job.log.len().saturating_sub(LOG_LIMIT);
                while !job.log.is_char_boundary(start) {
                    start += 1;
                }
                job.log.drain(..start);
                job.status = chunk.status;
            }
            Err(error) => {
                job.log.push_str(&error.to_string());
                job.status = Some(-1);
            }
        }
        if job.status.is_some() {
            self.load(ctx);
            // What the job did may have changed the answer.
            if self.check.is_some() {
                self.check(ctx);
            }
        }
    }

    fn post(&self) {
        let labels = [
            ("az", "az-cli"),
            ("choose", "choose-az"),
            ("chooseHint", "az-path-help"),
            ("missing", "err-missing"),
            ("download", "download-az"),
            ("global", "install-global"),
            ("page", "download-page"),
            ("check", "check-connection"),
            ("extension", "install-extension"),
            ("accounts", "accounts"),
            ("add", "add-account"),
            ("empty", "no-accounts"),
            ("active", "active-subscription"),
            ("cancel", "cancel"),
            ("send", "send"),
            ("done", "job-done"),
            ("failed", "job-failed"),
            ("running", "job-running"),
            ("disclaimerTitle", "disclaimer-title"),
            ("disclaimer", "disclaimer"),
            ("donationsTitle", "donations-title"),
            ("donations", "donations"),
            ("copy", "copy-link"),
            ("copied", "link-copied"),
        ];
        let labels: serde_json::Map<String, Value> = labels
            .iter()
            .map(|(name, key)| ((*name).to_owned(), i18n::t(key).into()))
            .collect();
        let state = json!({
            "section": match self.view {
                ACCOUNTS_VIEW => "accounts",
                ABOUT_VIEW => "about",
                _ => "cli",
            },
            "donations": DONATIONS.map(|(id, name, url)| json!({ "id": id, "name": name, "url": url, "qr": qr(url) })),
            "copied": self.copied,
            "labels": labels,
            "path": self.path,
            "version": self.version,
            "page": DOWNLOAD_PAGE,
            "methods": self.methods.iter().filter_map(|id| METHODS.iter().find(|m| m.0 == *id)).map(|(id, program, args)| json!({
                "id": id,
                "line": format!("{program} {}", args.join(" ")),
            })).collect::<Vec<_>>(),
            "check": self.check.as_ref().map(|(ok, text, fix)| json!({ "ok": ok, "text": text, "fix": fix })),
            "accounts": self.accounts,
            "job": self.job.as_ref().filter(|job| job.view == self.view).map(|job| json!({
                "title": job.title, "log": job.log,
                "running": job.status.is_none(), "ok": job.status == Some(0),
            })),
        });
        if let Err(error) = host::post_view_message(self.view, &state.to_string()) {
            host::notify(NotificationLevel::Error, TITLE, &error.to_string());
        }
    }
}
