# Azure Repos Plugin Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Plugin de OpenIDEA para configurar Azure DevOps, clonar repositorios y gestionar pull requests.

**Architecture:** Componente WebAssembly en Rust sobre el SDK `openidea-plugin`. Toda la comunicación con Azure sale por `az` (grant `process:az`). La lógica pura (remotos, JSON, errores) está separada de la vista para probarla con `MockHost`.

**Tech Stack:** Rust 2024, `openidea-plugin`, serde/serde_json, Azure CLI + extensión `azure-devops`, una página HTML/JS sin dependencias para clonar.

**Spec:** `docs/superpowers/specs/2026-12-28-azure-repos-plugin-design.md`

## Global Constraints

- `engines.openidea = "^1.24"`; id del plugin `rsanjuan87.azure-repos`.
- Capacidades: `process:az`, `process:git`, `vcs.read`, `vcs.write`, `project.read`. Ninguna de red.
- `az` siempre con `--output json` (salvo `checkout`), argumentos separados, valores libres como `--flag=valor`, nunca por shell.
- El plugin no guarda contraseñas ni tokens.
- Sin "completar/fusionar", work items, pipelines, comentarios ni administración.
- Textos visibles traducibles en `en`, `es`, `zh`.
- SDK por ruta: `openidea-plugin = { path = "../openidea/sdk/rust/openidea-plugin" }`. No se modifica nada del repositorio de OpenIDEA.
- `Cargo.toml` como el de `crates/ide-plugin/tests/fixtures/grouped-views` (`cdylib` + `rlib`, `[workspace]` vacío).

## Review Focus

1. Proyecto o repo con espacios o acentos (`Mi%20Proyecto`): se decodifica y se pasa a `az` como un solo argumento. (Tarea 1)
2. `origin` no es de Azure pero otro remoto sí: se usa el de Azure; si hay varios, gana `origin`. (Tarea 1)
3. Falta la extensión y `az` intentaría preguntar si instalarla: error accionable, nunca un cuelgue. (Tarea 2)
4. Proyecto en modo restringido: el panel explica que hay que confiar en él. (Tarea 4)
5. Título o rama que empieza por `-`: no se interpreta como opción. (Tarea 6)

## Estructura

| Archivo | Responsabilidad |
| --- | --- |
| `plugin.toml`, `settings.schema.json`, `locales/{es,zh}.json` | manifiesto y textos |
| `src/remote.rs` | URL de remoto → `AzureRepo` |
| `src/az.rs` | ejecutar `az`, clasificar errores, tipos JSON |
| `src/config.rs` | organización/proyecto efectivos |
| `src/panel.rs` | estado y render del panel de PRs |
| `src/actions.rs` | ver cambios, checkout, crear, votar, abrir |
| `src/clone.rs`, `clone/index.html` | fuente de clonado |
| `src/i18n.rs` | textos en tiempo de ejecución según `host::locale()` |
| `src/lib.rs` | `Plugin` + `Views`, solo despacha |
| `tests/*.rs` | pruebas con `MockHost` |

---

### Task 1: Esqueleto y análisis de remotos

**Files:** Create `Cargo.toml`, `plugin.toml`, `.gitignore` (`target/`), `src/lib.rs`, `src/remote.rs`.

**Interfaces — Produces:**
- `pub struct AzureRepo { pub organization: String /* https://dev.azure.com/<org> */, pub project: String, pub repository: String }`
- `pub fn parse(url: &str) -> Option<AzureRepo>`
- `pub fn pick(remotes: &[(String, String)]) -> Option<AzureRepo>` (pares nombre, url)

- [ ] **Step 1: Pruebas en `src/remote.rs`**

```rust
fn repo(o: &str, p: &str, r: &str) -> Option<AzureRepo> {
    Some(AzureRepo { organization: format!("https://dev.azure.com/{o}"), project: p.into(), repository: r.into() })
}
#[test]
fn parses_every_azure_form() {
    for url in [
        "https://dev.azure.com/acme/Web/_git/api",
        "https://acme@dev.azure.com/acme/Web/_git/api",
        "git@ssh.dev.azure.com:v3/acme/Web/api",
        "https://acme.visualstudio.com/Web/_git/api",
        "https://acme.visualstudio.com/DefaultCollection/Web/_git/api",
        "acme@vs-ssh.visualstudio.com:v3/acme/Web/api",
    ] { assert_eq!(parse(url), repo("acme", "Web", "api"), "{url}"); }
    assert_eq!(parse("https://dev.azure.com/acme/_git/api"), repo("acme", "api", "api"));
    assert_eq!(parse("https://dev.azure.com/acme/Mi%20Proyecto/_git/Caf%C3%A9"), repo("acme", "Mi Proyecto", "Café"));
    assert_eq!(parse("https://github.com/acme/api.git"), None);
    assert_eq!(parse("https://dev.azure.com.evil.test/acme/Web/_git/api"), None);
}
#[test]
fn prefers_azure_origin_among_remotes() {
    let r = |n: &str, u: &str| (n.to_string(), u.to_string());
    let gh = r("origin", "https://github.com/a/b.git");
    let az = r("azure", "https://dev.azure.com/acme/Web/_git/api");
    assert_eq!(pick(&[gh.clone(), az.clone()]), repo("acme", "Web", "api"));
    let origin = r("origin", "https://dev.azure.com/acme/Web/_git/web");
    assert_eq!(pick(&[az, origin]), repo("acme", "Web", "web"));
    assert_eq!(pick(&[gh]), None);
}
```

- [ ] **Step 2:** `cargo test` → FAIL (`parse` no existe).
- [ ] **Step 3:** Implementar `parse` y `pick`; decodificación percent propia (bytes → UTF-8), comparación exacta del host.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** `git add -A && git commit -m "feat: parse Azure DevOps remotes"`

### Task 2: Cliente `az` y errores accionables

**Files:** Create `src/az.rs`, `tests/az.rs`.

**Interfaces — Produces:**
- `pub enum AzError { Missing, NoExtension, NotLoggedIn, Restricted, Failed(String) }`
- `pub fn run(args: &[&str], project: Option<&Project>) -> Result<String, AzError>` — usa `host::run_command` con env `AZURE_EXTENSION_USE_DYNAMIC_INSTALL=no` y `AZURE_CORE_NO_COLOR=true`.
- `pub fn json<T: DeserializeOwned>(args: &[&str], project: Option<&Project>) -> Result<T, AzError>` (añade `--output json`)
- `pub fn classify(stderr: &str) -> AzError`
- `pub struct PullRequest { id: u64, title, source: String, target: String, author: String, draft: bool, description: Option<String>, source_commit: Option<String>, target_commit: Option<String>, votes: Vec<(String, i32)>, web_url: String }` deserializado de `pullRequestId`, `sourceRefName`/`targetRefName` (sin `refs/heads/`), `createdBy.displayName`, `isDraft`, `lastMergeSourceCommit.commitId`, `lastMergeTargetCommit.commitId`, `reviewers[]`, y `repository.webUrl` + `/pullrequest/<id>`.

- [ ] **Step 1: Pruebas**

```rust
#[test]
fn classifies_az_failures() {
    assert!(matches!(classify("ERROR: 'repos' is misspelled or not recognized by the system."), AzError::NoExtension));
    assert!(matches!(classify("ERROR: The command requires the extension azure-devops."), AzError::NoExtension));
    assert!(matches!(classify("ERROR: Please run 'az login' to setup account."), AzError::NotLoggedIn));
    assert!(matches!(classify("TF400813: The user is not authorized"), AzError::NotLoggedIn));
    assert!(matches!(classify("boom"), AzError::Failed(m) if m == "boom"));
}
```
Más, con `MockHost::install().with_capabilities(&["process:az"])` y `on_process("az", ..)`: `run` añade el env de arriba y conserva los argumentos sin unirlos; un JSON de PR de ejemplo produce `source == "feature/x"` y `web_url` terminado en `/pullrequest/7`; sin la capacidad devuelve error, no pánico.

- [ ] **Step 2:** `cargo test --test az` → FAIL.
- [ ] **Step 3:** Implementar. `Missing` cuando el host falla con "was not found on PATH"; `Restricted` cuando devuelve `Denied` con "not trusted".
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: az client with actionable errors`.

### Task 3: Configuración y "Comprobar conexión"

**Files:** Create `src/config.rs`, `src/i18n.rs`, `settings.schema.json`, `locales/es.json`, `locales/zh.json`, `tests/config.rs`; Modify `plugin.toml`, `src/lib.rs`.

**Interfaces — Produces:**
- `pub struct Config { pub organization: Option<String>, pub project: Option<String>, pub repository: Option<String> }`
- `pub fn effective(remote: Option<AzureRepo>) -> Config` — el remoto manda; si no, ajustes `organization` y `project`.
- `pub fn normalize_organization(s: &str) -> Option<String>` — acepta `acme` o la URL; devuelve `https://dev.azure.com/acme`.
- `pub fn t(key: &str) -> &'static str` en `i18n` (en/es/zh); `pub fn explain(e: &AzError) -> String`.
- Comandos `check-connection` y `login` (`login` abre `host::open_terminal("az login", "az", ["login"])`).

- [ ] **Step 1: Pruebas:** `normalize_organization("acme")`, `("https://dev.azure.com/acme/")` → `Some("https://dev.azure.com/acme")`; `("")` y `("https://example.com/x")` → `None`; el remoto gana a los ajustes; `check-connection` sin organización notifica "falta la organización" y no ejecuta `az`; con ella ejecuta `devops project list --organization=<url>` y notifica éxito; `explain` de `Missing`, `NoExtension` (incluye `az extension add --name azure-devops`), `NotLoggedIn` (incluye `az login`) y `Restricted` en los tres idiomas es no vacío y distinto.
- [ ] **Step 2:** `cargo test --test config` → FAIL.
- [ ] **Step 3:** Implementar; ajustes leídos con `host::setting_string`.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: settings and connection check`.

### Task 4: Panel de pull requests

**Files:** Create `src/panel.rs`, `tests/panel.rs`; Modify `plugin.toml` (`[[contributes.views]] id = "pull-requests"`, `location = "left"`; menú `viewItem.context` con `open-in-browser`), `src/lib.rs` (`register_plugin!(AzureRepos, views)`).

**Interfaces — Consumes:** `az::json`, `config::effective`, `remote::pick`, `ctx.project().vcs_remotes()`.
**Produces:** `pub struct Panel { pub prs: Vec<PullRequest>, pub selected: Option<u64> }`; `pub fn refresh(&mut self, ctx: &Invocation)`; `pub fn render(&self) -> View`; claves de ítem `pr:<id>`.

- [ ] **Step 1: Pruebas:** con un remoto de Azure, `refresh` ejecuta `repos pr list --organization=… --project=… --repository=… --status=active --top=100 --output json` y el árbol tiene `pr:7` con detalle "feature/x → main · Ana"; al seleccionarlo aparecen hijos con descripción y votos; `[]` da mensaje "no hay pull requests"; sin remoto de Azure da un mensaje y no ejecuta `az`; cada `AzError`, incluido `Restricted`, se muestra como `Body::Message(explain(..))`; `open-in-browser` con `pr:7` llama a `host::open_url` con `web_url`.
- [ ] **Step 2:** `cargo test --test panel` → FAIL.
- [ ] **Step 3:** Implementar. Barra: Refrescar y Crear (icono `refresh`, `add`). `render` no llama a `az`; cargar en el primer render y en Refrescar.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: pull request panel`.

### Task 5: Ver cambios y checkout

**Files:** Create `src/actions.rs`, `tests/actions.rs`; Modify `plugin.toml` (comandos `show-changes`, `checkout` en `viewItem.context`), `src/lib.rs`.

**Interfaces — Produces:** `pub fn show_changes(pr: &PullRequest, ctx: &Invocation)`, `pub fn checkout(pr: &PullRequest, ctx: &Invocation)`.

- [ ] **Step 1: Pruebas:** `show_changes` hace `vcs_fetch`, ejecuta `git merge-base <target_commit> <source_commit>` y abre una comparación con `left` = merge base y `right` = `source_commit`; si `git` falla (commit ausente) o faltan los commits, notifica y no abre nada; `checkout` ejecuta `az repos pr checkout --id=7` en el proyecto; si falla, la notificación contiene el stderr y no hay segundo intento.
- [ ] **Step 2:** `cargo test --test actions` → FAIL.
- [ ] **Step 3:** Implementar; repositorio de la comparación: raíz de `vcs_roots()` cuyo remoto es el del PR.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: review and check out pull requests`.

### Task 6: Crear y votar

**Files:** Modify `src/actions.rs`, `plugin.toml` (comandos `create`, `approve`, `reject`), `tests/actions.rs`.

**Interfaces — Produces:** `pub fn create(ctx: &Invocation)`, `pub fn vote(pr: &PullRequest, approve: bool, ctx: &Invocation)`.

- [ ] **Step 1: Pruebas:** `create` pide con `host::input` origen (prellenado con la rama actual de `git rev-parse --abbrev-ref HEAD`), destino, título y descripción, y con `host::pick` borrador sí/no; confirma; ejecuta `repos pr create` con `--source-branch=…`, `--target-branch=…`, `--title=-urgente` (un solo argumento), `--description=…`, `--draft=true`; cancelar cualquier paso o la confirmación no ejecuta `az`; título vacío no crea. `vote` confirma y ejecuta `repos pr set-vote --id=7 --vote=approve|reject`; sin confirmar no ejecuta nada.
- [ ] **Step 2:** `cargo test --test actions` → FAIL.
- [ ] **Step 3:** Implementar; refrescar el panel tras el éxito.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: create and vote on pull requests`.

### Task 7: Fuente "Azure Repos" al clonar

**Files:** Create `src/clone.rs`, `clone/index.html`, `tests/clone.rs`; Modify `plugin.toml` (`[[contributes.cloneSources]] id = "azure"`, `label = "Azure Repos"`, `icon = "branch"`, `web = "clone/index.html"`), `src/lib.rs`.

**Interfaces — Produces:** `pub fn handle_message(json: &str)` para la vista `cloneSources/azure`. Página → plugin: `{"op":"list"}`. Plugin → página (`host::post_view_message`): `{"op":"repos","items":[{"project","name","url"}]}` o `{"op":"error","text":…}`. La página manda al diálogo `{"op":"clone-url","url":…}`.

- [ ] **Step 1: Pruebas:** sin proyecto (`set_project_root(None)`), `list` ejecuta `devops invoke --area=git --resource=repositories --organization=<url> --api-version=7.1` y responde los repos ordenados por proyecto y nombre, con `remoteUrl` como `url`; sin organización o con fallo de `az` responde `op:"error"`; un mensaje que no es JSON se ignora.
- [ ] **Step 2:** `cargo test --test clone` → FAIL.
- [ ] **Step 3:** Implementar. La página: buscador, lista navegable con teclado, `textContent` (nunca `innerHTML`) para nombres, colores heredados del tema.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat: Azure Repos clone source`.

### Task 8: README y verificación en el IDE

**Files:** Create `README.md` (requisitos `az` + `az extension add --name azure-devops` + `az login`, ajustes, funciones, límites).

- [ ] **Step 1:** `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` → sin errores.
- [ ] **Step 2:** `cargo install --path ../openidea/crates/ide-host --bin openidea-plugin` (tarda varios minutos).
- [ ] **Step 3:** `openidea-plugin build && openidea-plugin check` → lista las cinco capacidades, sin errores.
- [ ] **Step 4:** `openidea-plugin link`; recargar en Settings › Plugins.
- [ ] **Step 5:** Con la persona dueña del proyecto (instala la extensión e inicia sesión): comprobar conexión, clonar desde la pantalla de bienvenida, listar, ver cambios, checkout, crear un PR en borrador y votarlo. Anotar en el README cualquier punto no comprobado.
- [ ] **Step 6:** Commit `docs: usage and verification notes`.
