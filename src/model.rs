//! What the page shows: the plugin builds it, the page only draws it.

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
}

impl Action {
    pub fn new(id: &'static str, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            value: String::new(),
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Row {
    pub text: String,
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
