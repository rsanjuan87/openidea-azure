mod common;

use azure_repos::AzureRepos;
use common::*;
use openidea_plugin::McpProvider;
use openidea_plugin::Position;
use openidea_plugin::providers::{Document, Providers};

#[test]
fn agents_read_pull_requests_through_mcp() {
    let host = azure();
    host.on_process("az", |_, _| Ok(ok(&format!("[{PR}]"))));
    let out = AzureRepos::default()
        .call("list_pull_requests", "{}", &host.invocation())
        .unwrap();
    assert!(
        out.contains("#7") && out.contains("feature/x → main"),
        "{out}"
    );
}

#[test]
fn an_unknown_tool_or_bad_argument_is_an_error() {
    let host = azure();
    let mut plugin = AzureRepos::default();
    assert!(
        plugin
            .call("drop_everything", "{}", &host.invocation())
            .is_err()
    );
    assert!(
        plugin
            .call("get_work_item", "{}", &host.invocation())
            .is_err()
    );
    assert!(runs(&host, "az").is_empty());
}

fn complete(path: &str, text: &str) -> Vec<String> {
    let doc = Document {
        path: path.into(),
        language: "yaml".into(),
        version: 1,
        text: text.into(),
    };
    let at = Position::new(0, text.encode_utf16().count() as u32);
    AzureRepos::default()
        .completion(&doc, at, None)
        .into_iter()
        .map(|c| c.label)
        .collect()
}

#[test]
fn suggests_keys_and_tasks_in_pipeline_files_only() {
    let _host = azure();
    assert!(complete("/p/azure-pipelines.yml", "st").contains(&"stages".to_string()));
    assert!(
        complete("/p/azure-pipelines.yml", "- task: ").contains(&"DotNetCoreCLI@2".to_string())
    );
    assert!(complete("/p/docker-compose.yml", "st").is_empty());
}
