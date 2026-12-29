# New pull request dialog

Status: approved on 2026-12-29.

## Why
Creating a pull request is a chain of native prompts where branch names are typed
by hand. It should be possible to create one from the IDE, picking branches and
checking everything before it is sent.

## Approaches
- **A. One web dialog (chosen).** Searchable branch pickers, every field visible
  and editable. More work: a new page.
- **B. Same steps with native pick lists.** Little code, but still one prompt after
  another, with no way back and no natural place for the "From branch" buttons.

## Design
- **Entries:** the panel's create button, the `create` command and a new
  `git.branch.context` menu entry open the same dialog. From the menu, that branch
  is the source (a remote branch without its remote prefix). Otherwise the current
  branch is.
- **Pickers:** source and target are searchable drop-downs grouped into Local and
  Remote, as in the Git Log's branch filter. Only the Azure remote's branches count.
- **Target:** the remote's default branch is preselected.
- **From branch:** one button for the title and one for the description, over the
  commits in the source that are not in the target. Title: the commit's subject
  when there is one, else the branch name in words. Description: the commits with
  their bodies.
- **Unpushed source:** ask before pushing it; without the push nothing is created.
- **Draft** check box, **Cancel** and **Create**. Errors keep the dialog open with
  what was typed.

- The dialog is a popup, so the IDE adds no "Close" row: it closes on a click
  outside or when the window loses focus, and what was typed is lost.

## Constraints
- Branch names starting with `-` are rejected, as elsewhere in the plugin.
- New strings go to every file in `locales/`.
- The menu entry shows in any Git repository; without an Azure remote it warns.

## Left to the builder
Module layout, message protocol and styling, following `app/setup.*` and `src/setup.rs`.
