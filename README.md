# Azure Repos para OpenIDEA

Clonar repositorios de Azure DevOps y trabajar con sus pull requests desde OpenIDEA.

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

- **Clonar:** fuente "Azure Repos" en el diálogo de clonar (usa la organización de los ajustes).
- **Panel "Azure Repos":** pull requests activos, detalle y votos; crear.
- **Menú de cada pull request:** ver cambios, checkout, aprobar, rechazar, abrir en el navegador.
- **Comandos:** comprobar conexión, iniciar sesión e instalar la extensión.
- **Si falta la extensión:** la notificación, el panel y la página de clonar ofrecen instalarla.

No completa ni fusiona pull requests, ni gestiona work items, pipelines, comentarios o permisos.

## Desarrollo

Con el repositorio de OpenIDEA junto a este (`../openidea`):

```sh
cargo test
openidea-plugin build   # genera dist/plugin.wasm y lo valida
openidea-plugin link    # `openidea-plugin unlink` lo quita
```

## Sin comprobar todavía

Nada se ha probado contra una organización real de Azure DevOps ni dentro de OpenIDEA: las pruebas
usan el IDE y `az` simulados. Falta comprobar conexión, clonar, listar, ver cambios, checkout, crear
y votar.
