# Plugin Azure DevOps para OpenIDEA — diseño completo

Estado: pendiente de aprobación. Amplía `2026-12-28-azure-repos-plugin-design.md` y deja sin
efecto sus no objetivos.

## Intención

Una versión propia, dentro de OpenIDEA, de lo que ofrece un cliente completo de Azure DevOps para
IDE (referencia funcional: el plugin Azd de JetBrains), y poder hacer checkout desde cualquier
elemento. Se escribe desde cero: sin su nombre, código, textos ni diseño.

## Fases

Cada fase se instala y se prueba por separado, con su propio plan. Se hacen en este orden.

### 0. Comprobar la base
La versión actual, dentro de OpenIDEA y contra una organización real, incluido un remoto SSH.

### 1. Lista de PR con panel de detalle y checkout
Ventana inferior en dos columnas, como página web del plugin (el panel de detalle nativo solo
admite texto plano, sin iconos ni botones).

- **Lista:** búsqueda y filtros (activos, míos, para revisar, completados). Cada PR con icono de
  estado (abierto, borrador, completado, abandonado) y marcas de conflictos, comprobaciones
  fallidas o pendientes, y votos.
- **Detalle:** título, ramas, autor; estado de merge (con o sin conflictos); comprobaciones de
  política; revisores con su voto; work items; descripción. Botones: checkout, ver cambios,
  aprobar, rechazar, abrir en el navegador, copiar enlace.
- **Iconos:** dibujados para el plugin, con los colores del tema y texto alternativo.
- **Checkout** desde cada PR (botón en la lista y en el detalle, y menú). Nunca se fuerza.
- El checkout desde ramas, commits, work items y ejecuciones llega con la fase que muestre cada
  elemento (ramas en esta; work items en la 4; ejecuciones en la 3).

### 2. Pull requests completos
Filtros (míos, para revisar, estado); detalle con comprobaciones, revisores y motivo de bloqueo;
crear con revisores, work items, etiquetas, borrador y autocompletar; editar; aprobar con
sugerencias, esperar y rechazar; autocompletar; completar (merge o squash, borrar rama), con
confirmación y motivo al saltar políticas; hilos de comentarios: leer, responder, resolver y crear.

### 3. Pipelines
Lista de pipelines y ejecuciones; fases y trabajos; logs; resultados de pruebas; lanzar con rama y
parámetros; cancelar y relanzar; aprobar o rechazar entornos y validaciones manuales.

### 4. Boards
Consultas y listas; detalle; crear, editar, comentar, asignar y cambiar estado; vínculos y adjuntos;
tablero por columnas con arrastrar y soltar, filtrado por equipo e iteración.

### 5. IA y YAML
Herramientas MCP para que los agentes de OpenIDEA consulten PRs, ejecuciones y work items y preparen
comentarios o formularios que la persona confirma; título y descripción de PR sugeridos; ayuda para
`azure-pipelines.yml`.

## Enfoques considerados

| Enfoque | A favor | En contra |
| --- | --- | --- |
| **Ampliar el plugin actual, vistas nativas y pestañas web solo donde hagan falta (elegido)** | Se ve y se maneja como el IDE; reutiliza `az`, sesión y errores | El tablero y los comentarios necesitan páginas propias |
| Todo en pestañas web | Libertad total de interfaz | No se parece al IDE; hay que rehacer árbol, teclado y temas |
| Un plugin por área | Instalación a la carta | Repite configuración, sesión y errores |

## Decisiones

- Nombre visible "Azure DevOps"; el id del plugin no cambia, para no perder los ajustes.
- Todo sale por `az` (`az repos`, `az pipelines`, `az boards`; `az devops invoke` para lo que no
  tenga comando: hilos, etiquetas, logs, aprobaciones, columnas). Sin tokens en el plugin ni
  proveedor de IA propio.
- Acciones que cambian algo en el servidor (completar, lanzar, aprobar, editar) piden confirmación
  y muestran organización, proyecto y repositorio.
- Errores con su comando para ejecutar o copiar, como ahora.
- Textos en inglés, español y chino. Funciona en proyectos remotos (se ejecuta en el servidor).

## Por comprobar al empezar cada fase

- Comentarios: no se ha encontrado forma de añadirlos al comparador nativo; si no la hay, van en
  una pestaña web del plugin junto al diff.
- Tablero: arrastrar y soltar dentro de una pestaña web.
- Comandos y respuestas reales de `az devops invoke` para logs, aprobaciones e hilos.
- Qué permite la API para sugerir texto de PR y para ayudar con el YAML; si no llega, se dirá y
  esa parte quedará fuera.
- Límite de 60 s por llamada frente a logs grandes y clonados lentos.

## No objetivos

Azure DevOps Server local, artefactos, test plans, wikis, administración de la organización.

## Verificación

Pruebas con el host simulado en cada fase, validación del paquete y una lista de comprobación
manual contra Azure real antes de pasar a la siguiente.
