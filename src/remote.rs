//! Git remote URL to Azure DevOps repository. The URL is not trusted: whoever
//! sets the remote chooses it.

use crate::config::valid_organization;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AzureRepo {
    /// `https://dev.azure.com/<org>`.
    pub organization: String,
    pub project: String,
    pub repository: String,
}

pub fn parse(url: &str) -> Option<AzureRepo> {
    let url = url.trim().trim_end_matches('/');
    if let Some((_, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/')?;
        let host = authority
            .rsplit_once('@')
            .map_or(authority, |(_, h)| h)
            .to_ascii_lowercase();
        let mut parts: Vec<&str> = path.split('/').collect();
        let organization = if host == "dev.azure.com" {
            (!parts.is_empty()).then(|| parts.remove(0).to_owned())?
        } else {
            let organization = host.strip_suffix(".visualstudio.com")?.to_owned();
            if parts
                .first()
                .is_some_and(|p| p.eq_ignore_ascii_case("DefaultCollection"))
            {
                parts.remove(0);
            }
            organization
        };
        return match parts.as_slice() {
            [project, "_git", repository] => build(&organization, project, repository),
            ["_git", repository] => build(&organization, repository, repository),
            _ => None,
        };
    }
    // scp form: user@host:v3/org/project/repo
    let (authority, path) = url.split_once(':')?;
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, h)| h)
        .to_ascii_lowercase();
    if host != "ssh.dev.azure.com" && host != "vs-ssh.visualstudio.com" {
        return None;
    }
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["v3", organization, project, repository] => build(organization, project, repository),
        _ => None,
    }
}

fn build(organization: &str, project: &str, repository: &str) -> Option<AzureRepo> {
    let (organization, project, repository) =
        (decode(organization), decode(project), decode(repository));
    let plain = |name: &str| !name.is_empty() && !name.chars().any(char::is_control);
    if !valid_organization(&organization) || !plain(&project) || !plain(&repository) {
        return None;
    }
    Some(AzureRepo {
        organization: format!("https://dev.azure.com/{organization}"),
        project,
        repository,
    })
}

/// Percent-decodes `text`; a malformed escape is kept as written.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: Option<&u8>| b.and_then(|&b| (b as char).to_digit(16));
        match (bytes[i], hex(bytes.get(i + 1)), hex(bytes.get(i + 2))) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (byte, ..) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The Azure remote to use out of `(name, url)` pairs: `origin` when it is one.
pub fn pick(remotes: &[(String, String)]) -> Option<AzureRepo> {
    pick_named(remotes).map(|(_, repo)| repo)
}

/// [`pick`], with the name git knows the remote by.
pub fn pick_named(remotes: &[(String, String)]) -> Option<(String, AzureRepo)> {
    let origin = remotes.iter().filter(|(name, _)| name == "origin");
    origin
        .chain(remotes)
        .find_map(|(name, url)| Some((name.clone(), parse(url)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(o: &str, p: &str, r: &str) -> Option<AzureRepo> {
        Some(AzureRepo {
            organization: format!("https://dev.azure.com/{o}"),
            project: p.into(),
            repository: r.into(),
        })
    }

    #[test]
    fn parses_every_azure_form() {
        for url in [
            "https://dev.azure.com/acme/Web/_git/api",
            "https://acme@dev.azure.com/acme/Web/_git/api",
            "git@ssh.dev.azure.com:v3/acme/Web/api",
            "https://acme.visualstudio.com/Web/_git/api",
            "https://acme.visualstudio.com/DefaultCollection/Web/_git/api",
            "acme@vs-ssh.visualstudio.com:v3/acme/Web/api",
        ] {
            assert_eq!(parse(url), repo("acme", "Web", "api"), "{url}");
        }
        assert_eq!(
            parse("https://dev.azure.com/acme/_git/api"),
            repo("acme", "api", "api")
        );
        assert_eq!(
            parse("https://dev.azure.com/acme/Mi%20Proyecto/_git/Caf%C3%A9"),
            repo("acme", "Mi Proyecto", "Café")
        );
        assert_eq!(parse("https://github.com/acme/api.git"), None);
        assert_eq!(
            parse("https://dev.azure.com.evil.test/acme/Web/_git/api"),
            None
        );
    }

    #[test]
    fn prefers_azure_origin_among_remotes() {
        let r = |n: &str, u: &str| (n.to_string(), u.to_string());
        let gh = r("origin", "https://github.com/a/b.git");
        let az = r("azure", "https://dev.azure.com/acme/Web/_git/api");
        assert_eq!(pick(&[gh.clone(), az.clone()]), repo("acme", "Web", "api"));
        let origin = r("origin", "https://dev.azure.com/acme/Web/_git/web");
        assert_eq!(pick(&[az, origin]), repo("acme", "Web", "web"));
        assert_eq!(pick(&[gh]), None);
    }
}
