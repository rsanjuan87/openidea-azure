//! The organization, project and repository the invoking window works on.

use crate::az::{self, AzError};
use crate::config;
use crate::remote::{self, AzureRepo};
use openidea_plugin::{Invocation, Project};
use serde_json::Value;

/// Resources Azure DevOps only serves as a preview API.
const PREVIEW: [&str; 3] = ["comments", "resultsummarybybuild", "approvals"];

pub struct Scope {
    pub project: Option<Project>,
    pub organization: String,
    /// The Azure DevOps project; empty when neither remote nor settings name one.
    pub name: String,
    pub repo: Option<AzureRepo>,
    /// What git calls the Azure remote.
    pub remote: Option<String>,
}

impl Scope {
    pub fn of(ctx: &Invocation) -> Option<Self> {
        let project = ctx.project();
        let remotes = project
            .as_ref()
            .and_then(|p| p.vcs_remotes().ok())
            .unwrap_or_default();
        let named = remote::pick_named(&remotes);
        let repo = named.as_ref().map(|(_, repo)| repo.clone());
        let config = config::effective(repo.clone());
        Some(Self {
            project,
            organization: config.organization?,
            name: config.project.unwrap_or_default(),
            repo,
            remote: named.map(|(name, _)| name),
        })
    }

    pub fn org(&self) -> String {
        format!("--organization={}", self.organization)
    }

    /// `az` in the project, parsed as JSON.
    pub fn json(&self, args: &[&str]) -> Result<Value, AzError> {
        az::json(args, self.project.as_ref())
    }

    /// A REST call of Azure DevOps through `az devops invoke`; a `body` is
    /// handed over on stdin, so nothing is written to disk.
    pub fn invoke(
        &self,
        area: &str,
        resource: &str,
        route: &[(&str, &str)],
        query: &[(&str, &str)],
        send: Option<(&str, &Value)>,
    ) -> Result<Value, AzError> {
        let mut args = vec![
            "devops".to_owned(),
            "invoke".to_owned(),
            format!("--area={area}"),
            format!("--resource={resource}"),
            self.org(),
            format!(
                "--api-version=7.1{}",
                if PREVIEW.contains(&resource) {
                    "-preview"
                } else {
                    ""
                }
            ),
        ];
        for (flag, pairs) in [("--route-parameters", route), ("--query-parameters", query)] {
            if !pairs.is_empty() {
                args.push(flag.to_owned());
                args.extend(pairs.iter().map(|(k, v)| format!("{k}={v}")));
            }
        }
        let body = send.map(|(method, body)| {
            args.push(format!("--http-method={method}"));
            args.push("--in-file=/dev/stdin".to_owned());
            body.to_string()
        });
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        az::json_with_input(&args, self.project.as_ref(), body.as_deref())
    }
}
