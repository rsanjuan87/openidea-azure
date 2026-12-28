//! Suggestions while writing a pipeline's YAML.

use openidea_plugin::Position;
use openidea_plugin::providers::{CompletionItem, CompletionKind, Document};

const KEYS: [(&str, &str); 16] = [
    ("trigger", "trigger:\n  - ${1:main}"),
    ("pr", "pr:\n  - ${1:main}"),
    ("pool", "pool:\n  vmImage: ${1:ubuntu-latest}"),
    ("variables", "variables:\n  ${1:name}: ${2:value}"),
    (
        "parameters",
        "parameters:\n  - name: ${1:name}\n    type: ${2:string}",
    ),
    (
        "stages",
        "stages:\n  - stage: ${1:Build}\n    jobs:\n      $0",
    ),
    ("stage", "stage: ${1:Build}"),
    ("jobs", "jobs:\n  - job: ${1:Build}\n    steps:\n      $0"),
    ("job", "job: ${1:Build}"),
    ("steps", "steps:\n  - $0"),
    ("script", "script: ${1:echo Hello}"),
    ("task", "task: $0"),
    ("checkout", "checkout: ${1:self}"),
    ("displayName", "displayName: ${1:name}"),
    ("dependsOn", "dependsOn: ${1:Build}"),
    ("condition", "condition: ${1:succeeded()}"),
];

const TASKS: [&str; 14] = [
    "AzureCLI@2",
    "AzureWebApp@1",
    "Cache@2",
    "CmdLine@2",
    "CopyFiles@2",
    "Docker@2",
    "DotNetCoreCLI@2",
    "Gradle@3",
    "Maven@4",
    "NodeTool@0",
    "PublishBuildArtifacts@1",
    "PublishPipelineArtifact@1",
    "PublishTestResults@2",
    "UsePythonVersion@0",
];

fn is_pipeline(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    name.contains("azure-pipelines") || path.contains("/.azure-pipelines/")
}

pub fn completion(doc: &Document, at: Position) -> Vec<CompletionItem> {
    if !is_pipeline(&doc.path) {
        return Vec::new();
    }
    let line = doc.text.lines().nth(at.line as usize).unwrap_or_default();
    let typed: String = line.chars().take(at.character as usize).collect();
    let typed = typed.trim_start().trim_start_matches("- ");
    if typed.starts_with("task:") {
        return TASKS
            .iter()
            .map(|task| item(task, task, CompletionKind::Function))
            .collect();
    }
    // A key is only suggested where one is being written, not inside a value.
    if typed.contains([':', ' ']) {
        return Vec::new();
    }
    KEYS.iter()
        .map(|(label, snippet)| item(label, snippet, CompletionKind::Property))
        .collect()
}

fn item(label: &str, insert: &str, kind: CompletionKind) -> CompletionItem {
    let mut item = CompletionItem::new(label, kind);
    item.insert_text = insert.to_owned();
    item.snippet = insert.contains('$') && !label.contains('@');
    item
}
