//! ≈ `APP_NAME_REGEX` de `apps/dokploy/src/utils/schema.ts`

pub const APP_NAME_MESSAGE: &str = "App name supports lowercase letters, numbers, '-' and must start with a letter, end with a letter or number, and cannot contain consecutive '-'";

/// `APP_NAME_REGEX = /^[a-z](?!.*--)([a-z0-9-]*[a-z0-9])?$/` (+ `min(1)`).
pub fn validate_app_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("App name is required");
    }
    let bytes = name.as_bytes();
    let valid = bytes[0].is_ascii_lowercase()
        && !name.contains("--")
        && bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
        && !name.ends_with('-');
    if valid { Ok(()) } else { Err(APP_NAME_MESSAGE) }
}


#[cfg(test)]
mod tests {
    use super::validate_app_name;

    #[test]
    fn app_name_regex() {
        assert!(validate_app_name("my-app-1").is_ok());
        assert!(validate_app_name("a").is_ok());
        assert!(validate_app_name("1app").is_err());
        assert!(validate_app_name("my--app").is_err());
        assert!(validate_app_name("app-").is_err());
        assert!(validate_app_name("App").is_err());
        assert!(validate_app_name("").is_err());
    }
}
