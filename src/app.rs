//! The tool windows: the state of each, and what each message of its page does.

use crate::fix::{self, Fix};
use crate::model::{Detail, Item};
use crate::panel::Panel;
use crate::scope::Scope;
use crate::{accounts, actions, az, boards, code, config, i18n, pipelines, prs};
use openidea_plugin::{Invocation, NotificationLevel, host};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The ids of the views, one tool window each.
const TABS: [&str; 4] = ["prs", "pipelines", "boards", "code"];

#[derive(Deserialize, Default)]
#[serde(default)]
struct Message {
    op: String,
    tab: String,
    id: String,
    action: String,
    value: String,
    /// The `context` of the state the page is showing.
    context: Option<Context>,
}

/// What a posted state shows: it comes back with every message of the page,
/// because one instance serves every window and is dropped when idle.
#[derive(Deserialize, Serialize, Default, Clone)]
struct Context {
    tab: String,
    filter: String,
    scope: String,
}

/// The project, organization and repository a state was loaded for.
fn scope_key(ctx: &Invocation) -> String {
    let root = ctx
        .project()
        .and_then(|p| p.root().ok())
        .unwrap_or_default();
    Scope::of(ctx).map_or_else(
        || root.clone(),
        |s| {
            let repo = s.repo.map(|r| r.repository).unwrap_or_default();
            format!("{root}|{}|{}|{repo}", s.organization, s.name)
        },
    )
}

/// What to reload after an action.
pub enum After {
    Stay,
    Detail,
    List,
}

/// What a tab shows as a list; `Err` is the message to show instead.
pub struct Problem {
    pub text: String,
    pub fixes: Vec<Fix>,
}

impl From<az::AzError> for Problem {
    fn from(error: az::AzError) -> Self {
        Self {
            text: i18n::explain(&error),
            fixes: fix::for_error(&error),
        }
    }
}

impl Problem {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            fixes: Vec::new(),
        }
    }
}

/// One state per tool window, in the order of the views.
pub struct Apps([App; 4]);

impl Default for Apps {
    fn default() -> Self {
        Self(std::array::from_fn(|tab| App {
            tab,
            ..Default::default()
        }))
    }
}

impl Apps {
    /// False when the view is none of these.
    pub fn handle(
        &mut self,
        view: &str,
        message: &str,
        panel: &mut Panel,
        ctx: &Invocation,
    ) -> bool {
        let Some(at) = TABS.iter().position(|t| *t == view) else {
            return false;
        };
        self.0[at].handle(message, panel, ctx);
        true
    }
}

#[derive(Default)]
pub struct App {
    tab: usize,
    /// The chosen filter; empty is the first.
    filter: String,
    items: Vec<Item>,
    selected: Option<String>,
    detail: Option<Detail>,
    message: Option<String>,
    /// The scope the list was loaded for.
    scope: String,
    /// Who `az` is signed in as, once asked.
    account: Option<String>,
    /// The accounts dialog, in the one state that opens it.
    dialog: Option<serde_json::Value>,
    /// The columns when the list is a board.
    board: Option<Vec<String>>,
    fixes: Vec<Fix>,
}

impl App {
    fn tab(&self) -> &'static str {
        TABS[self.tab]
    }

    fn filter(&self) -> &str {
        let chosen = &self.filter;
        if chosen.is_empty() {
            filters(self.tab())[0]
        } else {
            chosen
        }
    }

    pub fn handle(&mut self, message: &str, panel: &mut Panel, ctx: &Invocation) {
        let Ok(message) = serde_json::from_str::<Message>(message) else {
            return;
        };
        if let Some(context) = &message.context
            && !self.restore(context, panel, ctx)
        {
            return self.post();
        }
        match message.op.as_str() {
            "ready" | "refresh" => self.load(panel, ctx),
            "filter" => {
                self.filter = message.value;
                self.selected = None;
                self.load(panel, ctx);
            }
            "select" => {
                if self.tab() == "prs" {
                    panel.selected = message.id.parse().ok();
                }
                let new = self.selected.as_deref() != Some(&message.id);
                self.selected = Some(message.id);
                self.load_detail(panel, ctx);
                if new && self.tab() == "prs" && config::open_changes_on_select() {
                    self.post();
                    if let Some(pr) = panel.find(None).filter(|pr| pr.status == "active") {
                        actions::show_changes(pr, panel.repo.as_ref(), ctx);
                    }
                    return;
                }
            }
            "do" => {
                if let Some(fix) = Fix::from_id(&message.action) {
                    fix.run();
                    return self.post();
                }
                // Only what the list holds can be acted on.
                if !message.id.is_empty() && !self.items.iter().any(|i| i.id == message.id) {
                    return self.post();
                }
                // A log is added to the detail of its own run.
                if message.action == "log" && self.selected.as_deref() != Some(&message.id) {
                    self.selected = Some(message.id.clone());
                    self.load_detail(panel, ctx);
                }
                if message.action == "az-path" {
                    Fix::AzPath.run();
                    return self.post();
                }
                if message.action == "add-account" {
                    accounts::add();
                    // Asked again on the next load.
                    self.account = None;
                    return self.post();
                }
                if message.action == "accounts" {
                    match accounts::overview(ctx) {
                        Ok(overview) => self.dialog = Some(overview.dialog()),
                        Err(error) => az::report(&error),
                    }
                    self.post();
                    self.dialog = None;
                    return;
                }
                match self.act(&message, panel, ctx) {
                    After::Stay => {}
                    After::Detail => self.load_detail(panel, ctx),
                    After::List => self.load(panel, ctx),
                }
            }
            "copy" => {
                if let Some(fix) = Fix::from_id(&message.id) {
                    fix.copy();
                }
                return;
            }
            _ => return,
        }
        self.post();
    }

    /// Puts back what the page shows. False when it showed another project or
    /// repository: the list is then loaded anew and the message dropped.
    fn restore(&mut self, context: &Context, panel: &mut Panel, ctx: &Invocation) -> bool {
        if context.tab != self.tab() {
            return false;
        }
        let scope = scope_key(ctx);
        let same =
            self.filter == context.filter && self.scope == context.scope && self.scope == scope;
        self.filter = context.filter.clone();
        if !same {
            self.selected = None;
            self.load(panel, ctx);
        }
        context.scope == scope
    }

    fn fail(&mut self, problem: Problem) {
        self.items.clear();
        self.detail = None;
        self.message = Some(problem.text);
        self.fixes = problem.fixes;
    }

    fn load(&mut self, panel: &mut Panel, ctx: &Invocation) {
        self.message = None;
        self.scope = scope_key(ctx);
        if self.account.is_none() {
            // Only shown: a failure is left to the list to explain.
            let args = ["account", "show", "--query", "user.name"];
            self.account = az::json::<String>(&args, ctx.project().as_ref()).ok();
        }
        self.fixes.clear();
        self.board = None;
        let tab = self.tab();
        let items = if tab == "prs" {
            prs::list(panel, self.filter(), ctx)
        } else {
            match Scope::of(ctx) {
                None => Err(Problem::new(i18n::t("no-organization"))),
                Some(scope) if scope.name.is_empty() && tab != "code" => {
                    Err(Problem::new(i18n::t("no-project")))
                }
                Some(scope) => self.list_of(&scope),
            }
        };
        match items {
            Ok(items) => {
                if items.is_empty() {
                    self.message = Some(i18n::t("nothing").to_owned());
                }
                self.board =
                    (tab == "boards" && self.filter() == "board").then(|| boards::columns(&items));
                self.items = items;
            }
            Err(problem) => return self.fail(problem),
        }
        match &self.selected {
            Some(id) if self.items.iter().any(|i| &i.id == id) => self.load_detail(panel, ctx),
            _ => {
                self.selected = None;
                self.detail = None;
            }
        }
    }

    fn list_of(&self, scope: &Scope) -> Result<Vec<Item>, Problem> {
        match self.tab() {
            "pipelines" => pipelines::list(scope, self.filter()),
            "boards" => boards::list(scope, self.filter()),
            _ => code::list(scope, self.filter()),
        }
    }

    fn load_detail(&mut self, panel: &mut Panel, ctx: &Invocation) {
        self.detail = None;
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(scope) = Scope::of(ctx) else { return };
        let filter = self.filter().to_owned();
        let detail = match self.tab() {
            "prs" => prs::detail(panel, &scope, &id),
            "pipelines" => pipelines::detail(&scope, &filter, &id).map(Some),
            "boards" => boards::detail(&scope, &id).map(Some),
            _ => code::detail(&scope, &filter, &id).map(Some),
        };
        match detail {
            Ok(detail) => self.detail = detail,
            Err(error) => az::report(&error),
        }
    }

    /// Adds a section to the open detail, replacing an earlier one of its title.
    pub fn section(&mut self, title: &str, text: String) {
        if let Some(detail) = &mut self.detail {
            detail.sections.retain(|s| s.title != title);
            detail.text(title, text);
        }
    }

    fn act(&mut self, message: &Message, panel: &mut Panel, ctx: &Invocation) -> After {
        let Some(scope) = Scope::of(ctx) else {
            host::notify(
                NotificationLevel::Warning,
                crate::TITLE,
                i18n::t("no-organization"),
            );
            return After::Stay;
        };
        let request = Request {
            action: &message.action,
            id: &message.id,
            value: &message.value,
        };
        let filter = self.filter().to_owned();
        let done = match self.tab() {
            "prs" => prs::act(panel, &scope, &request, ctx),
            "pipelines" if request.action == "log" => {
                pipelines::log(&scope, request.id, request.value).map(|text| {
                    self.section(i18n::t("sec-log"), text);
                    After::Stay
                })
            }
            "pipelines" => pipelines::act(&scope, &filter, &request, ctx),
            "boards" => boards::act(&scope, &request, ctx),
            _ => code::act(&scope, &filter, &request, ctx),
        };
        done.unwrap_or_else(|error| {
            az::report(&error);
            After::Stay
        })
    }

    fn post(&self) {
        let active = self.filter();
        let toolbar = match self.tab() {
            "prs" => vec![json!({ "id": "create", "label": i18n::t("create") })],
            "boards" => vec![json!({ "id": "create", "label": i18n::t("new-work-item") })],
            _ => Vec::new(),
        };
        let context = Context {
            tab: self.tab().to_owned(),
            filter: self.filter.clone(),
            scope: self.scope.clone(),
        };
        let state = json!({
            "context": context,
            "account": self.account,
            "dialog": self.dialog,
            "filters": filters(self.tab()).iter().map(|id| json!({
                "id": id, "label": i18n::t(&format!("filter-{id}")), "active": *id == active,
            })).collect::<Vec<_>>(),
            "toolbar": toolbar,
            "message": self.message,
            "commands": self.fixes.iter().map(|fix| json!({
                "id": fix.id(), "line": fix.line(), "copy": i18n::t("copy"), "run": i18n::t("run"),
            })).collect::<Vec<_>>(),
            "items": self.items,
            "board": self.board,
            "selected": self.selected,
            "detail": self.detail,
            "labels": { "search": i18n::t("search"), "refresh": i18n::t("refresh"), "more": i18n::t("menu-more"), "account": i18n::t("accounts"), "close": i18n::t("close") },
        });
        if let Err(error) = host::post_view_message(self.tab(), &state.to_string()) {
            host::notify(NotificationLevel::Error, crate::TITLE, &error.to_string());
        }
    }
}

/// An action of the page on an item.
pub struct Request<'a> {
    pub action: &'a str,
    pub id: &'a str,
    pub value: &'a str,
}

fn filters(tab: &str) -> &'static [&'static str] {
    match tab {
        "prs" => &["active", "mine", "review", "completed"],
        "pipelines" => &["runs", "definitions"],
        "boards" => &["assigned", "recent", "board"],
        _ => &["branches", "tags", "commits"],
    }
}
