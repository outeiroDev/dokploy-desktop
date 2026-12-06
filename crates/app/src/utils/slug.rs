//! ≈ `apps/dokploy/src/lib/slug.ts`

/// `slugify` de `lib/slug.ts` (paquete `slugify` con `lower` e `strict`).
pub fn slugify(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let cleaned: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .collect();
    let cleaned = if cleaned.is_empty() { "service".to_string() } else { cleaned };
    cleaned
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}


#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn slug_like_dokploy() {
        assert_eq!(slugify("My Project!"), "my-project");
        assert_eq!(slugify("  Hello   World "), "hello-world");
        assert_eq!(slugify("¡¡!!"), "service");
        assert_eq!(slugify(""), "");
    }
}
