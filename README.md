# Azure DevOps for OpenIDEA

Work with Azure DevOps without leaving the IDE. The plugin drives your own
[Azure CLI](https://learn.microsoft.com/cli/azure/), so it stores no password
and no token.

This is a community plugin. It is not made or endorsed by Microsoft; Azure and
Azure DevOps are trademarks of Microsoft.

## What it does

- **Pull requests**: list with state, conflicts and votes; detail with checks,
  reviewers, comment threads and work items; changes, checkout, vote, comment,
  create, complete and auto-complete.
- **Pipelines**: runs and definitions, logs, stages, tests and artifacts, run,
  rerun, cancel and approvals.
- **Boards**: work items as a board or a list, move, assign, comment and branch.
- **Code**: branches, commits, tags and checkout of any of them.
- Clone from Azure DevOps, `azure-pipelines.yml` completion and MCP tools.

## Requirements

```sh
az extension add --name azure-devops
az login
```

In Remote Development the plugin runs on the server, so `az`, the extension and
the sign-in must be there.

## Install

From **Settings › Plugins › Available**, or download the signed
`rsanjuan87.azure-repos-<version>.oiplugin` of a
[release](https://github.com/rsanjuan87/openidea-azure-repos/releases) and use
**Install Plugin from Package File…**.

## Permissions

| Permission | Why |
| --- | --- |
| `process:az` (required) | Every read and action goes through your Azure CLI. |
| `process:git` (required) | Fetch, checkout and compare the branches of a pull request, and clone. |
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

## Develop

The SDK is expected in a sibling `openidea` checkout.

```sh
cargo test
openidea-plugin build   # dist/plugin.wasm, then checked
openidea-plugin link    # load the folder in the IDE; `unlink` removes it
```

A `v<version>` tag, matching `plugin.toml`, creates the release.

## Licence

[Apache-2.0](LICENSE).
