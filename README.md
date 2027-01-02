# <img src="icon.svg" alt="" width="32" height="32"> Azure DevOps for OpenIDEA

Work with Azure DevOps without leaving the IDE. The plugin drives your own
[Azure CLI](https://learn.microsoft.com/cli/azure/), so it stores no password
and no token.

This is an independent community plugin. It is not affiliated with, sponsored or
endorsed by Microsoft, Azure or Azure DevOps. It is provided "as is", without
warranty of any kind: see [Disclaimer](#disclaimer).

## What it does

- **Pull requests**: list with state, conflicts and votes; detail with checks,
  reviewers, comment threads and work items; changes, checkout, vote, comment,
  create (from the panel or a branch's menu), complete and auto-complete.
- **Pipelines**: runs and definitions, logs, stages, tests and artifacts, run,
  rerun, cancel and approvals.
- **Boards**: work items as a board or a list, move, assign, comment and branch.
- **Code**: branches, commits, tags and checkout of any of them.
- Clone from Azure DevOps, `azure-pipelines.yml` completion and MCP tools.

## Screenshots

All of them show sample data.

### Pull requests

![Pull request list with the detail of the selected one](screenshots/pull-requests.png)

### Boards

![Boards panel with work items in columns](screenshots/boards.png)

### Pipelines

![Pipelines panel with recent runs](screenshots/pipelines.png)

## Languages

The plugin follows the IDE's language: English, Spanish, French, Portuguese,
Russian, Korean, Polish, Turkish and Chinese (simplified and traditional). It
also ships an Italian translation, which the IDE does not offer yet.

## Requirements

OpenIDEA 0.1.63 or later (plugin API 1.26), and the Azure CLI with its DevOps
extension, signed in:

```sh
az extension add --name azure-devops
az login
```

In Remote Development the plugin runs on the server, so `az`, the extension and
the sign-in must be there.

## Install

From **Settings › Plugins › Available**, or download the signed
`rsanjuan87.azure-repos-<version>.oiplugin` of a
[release](https://github.com/rsanjuan87/openidea-azure/releases) and use
**Install Plugin from Package File…**.

## Permissions

| Permission | Why |
| --- | --- |
| `process:az` (required) | Every read and action goes through your Azure CLI. |
| `process:git` (required) | Fetch, checkout and compare the branches of a pull request, push the source of a new one after asking, and clone. |
| `vcs.read` (required) | Find the organization, project and repository in the remotes. |
| `project.read` (required) | Run commands where the project is, including SSH. |
| `clipboard` (required) | Copy links, branch names and the commands that fix a problem. |
| `process:security` (optional) | macOS: unlock the keychain when an SSH session cannot read the sign-in. |
| `process:brew`, `process:winget` (optional) | Install Azure CLI when it is missing, only when you press the button. |
| `process:which`, `process:where` (optional) | Show the path of the `az` on the `PATH`. |

Actions that change something (complete, abandon, delete, run a pipeline) come
from your clicks and ask for confirmation where they cannot be undone.

## Azure CLI and accounts

**Settings › Plugins › Azure DevOps › General** has a button for each:
**Accounts…** lists and signs in accounts; **Azure CLI: path and download…**
shows the `az` on the `PATH`, checks the connection and, when `az` is missing,
installs it with Homebrew or winget, or points to the download page. The IDE
decides which `az` runs: choose another one with **Choose executable…** on the
plugin's `az` permission.
**Disclaimer and donations…** shows the notice and the donation links there too.

## Develop

The SDK is expected in a sibling `openidea` checkout.

```sh
cargo test
openidea-plugin build   # dist/plugin.wasm, then checked
openidea-plugin link    # load the folder in the IDE; `unlink` removes it
```

A `v<version>` tag, matching `plugin.toml`, creates the release and signs its
package with the `PUBLISHER_KEY` secret of the `release` environment.

## Donations

If the plugin is useful to you, you can support its development with
[GitHub Sponsors](https://github.com/sponsors/rsanjuan87) or
[a donation through PayPal](https://paypal.me/rsanjuan87). Donations are
voluntary and do not buy support, features or any warranty.

Scan a code with your phone, or select it to open the page:

| GitHub Sponsors | PayPal |
| --- | --- |
| [![QR code for GitHub Sponsors](docs/qr-sponsors.svg)](https://github.com/sponsors/rsanjuan87) | [![QR code for PayPal](docs/qr-paypal.svg)](https://paypal.me/rsanjuan87) |

## Disclaimer

This plugin is not affiliated with, associated with, sponsored or endorsed by
Microsoft Corporation, Azure, Azure DevOps or any of their subsidiaries or
products. Microsoft, Azure, Azure DevOps and their logos are trademarks of the
Microsoft group of companies, used here only to say which service the plugin
works with. Other names belong to their respective owners.

The software is provided "as is", without warranty of any kind, express or
implied. You use it at your own risk. The author is not liable for any claim,
damage or loss, including lost data or unwanted changes to repositories, pull
requests, pipelines or work items, arising from its use. The full terms are in
the [licence](LICENSE).

## Licence

[Apache-2.0](LICENSE).
