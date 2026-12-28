//! Getting `az` onto the machine of the project.

use crate::fix::DOWNLOAD_PAGE;
use crate::{TITLE, i18n, util};
use openidea_plugin::{NotificationLevel, PickItem, host};

/// Installs `az` for this user only, away from the system's.
const FOR_THE_IDE: &str = r#"import os, subprocess, venv
folder = os.path.expanduser("~/.openidea-azure-cli")
venv.create(folder, with_pip=True)
bin = os.path.join(folder, "Scripts" if os.name == "nt" else "bin")
subprocess.check_call([os.path.join(bin, "python"), "-m", "pip", "install", "azure-cli"])
print("Installed:", os.path.join(bin, "az.cmd" if os.name == "nt" else "az"))
"#;

/// A way to get `az`: its id, the program that does it and what it is given.
const METHODS: [(&str, &str, &[&str]); 3] = [
    ("brew", "brew", &["install", "azure-cli"]),
    (
        "winget",
        "winget",
        &["install", "-e", "--id", "Microsoft.AzureCLI"],
    ),
    ("ide", "python3", &["-c", FOR_THE_IDE]),
];

/// Offers the ways this machine has, and runs the chosen one in a terminal.
pub fn offer() {
    let has = |program: &str| {
        let command = host::Command::new(program).args(["--version"]);
        host::run_command(&command, None, None).is_ok_and(|out| out.status == Some(0))
    };
    let mut items: Vec<PickItem> = METHODS
        .iter()
        .filter(|(_, program, _)| has(program))
        .map(|(id, program, args)| {
            if *id == "ide" {
                PickItem::new(id, i18n::t("install-ide")).description("~/.openidea-azure-cli")
            } else {
                PickItem::new(id, i18n::t("install-global"))
                    .description(&format!("{program} {}", args.join(" ")))
            }
        })
        .collect();
    items.push(PickItem::new("page", i18n::t("download-page")).description(DOWNLOAD_PAGE));
    let Ok(Some(chosen)) = host::pick(i18n::t("download-az"), &items) else {
        return;
    };
    let Some((id, program, args)) = METHODS.iter().find(|m| m.0 == chosen) else {
        return util::open(DOWNLOAD_PAGE);
    };
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    if let Err(error) = host::open_terminal(i18n::t("installing"), program, &args) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    } else if *id == "ide" {
        // The IDE only runs another `az` once it is chosen there.
        host::notify(NotificationLevel::Info, TITLE, i18n::t("az-path-help"));
    }
}
