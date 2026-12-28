//! Texts the plugin shows while running, in the IDE's language (en, es, zh).

use crate::az::AzError;
use openidea_plugin::host;

/// `key, en, es, zh`.
const TEXTS: &[[&str; 4]] = &[
    [
        "no-organization",
        "Set your organization in Settings › Plugins › Azure Repos.",
        "Indica tu organización en Ajustes › Plugins › Azure Repos.",
        "请在“设置 › 插件 › Azure Repos”中填写组织。",
    ],
    [
        "connected",
        "Connected to Azure DevOps.",
        "Conexión con Azure DevOps correcta.",
        "已连接到 Azure DevOps。",
    ],
    [
        "az-missing",
        "Azure CLI (az) was not found. Install it, then allow the plugin's permission again.",
        "No se encontró Azure CLI (az). Instálalo y vuelve a permitir el permiso del plugin.",
        "未找到 Azure CLI (az)。请安装后重新授予插件权限。",
    ],
    [
        "az-extension",
        "The Azure DevOps extension is missing. Run: az extension add --name azure-devops",
        "Falta la extensión de Azure DevOps. Ejecuta: az extension add --name azure-devops",
        "缺少 Azure DevOps 扩展。请运行：az extension add --name azure-devops",
    ],
    [
        "az-login",
        "You are not signed in. Run: az login",
        "No has iniciado sesión. Ejecuta: az login",
        "尚未登录。请运行：az login",
    ],
    [
        "restricted",
        "Trust this project to let the plugin run az here.",
        "Confía en este proyecto para que el plugin pueda ejecutar az.",
        "请信任此项目，以便插件运行 az。",
    ],
];

pub fn t(key: &str) -> &'static str {
    let locale = host::locale();
    let column = match locale.split(['-', '_']).next() {
        Some("es") => 2,
        Some("zh") => 3,
        _ => 1,
    };
    TEXTS
        .iter()
        .find(|row| row[0] == key)
        .map_or("", |row| row[column])
}

pub fn explain(error: &AzError) -> String {
    match error {
        AzError::Missing => t("az-missing").to_owned(),
        AzError::NoExtension => t("az-extension").to_owned(),
        AzError::NotLoggedIn => t("az-login").to_owned(),
        AzError::Restricted => t("restricted").to_owned(),
        AzError::Failed(message) => message.clone(),
    }
}
