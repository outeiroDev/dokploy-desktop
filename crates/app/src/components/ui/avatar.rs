//! ≈ `components/ui/avatar.tsx` (só `AvatarFallback`) + `getFallbackAvatarInitials`
//! de `lib/utils.ts`.

use gpui_kit::*;

use crate::globals::color;

/// `getFallbackAvatarInitials(fullName)`
pub fn initials(full_name: &str) -> String {
    if full_name.is_empty() {
        return "CN".into();
    }
    let mut parts = full_name.split(' ');
    let name = parts.next().unwrap_or("");
    let surname = parts.next().unwrap_or("");
    if surname.is_empty() {
        return name.chars().take(2).collect::<String>().to_uppercase();
    }
    name.chars()
        .take(1)
        .chain(surname.chars().take(1))
        .collect::<String>()
        .to_uppercase()
}

/// Avatar sen imaxe: `bg-muted text-sm text-muted-foreground` + borde `after:border-border`.
pub fn fallback(text: impl Into<SharedString>, size: Pixels, radius: Pixels) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(size)
        .rounded(radius)
        .border_1()
        .border_color(color::border())
        .bg(color::muted())
        .text_sm()
        .text_color(color::muted_foreground())
        .child(text.into())
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn same_as_dokploy() {
        assert_eq!(initials("sysadmin sensesbit"), "SS");
        assert_eq!(initials("joel"), "JO");
        assert_eq!(initials(""), "CN");
    }
}
