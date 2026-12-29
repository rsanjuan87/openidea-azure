# New Pull Request Dialog Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One dialog to create a pull request, opened from the panel, the command and the Git branch menu.

**Architecture:** A new plugin dialog (`azure-new-pr`) with its own page; `src/new_pr.rs` holds its state and runs `git` and `az`. The old prompt chain is removed.

**Tech Stack:** Rust (wasm), `openidea-plugin` SDK, plain HTML/JS/CSS.

**Spec:** `docs/superpowers/specs/2026-12-29-create-pr-dialog-design.md`

## Global Constraints
- `engines.openidea = "^1.26"` stays; no new capabilities or dependencies.
- Branch names starting with `-` are rejected (`bad-branch`).
- Every new runtime string: a row in `src/i18n.rs` `TEXTS` (en, es, zh) and an entry in the other 8 `locales/*.json`.
- No new tests and no test runs (project rule); verify with builds and by hand.
- No commits unless the user asks.

## Review Focus
1. Double click on Create, or on it while a push is running: one pull request only (button disabled until the answer).
2. Git Log with several repositories, branch of another root than the project's: warn, open nothing.
3. No commits between source and target (or same branch): say so, leave title and description as typed.
4. Push rejected or `az` failing: git's or `az`'s message in the dialog, typed text intact.
5. Remote branch of a non-Azure remote from the menu: warn, open nothing.

---

### Task 1: Backend

**Files:**
- Create: `src/new_pr.rs`
- Modify: `src/lib.rs`, `src/actions.rs` (remove `create`, `ask_new`), `src/prs.rs:427`, `src/app.rs`, `src/i18n.rs`, `locales/*.json`, `plugin.toml`
- Modify: `tests/actions.rs` (remove `creates_a_pull_request_from_the_answers`, `cancelling_or_leaving_the_title_empty_creates_nothing` and helpers left unused: the prompts they drive no longer exist)

**Interfaces:**
- Produces: `pub const VIEW: &str = "azure-new-pr"`; `pub struct NewPr` (`Default`) with `pub fn open(&mut self, ctx: &Invocation)` and `pub fn handle(&mut self, message: &str, ctx: &Invocation) -> bool` (true when a pull request was created).
- Page to plugin: `{"op":"ready"}`, `{"op":"fill","field":"title"|"description","source","target"}`, `{"op":"create","source","target","title","description","draft":bool}`.
- Plugin to page: `{"labels":{…},"local":[..],"remote":[..],"source","target","fill":{"field","text"}|null,"error":string|null,"done":bool}`. `remote` names carry no remote prefix.

- [ ] **Step 1: `NewPr::open`**
  - No Azure remote (`remote::pick_named`): warn `no-azure-remote`.
  - Source: `ctx.git_action_context().branch`, stripping `<remote>/` when `remote`; warn and stop for another remote, or when `repositories` lacks the project root. Without a context: `git rev-parse --abbrev-ref HEAD` (empty when `HEAD`).
  - Branches: `git for-each-ref --format=%(refname) refs/heads refs/remotes/<remote>`, skipping `<remote>/HEAD`.
  - Target: `git symbolic-ref --quiet --short refs/remotes/<remote>/HEAD`, else `main`, else `master`, else empty.
  - `host::reveal_view(VIEW)`.
- [ ] **Step 2: `fill`**
  - `git log --format=%s%x1f%b%x1e <target>..<source> --`, with full refs. Source prefers `refs/heads/`, target prefers `refs/remotes/<remote>/`.
  - Title: the only subject; with several, the source's last `/` segment with `-` and `_` as spaces and the first letter upper case.
  - Description: one commit gives its body (its subject if the body is empty); several give `- <subject>` lines, oldest first, each body indented two spaces under its line.
  - Cut at 4000 characters (Azure's limit for a description).
  - No commits: `error` = `no-commits`.
- [ ] **Step 3: `create`**
  - Reject empty source, target or title (`fill-required`), equal branches (`same-branch`) and names starting with `-` (`bad-branch`).
  - When `refs/heads/<source>` exists: compare with `git ls-remote --heads <remote> refs/heads/<source>`. Push needed if the server has no such branch, or the local tip differs and is not an ancestor of the server's (`git merge-base --is-ancestor`).
  - Push needed: `host::confirm(confirm-push, source)`; on no, stop. On yes, `git push <remote> refs/heads/<source>:refs/heads/<source>`.
  - `az repos pr create` with the same arguments as today's `ask_new`. Success: notify `created`, `done: true`. Failure: `error` = `i18n::explain(&error)`.
- [ ] **Step 4: Wire it**
  - `plugin.toml`: `[[contributes.dialogs]]` id `azure-new-pr`, title `New Pull Request`, `web = "app/new_pr.html"`, 620×640; `[[contributes.menus]]` `menu = "git.branch.context"`, `command = "create"`; `version = "0.14.0"` (also `Cargo.toml`). Add the dialog title to the 10 `locales/*.json`.
  - `lib.rs`: field `new_pr`; `"create"` calls `open`; `Views::handle` routes `new_pr::VIEW`, and on true refreshes the panel and reposts the `prs` view through a new `Apps` method in `app.rs`.
  - The panel's `create` action in `prs.rs` must reach the same `open` and return `After::Stay`.
  - Remove the `ask-source`, `ask-target`, `ask-title`, `ask-description`, `ask-draft`, `confirm-create` strings if nothing else uses them.
- [ ] **Step 5: Verify** — `cargo build --target wasm32-wasip2` (or the target `openidea-plugin build` uses) ends without errors or warnings.

### Task 2: Page

**Files:**
- Create: `app/new_pr.html`, `app/new_pr.js`, `app/new_pr.css`
- Modify: `README.md` (one line in "What it does": create from the panel or a branch's menu)

**Interfaces:**
- Consumes: Task 1's messages.

- [ ] **Step 1: Form** in the order of the spec: Source, Target, Title + "From branch", Description + "From branch", Draft, Cancel, Create. Reuse `app.css` and the field and primary button styles of `setup.css`. Build text with `textContent` only.
- [ ] **Step 2: Branch picker** — a button opening a list with a search field and "Local" / "Remote" groups; arrows and Enter choose; Escape closes only the list (`stopPropagation`, so the dialog stays).
- [ ] **Step 3: Behaviour** — a later state never overwrites typed text except through `fill`; Create disabled from click until the answer; Cancel and `done` call `openidea.dialog.close()`.
- [ ] **Step 4: Verify** — `openidea-plugin build` passes; `openidea-plugin link`, then by hand: open from the panel and from a branch's menu, both "From branch" buttons, and the five Review Focus cases. Creating a real pull request is left to the user.
