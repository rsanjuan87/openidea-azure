#![allow(dead_code)]
use openidea_plugin::ProcessOutput;
use openidea_plugin::mock::MockHost;

pub const CAPS: &[&str] = &[
    "process:az",
    "process:git",
    "process:security",
    "clipboard",
    "vcs.read",
    "vcs.write",
    "project.read",
];

pub const PR: &str = r#"{"pullRequestId":7,"title":"Add login","sourceRefName":"refs/heads/feature/x",
"targetRefName":"refs/heads/main","createdBy":{"displayName":"Ana"},"isDraft":false,
"description":"Adds login","lastMergeSourceCommit":{"commitId":"aaaa"},
"lastMergeTargetCommit":{"commitId":"bbbb"},"reviewers":[{"displayName":"Luis","vote":10}],
"repository":{"webUrl":"https://dev.azure.com/acme/Web/_git/api"}}"#;

pub fn host() -> MockHost {
    MockHost::install().with_capabilities(CAPS)
}

pub fn ok(stdout: &str) -> ProcessOutput {
    ProcessOutput {
        status: Some(0),
        stdout: stdout.into(),
        stderr: String::new(),
    }
}

pub fn fail(stderr: &str) -> ProcessOutput {
    ProcessOutput {
        status: Some(1),
        stdout: String::new(),
        stderr: stderr.into(),
    }
}

/// Arguments of every `program` run, joined with spaces.
pub fn runs(host: &MockHost, program: &str) -> Vec<String> {
    host.process_runs()
        .iter()
        .filter(|r| r.program == program)
        .map(|r| r.args.join(" "))
        .collect()
}
