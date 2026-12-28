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
        "Azure CLI (az) was not found on the machine where the project is. Install it there, then allow the plugin's permission again.",
        "No se encontró Azure CLI (az) en la máquina donde está el proyecto. Instálalo allí y vuelve a permitir el permiso del plugin.",
        "在项目所在的机器上未找到 Azure CLI (az)。请在该机器上安装后重新授予插件权限。",
    ],
    [
        "az-extension",
        "The Azure DevOps extension is missing. On the machine where the project is, run: az extension add --name azure-devops",
        "Falta la extensión de Azure DevOps. En la máquina donde está el proyecto, ejecuta: az extension add --name azure-devops",
        "缺少 Azure DevOps 扩展。请在项目所在的机器上运行：az extension add --name azure-devops",
    ],
    [
        "az-login",
        "You are not signed in. On the machine where the project is, run: az login (over SSH: az login --use-device-code)",
        "No has iniciado sesión. En la máquina donde está el proyecto, ejecuta: az login (por SSH: az login --use-device-code)",
        "尚未登录。请在项目所在的机器上运行：az login（通过 SSH：az login --use-device-code）",
    ],
    [
        "restricted",
        "Trust this project to let the plugin run az here.",
        "Confía en este proyecto para que el plugin pueda ejecutar az.",
        "请信任此项目，以便插件运行 az。",
    ],
    [
        "no-azure-remote",
        "This project has no Azure DevOps remote.",
        "Este proyecto no tiene un remoto de Azure DevOps.",
        "此项目没有 Azure DevOps 远程仓库。",
    ],
    [
        "no-pull-requests",
        "No active pull requests.",
        "No hay pull requests activos.",
        "没有活动的拉取请求。",
    ],
    [
        "no-commits",
        "Azure DevOps reports no commits for this pull request yet.",
        "Azure DevOps aún no informa commits para este pull request.",
        "Azure DevOps 尚未提供此拉取请求的提交。",
    ],
    ["checked-out", "Checked out", "Rama activa:", "已检出"],
    ["ask-source", "Source branch", "Rama de origen", "源分支"],
    ["ask-target", "Target branch", "Rama de destino", "目标分支"],
    ["ask-title", "Title", "Título", "标题"],
    ["ask-description", "Description", "Descripción", "描述"],
    [
        "ask-draft",
        "Create as draft?",
        "¿Crear como borrador?",
        "创建为草稿？",
    ],
    ["yes", "Yes", "Sí", "是"],
    ["no", "No", "No", "否"],
    [
        "confirm-create",
        "Create this pull request?",
        "¿Crear este pull request?",
        "创建此拉取请求？",
    ],
    [
        "confirm-approve",
        "Approve this pull request?",
        "¿Aprobar este pull request?",
        "批准此拉取请求？",
    ],
    [
        "confirm-reject",
        "Reject this pull request?",
        "¿Rechazar este pull request?",
        "拒绝此拉取请求？",
    ],
    [
        "created",
        "Pull request created.",
        "Pull request creado.",
        "拉取请求已创建。",
    ],
    [
        "create",
        "New pull request",
        "Nuevo pull request",
        "新建拉取请求",
    ],
    [
        "working",
        "Azure Repos: working…",
        "Azure Repos: trabajando…",
        "Azure Repos：处理中…",
    ],
    [
        "commits-unavailable",
        "The pull request's commits are not available (from a fork?):",
        "Los commits del pull request no están disponibles (¿viene de un fork?):",
        "无法获取该拉取请求的提交（来自分叉？）：",
    ],
    [
        "bad-branch",
        "Refusing to check out a branch with this name:",
        "No se hace checkout de una rama con este nombre:",
        "拒绝检出此名称的分支：",
    ],
    [
        "select-pr",
        "Select a pull request in the Azure Repos panel first.",
        "Selecciona antes un pull request en el panel Azure Repos.",
        "请先在 Azure Repos 面板中选择一个拉取请求。",
    ],
    [
        "install",
        "Install extension",
        "Instalar extensión",
        "安装扩展",
    ],
    [
        "keyring-locked",
        "The system keychain is locked on the machine where the project is, so az can't read your sign-in (usual over SSH). On macOS run there: security unlock-keychain. Or sign in with: az login --use-device-code",
        "El llavero del sistema está bloqueado en la máquina donde está el proyecto y az no puede leer tu sesión (habitual por SSH). En macOS ejecuta allí: security unlock-keychain. O inicia sesión con: az login --use-device-code",
        "项目所在机器的系统钥匙串已锁定，az 无法读取您的登录信息（SSH 下常见）。在 macOS 上请在该机器运行：security unlock-keychain。或使用：az login --use-device-code 登录",
    ],
    ["run", "Run", "Ejecutar", "运行"],
    ["copy", "Copy", "Copiar", "复制"],
    ["copied", "Copied:", "Copiado:", "已复制："],
    ["refresh", "Refresh", "Actualizar", "刷新"],
    ["draft", "Draft", "Borrador", "草稿"],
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
        AzError::NotLoggedIn(reason) => format!("{}\naz: {reason}", t("az-login")),
        AzError::KeyringLocked(reason) => format!("{}\naz: {reason}", t("keyring-locked")),
        AzError::Restricted => t("restricted").to_owned(),
        AzError::Failed(message) => message.clone(),
    }
}
