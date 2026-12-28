# Plugin Azure Repos para OpenIDEA — diseño

Estado: aprobado el 2026-12-28.

## Intención

Hacer con Azure DevOps lo que OpenIDEA ya hace con GitHub, sin salir del IDE.

## Objetivos (versión 1)

1. **Configuración:** organización (URL `https://dev.azure.com/<org>`) y proyecto por
   defecto, y un comando "Comprobar conexión". Si el repositorio abierto tiene un remoto
   de Azure (HTTPS, SSH o `*.visualstudio.com`), organización, proyecto y repo salen de
   él y mandan sobre los valores por defecto.
2. **Clonar:** fuente "Azure Repos" en el diálogo de clonar: lista y búsqueda de los
   repositorios de la organización; al elegir uno se rellena la URL del diálogo.
3. **Panel de pull requests:** activos del repositorio actual; detalle; ver cambios;
   checkout de la rama; crear (origen, destino, título, descripción, borrador);
   aprobar y rechazar; abrir en el navegador; refrescar.
4. **Errores accionables:** falta `az`, falta la extensión `azure-devops`, sesión no
   iniciada, sin organización, proyecto en modo restringido. Cada uno dice qué hacer.

## No objetivos

Work items, pipelines, comentarios en el diff, administración (crear o borrar repos,
permisos, políticas de rama). Commit, push y pull siguen siendo los del IDE.

Segunda fase para acercarse más a GitHub: work items (equivalente a issues) y publicar
el proyecto como repositorio nuevo.

## Anti-objetivos

- Guardar contraseñas o tokens en el plugin.
- Cambiar el comportamiento de OpenIDEA o de su integración con GitHub.

## Enfoques considerados

| Enfoque | A favor | En contra |
| --- | --- | --- |
| **Plugin + Azure CLI (elegido)** | Autenticación delegada en `az`, igual que GitHub usa `gh`; sin tocar el IDE | Requiere instalar `az` y la extensión `azure-devops` |
| Plugin + API REST con token | Sin dependencias externas | El host no codifica secretos en base64, necesario para Basic auth |
| Integración nativa en el IDE | Paridad total de interfaz | Modifica el núcleo; mucho más trabajo |

## Restricciones y decisiones

- Componente WebAssembly en Rust con `openidea-plugin` (SDK), `engines.openidea = "^1.24"`.
- Permisos: `process:az`, `process:git`, `vcs.read`, `vcs.write` (fetch), `project.read`.
  El plugin no pide acceso de red: todo sale por `az`.
- `az` se invoca con `--output json` y argumentos separados (nunca a través de un shell).
  Las llamadas lentas van en tareas, cancelables.
- Inicio de sesión: `az login` en una terminal del IDE. Quien use un token puede hacer
  `az devops login` por su cuenta; el plugin no lo gestiona.
- Comandos base: `az repos list`, `az repos pr list|show|create|set-vote|checkout`.
- Ver cambios: fetch, `git merge-base` entre los commits de origen y destino del PR y
  `open_revision_comparison`. Si faltan los commits (p. ej. PR de un fork), se avisa.
- Checkout: si hay cambios locales que lo impiden, se muestra el error sin forzar nada.
- Crear y votar piden confirmación; no hay "completar/fusionar" en la versión 1.
- Todo texto visible traducible (`en`, `es`, `zh`).
- Repositorio propio, `openidea-azure-repos`; no se añade nada al de OpenIDEA.

## Verificación

- Pruebas unitarias con el host simulado del SDK: análisis de remotos, lectura del JSON
  de `az`, cada error accionable.
- `openidea-plugin build` y `check` sin errores.
- Prueba manual en OpenIDEA con `openidea-plugin link` contra una organización real
  (necesita la sesión de quien lo pidió).

## Queda para quien lo construya

Estructura de módulos, textos exactos y diseño fino del panel. Primera tarea del plan:
una prueba corta que confirme que la página de clonar puede listar repos con `az` sin
proyecto abierto.
