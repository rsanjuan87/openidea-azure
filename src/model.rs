//! What the page shows: the plugin builds it, the page only draws it.

use crate::i18n;
use serde::Serialize;

/// An icon of the page with the words that explain it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Mark {
    pub icon: &'static str,
    pub label: String,
}

impl Mark {
    pub fn new(icon: &'static str, label: impl Into<String>) -> Self {
        Self {
            icon,
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    /// Whose avatar the row shows.
    pub person: String,
    pub state: Mark,
    pub icon: &'static str,
    pub marks: Vec<Mark>,
    /// The board column the item belongs to.
    pub column: String,
    /// The label of the row's checkout button; empty for none.
    pub checkout: String,
}

impl Item {
    pub fn new(id: impl Into<String>, title: impl Into<String>, state: Mark) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: state.icon,
            state,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Action {
    pub id: &'static str,
    pub label: String,
    /// Sent back with the action: which thread, log or approval.
    pub value: String,
    /// The label of the menu it sits in; empty for a button of its own.
    pub group: &'static str,
    /// Shown beside the label; empty for none.
    pub icon: &'static str,
    /// Hard to take back: set apart and coloured.
    pub danger: bool,
}

impl Action {
    pub fn new(id: &'static str, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            ..Default::default()
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// The buttons and menus of a detail panel, from the ids of its actions.
    pub fn menus(ids: &[&'static str]) -> Vec<Self> {
        ids.iter()
            .map(|&id| {
                let menu = match id {
                    "approve" | "suggest" | "wait" | "reject" | "reset" => "menu-vote",
                    "autocomplete" | "cancel-autocomplete" | "complete" | "bypass" => {
                        "menu-complete"
                    }
                    "add-reviewer" | "add-work-item" | "add-label" => "menu-add",
                    "assign-me" | "assign" => "menu-assign",
                    "edit-title" | "edit-description" | "publish" | "draft" | "abandon"
                    | "reactivate" | "delete" | "browser" | "copy-link" | "copy-name" => {
                        "menu-more"
                    }
                    _ => "",
                };
                let icon = match id {
                    "approve" => "ok",
                    "suggest" => "suggest",
                    "wait" => "pending",
                    "reject" => "fail",
                    "reset" => "undo",
                    "autocomplete" | "cancel-autocomplete" => "auto",
                    "complete" => "pr-completed",
                    "bypass" => "conflict",
                    _ => "",
                };
                Self {
                    icon,
                    group: if menu.is_empty() { "" } else { i18n::t(menu) },
                    danger: matches!(id, "reject" | "bypass" | "abandon" | "delete" | "cancel"),
                    ..Self::new(id, i18n::t(&format!("do-{id}")))
                }
            })
            .collect()
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Reply {
    pub person: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Row {
    /// The row's subtitle, in bold.
    pub title: String,
    pub text: String,
    /// Muted: a file and line, a date.
    pub meta: String,
    pub person: String,
    pub replies: Vec<Reply>,
    pub icon: &'static str,
    pub actions: Vec<Action>,
}

impl Row {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
    }

    /// A row about a person: their avatar and name.
    pub fn person(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            title: name.clone(),
            person: name,
            ..Default::default()
        }
    }

    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = icon;
        self
    }

    pub fn action(mut self, action: Action) -> Self {
        self.actions.push(action);
        self
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
    /// Preformatted text: a description or a log.
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Detail {
    pub title: String,
    pub subtitle: String,
    pub person: String,
    /// Branches, shown as labels: the source, then the target.
    pub chips: Vec<String>,
    pub marks: Vec<Mark>,
    pub actions: Vec<Action>,
    pub sections: Vec<Section>,
}

impl Detail {
    pub fn rows(&mut self, title: &str, rows: Vec<Row>) {
        if !rows.is_empty() {
            self.sections.push(Section {
                title: title.to_owned(),
                rows,
                text: String::new(),
            });
        }
    }

    pub fn text(&mut self, title: &str, text: impl Into<String>) {
        let text = text.into();
        if !text.trim().is_empty() {
            self.sections.push(Section {
                title: title.to_owned(),
                rows: Vec::new(),
                text,
            });
        }
    }
}
