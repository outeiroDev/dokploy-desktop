//! ≈ `components/dashboard/settings/git/github/` + `utils/github-utils.ts`.

pub mod add_github_provider;
pub mod edit_github_provider;

pub const DEFAULT_GITHUB_URL: &str = "https://github.com";

/// `resolveGithubBaseUrl`: a orixe (`https://host[:porto]`) e o erro que pinta o formulario.
#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedGithubBaseUrl {
    pub base_url: String,
    pub error: Option<String>,
}

/// O mesmo que `resolveGithubBaseUrl` de Dokploy (que usa `new URL()`): baleiro = github.com,
/// sen esquema = `https://`, só https e un hostname con punto.
pub fn resolve_github_base_url(value: &str) -> ResolvedGithubBaseUrl {
    let trimmed = value.trim();
    let raw = if trimmed.is_empty() { DEFAULT_GITHUB_URL } else { trimmed };
    let lower = raw.to_ascii_lowercase();
    let with_scheme = if lower.starts_with("http://") || lower.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let invalid = || ResolvedGithubBaseUrl {
        base_url: with_scheme.clone(),
        error: Some(format!("\"{raw}\" is not a valid URL")),
    };

    let Some((scheme, rest)) = with_scheme.split_once("://") else {
        return invalid();
    };
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h, p),
        Some(_) => return invalid(),
        None => (host_port, ""),
    };
    let valid_host = !host.is_empty()
        && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !valid_host || port.parse::<u32>().is_ok_and(|p| p > 65535) {
        return invalid();
    }
    // `URL.origin` omite o porto por defecto.
    let port = match (scheme.as_str(), port) {
        (_, "") | ("https", "443") | ("http", "80") => String::new(),
        (_, p) => format!(":{}", p.trim_start_matches('0').parse::<u32>().unwrap_or(0)),
    };
    let origin = |host: &str| format!("{scheme}://{}{port}", host.to_ascii_lowercase());

    if scheme != "https" {
        return ResolvedGithubBaseUrl {
            base_url: origin(host),
            error: Some(
                "Only https is supported. Creating the app over http would leave it orphaned on your instance."
                    .into(),
            ),
        };
    }

    // "acme.ghe.com." resolve igual que "acme.ghe.com", pero o punto final saltaría as comprobacións.
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if !host.contains('.') {
        return ResolvedGithubBaseUrl {
            base_url: origin(&host),
            error: Some(format!("\"{host}\" is not a fully qualified hostname")),
        };
    }
    ResolvedGithubBaseUrl {
        base_url: origin(&host),
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_github_base_url;

    #[test]
    fn resolves_like_dokploy() {
        let ok = |v: &str| resolve_github_base_url(v).base_url;
        assert_eq!(ok(""), "https://github.com");
        assert_eq!(ok("acme.ghe.com"), "https://acme.ghe.com");
        assert_eq!(ok("https://GitHub.Acme.com/some/path"), "https://github.acme.com");
        assert_eq!(ok("https://acme.ghe.com.:443"), "https://acme.ghe.com");
        assert!(resolve_github_base_url("https://github.com").error.is_none());
        assert!(resolve_github_base_url("http://github.com").error.unwrap().starts_with("Only https"));
        assert_eq!(
            resolve_github_base_url("localhost").error.unwrap(),
            "\"localhost\" is not a fully qualified hostname"
        );
        assert_eq!(resolve_github_base_url("a b").error.unwrap(), "\"a b\" is not a valid URL");
    }
}
