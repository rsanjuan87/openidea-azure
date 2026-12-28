mod common;

use azure_repos::AzureRepos;
use common::*;
use serde_json::json;

const PANELS: [&str; 4] = ["prs", "pipelines", "boards", "code"];

#[test]
fn every_panel_answers_as_itself_with_its_own_filters() {
    let host = azure();
    host.on_process("az", |_, _| Ok(ok("[]")));
    let mut plugin = AzureRepos::default();
    for (view, first) in PANELS
        .into_iter()
        .zip(["active", "runs", "assigned", "branches"])
    {
        let page = send(&mut plugin, &host, json!({"op":"ready","view":view}));
        assert_eq!(page["context"]["tab"], view);
        assert_eq!(page["filters"][0]["id"], first);
    }
    let page = send(
        &mut plugin,
        &host,
        json!({"op":"filter","value":"mine","view":"prs"}),
    );
    assert_eq!(page["context"]["filter"], "mine");
    let other = send(&mut plugin, &host, json!({"op":"ready","view":"boards"}));
    assert_eq!(other["context"]["filter"], "");
}

#[test]
fn the_manifest_declares_a_panel_with_its_own_icon_for_each() {
    let manifest = include_str!("../plugin.toml");
    for view in PANELS {
        assert!(manifest.contains(&format!("id = \"{view}\"\n")), "{view}");
        assert!(
            manifest.contains(&format!("icon = \"icons/{view}.svg\"")),
            "{view} icon"
        );
    }
}
