# Azure Repos para OpenIDEA

Clonar repositorios de Azure DevOps y trabajar con sus pull requests desde OpenIDEA.

## Instalar

Descarga `azure-repos.oiplugin` de la última
[release](https://github.com/rsanjuan87/openidea-azure-repos/releases) y usa
**Settings › Plugins › Install Plugin from Package File…**. El paquete no va
firmado.

Para publicar una versión: súbela en `plugin.toml` y empuja el tag `v<versión>`.

## Requisitos

```sh
az extension add --name azure-devops
az login
```

Hace falta [Azure CLI](https://learn.microsoft.com/cli/azure/). El plugin no guarda contraseñas ni
tokens: usa la sesión de `az`.

## Proyectos remotos (SSH)

En Desarrollo remoto el plugin se ejecuta en el servidor, así que `az`, la extensión y la sesión deben
estar **en el servidor**, con las variables de su shell de inicio de sesión. Sin navegador allí, usa
"Azure Repos: Iniciar sesión con código de dispositivo (SSH)". Los destinos de ejecución SSH de un
proyecto local no cuentan: ahí el plugin se ejecuta en tu equipo.

**Llavero del sistema.** `az devops login` guarda el token en el llavero (en macOS, Llavero), que una
sesión SSH no suele poder abrir. En el servidor: `security unlock-keychain` (macOS), o usa
`az login --use-device-code`.

**Comandos a mano.** Los avisos y el panel traen cada comando con botones para ejecutarlo o
copiarlo. "Azure Repos: Copy Diagnostic Commands" copia los que ayudan a saber por qué falla la sesión.
Ejecutar `security unlock-keychain` pide un permiso opcional; sin él, se copia.

## Configuración

En Ajustes › Plugins › Azure Repos: organización (nombre o `https://dev.azure.com/<org>`) y proyecto
por defecto. En un repositorio con remoto de Azure, ambos salen del remoto.

## Qué hace

Cuatro paneles inferiores (**Azure Pull Requests**, **Pipelines**, **Boards** y **Code**), cada uno con su icono en la barra lateral, con lista a la izquierda, panel de detalle a la derecha,
iconos de estado y checkout en cada elemento.

| Panel | Lista y filtros | Acciones |
| --- | --- | --- |
| Pull requests | Activos, míos, para revisar, completados; marcas de conflicto, política y votos | Checkout, ver cambios, votar, autocompletar, completar (también saltando políticas), comentar, responder, resolver, revisores, work items, etiquetas, título, descripción, borrador, abandonar, crear |
| Pipelines | Ejecuciones y pipelines | Etapas, logs, pruebas, aprobar o rechazar despliegues, lanzar, relanzar, cancelar, checkout del commit ejecutado |
| Boards | Asignados, recientes, tablero con arrastre | Cambiar estado, asignar, comentar, título, crear, borrar, checkout de su rama (la vinculada o una nueva) |
| Código | Ramas, etiquetas, commits | Checkout, abrir, copiar |

- El checkout nunca fuerza: si tus cambios locales chocan, se muestra el error de git.
- Clonar repositorios: diálogo *Clone Repository* del IDE.
- **Agentes del IDE:** herramientas MCP para leer pull requests, work items, ejecuciones y logs,
  y una para comentar un pull request.
- **YAML:** sugerencias de claves y tareas en archivos `azure-pipelines*.yml`.

## Desarrollo

Con el repositorio de OpenIDEA junto a este (`../openidea`):

```sh
cargo test
openidea-plugin build   # genera dist/plugin.wasm y lo valida
openidea-plugin link    # `openidea-plugin unlink` lo quita
```

## Sin comprobar todavía

Las pruebas simulan `az` y `git`. Falta comprobar dentro de OpenIDEA y contra un Azure DevOps real,
en especial las llamadas `az devops invoke` (comentarios, etiquetas, etapas, logs, pruebas,
aprobaciones, estados y commits), cuyos nombres de área y recurso salen de la API REST.

Limitaciones: no se crean comentarios sobre una línea del diff (los existentes se ven con su
archivo y línea); las acciones que envían datos usan `/dev/stdin`, así que no funcionarán con el
proyecto en Windows; Azure DevOps Server (instalación local) no está contemplado.

## Azure CLI and accounts dialogs

**Settings › Plugins › Azure DevOps › General** has a button for each:
**Accounts…** (also the account button of a panel) lists and signs in accounts;
**Azure CLI: path and download…** shows the `az` on the PATH, checks the
connection and, when `az` is missing, installs it with Homebrew, winget or (for
this user only) Python. The IDE decides which `az` runs: choose another one with
**Choose executable…** on the plugin's `az` permission.
