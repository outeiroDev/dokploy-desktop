//! Teclado → bytes para o pty, como fai xterm.js (e `crates/terminal/src/mappings/keys.rs`
//! de Zed): secuencias de escape para Enter, frechas, F1-F12..., Ctrl+letra como carácter
//! de control e Alt como Meta (`ESC` + tecla). O texto normal non pasa por aquí: chega
//! polo `InputHandler` da plataforma (inclúe acentos e IME).

use std::borrow::Cow;

use gpui_kit::Keystroke;

/// En macOS Option compón caracteres (`fixMacOsAltKeys` en Dokploy); no resto é Meta.
pub const ALT_IS_META: bool = !cfg!(target_os = "macos");

/// Código de modificadores de xterm: `1 + shift + 2·alt + 4·ctrl` (só se hai algún).
fn modifier_code(ks: &Keystroke) -> Option<u8> {
    let m = &ks.modifiers;
    let code = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    (code > 1).then_some(code)
}

/// Carácter de control de `Ctrl+<tecla>` (`Ctrl+C` → `0x03`).
fn control_char(key: &str) -> Option<char> {
    let mut chars = key.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let byte = match c.to_ascii_lowercase() {
        c @ 'a'..='z' => c as u8 - b'a' + 1,
        '@' | '2' | ' ' => 0,
        '[' | '3' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '6' => 0x1e,
        '_' | '-' | '7' => 0x1f,
        '?' | '8' => 0x7f,
        _ => return None,
    };
    Some(byte as char)
}

/// `CSI <n> ~` con modificadores opcionais (`Insert`, `Delete`, `PageUp`, F5-F12...).
fn tilde(n: u8, ks: &Keystroke) -> Cow<'static, str> {
    match modifier_code(ks) {
        Some(m) => format!("\x1b[{n};{m}~").into(),
        None => format!("\x1b[{n}~").into(),
    }
}

/// Frechas, Home/End e F1-F4: `ESC O x` en modo aplicación (sen modificadores),
/// `CSI x` en modo normal e `CSI 1;<m> x` con modificadores.
fn cursor(letter: char, app_cursor: bool, ks: &Keystroke) -> Cow<'static, str> {
    match modifier_code(ks) {
        Some(m) => format!("\x1b[1;{m}{letter}").into(),
        None if app_cursor => format!("\x1bO{letter}").into(),
        None => format!("\x1b[{letter}").into(),
    }
}

/// Bytes que manda a tecla, ou `None` se a ten que tratar outro (texto normal, atallos
/// de Cmd...). `app_cursor` é o modo DECCKM (`TermMode::APP_CURSOR`).
pub fn to_esc_str(ks: &Keystroke, app_cursor: bool, alt_is_meta: bool) -> Option<Cow<'static, str>> {
    let m = &ks.modifiers;
    if m.platform {
        return None;
    }
    let s: Cow<'static, str> = match ks.key.as_str() {
        "enter" if m.alt => "\x1b\r".into(),
        "enter" => "\r".into(),
        "escape" => "\x1b".into(),
        "tab" if m.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "backspace" if m.control => "\x08".into(),
        "backspace" if m.alt => "\x1b\x7f".into(),
        "backspace" => "\x7f".into(),
        "space" if m.control => "\x00".into(),
        "space" if m.alt && alt_is_meta => "\x1b ".into(),
        "space" => return None,
        "up" => cursor('A', app_cursor, ks),
        "down" => cursor('B', app_cursor, ks),
        "right" => cursor('C', app_cursor, ks),
        "left" => cursor('D', app_cursor, ks),
        "home" => cursor('H', app_cursor, ks),
        "end" => cursor('F', app_cursor, ks),
        "insert" => tilde(2, ks),
        "delete" => tilde(3, ks),
        "pageup" => tilde(5, ks),
        "pagedown" => tilde(6, ks),
        "f1" => cursor('P', true, ks),
        "f2" => cursor('Q', true, ks),
        "f3" => cursor('R', true, ks),
        "f4" => cursor('S', true, ks),
        "f5" => tilde(15, ks),
        "f6" => tilde(17, ks),
        "f7" => tilde(18, ks),
        "f8" => tilde(19, ks),
        "f9" => tilde(20, ks),
        "f10" => tilde(21, ks),
        "f11" => tilde(23, ks),
        "f12" => tilde(24, ks),
        key if m.control => {
            let c = control_char(key)?;
            if m.alt { format!("\x1b{c}").into() } else { c.to_string().into() }
        }
        key if m.alt && alt_is_meta => {
            let typed = ks.key_char.as_deref().unwrap_or(key);
            // AltGr (p.ex. `AltGr+2` = `@`) chega como Alt pero compón outro carácter.
            if typed != key && !typed.eq_ignore_ascii_case(key) {
                typed.to_string().into()
            } else {
                format!("\x1b{typed}").into()
            }
        }
        _ => return None,
    };
    Some(s)
}

/// `Ctrl+Shift+V` / `Shift+Insert` (Cmd+V en macOS).
pub fn is_paste(ks: &Keystroke) -> bool {
    let m = &ks.modifiers;
    if cfg!(target_os = "macos") {
        m.platform && !m.control && !m.alt && ks.key == "v"
    } else {
        (m.control && m.shift && !m.alt && ks.key == "v") || (m.shift && !m.control && ks.key == "insert")
    }
}

/// `Ctrl+Shift+C` (Cmd+C en macOS): copia a selección.
pub fn is_copy(ks: &Keystroke) -> bool {
    let m = &ks.modifiers;
    if cfg!(target_os = "macos") {
        m.platform && !m.control && !m.alt && ks.key == "c"
    } else {
        m.control && m.shift && !m.alt && ks.key == "c"
    }
}

/// Texto pegado como o manda xterm.js: saltos de liña como `\r` e, se a aplicación
/// activou o *bracketed paste* (`?2004h`), entre `ESC[200~` e `ESC[201~`.
pub fn paste_text(text: &str, bracketed: bool) -> String {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        // Sen ESC dentro, para que o texto non poida pechar o bloque.
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', ""))
    } else {
        text
    }
}

/// `convertEol: true` de xterm.js: cada `\n` volve tamén ao inicio da liña.
pub fn convert_eol(bytes: &[u8]) -> Cow<'_, [u8]> {
    if !bytes.contains(&b'\n') {
        return Cow::Borrowed(bytes);
    }
    let mut out = Vec::with_capacity(bytes.len() + 16);
    for &b in bytes {
        if b == b'\n' {
            out.push(b'\r');
        }
        out.push(b);
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &'static str) -> Option<String> {
        to_esc_str(&Keystroke::parse(s).unwrap(), false, true).map(|c| c.into_owned())
    }

    #[test]
    fn plain_text_goes_through_input_handler() {
        assert_eq!(key("a"), None);
        assert_eq!(key("shift-a"), None);
        assert_eq!(key("space"), None);
        assert_eq!(key("cmd-v"), None);
    }

    #[test]
    fn special_keys() {
        assert_eq!(key("enter").as_deref(), Some("\r"));
        assert_eq!(key("backspace").as_deref(), Some("\x7f"));
        assert_eq!(key("tab").as_deref(), Some("\t"));
        assert_eq!(key("shift-tab").as_deref(), Some("\x1b[Z"));
        assert_eq!(key("escape").as_deref(), Some("\x1b"));
        assert_eq!(key("delete").as_deref(), Some("\x1b[3~"));
        assert_eq!(key("pageup").as_deref(), Some("\x1b[5~"));
        assert_eq!(key("f1").as_deref(), Some("\x1bOP"));
        assert_eq!(key("f5").as_deref(), Some("\x1b[15~"));
        assert_eq!(key("f12").as_deref(), Some("\x1b[24~"));
    }

    #[test]
    fn arrows_follow_cursor_mode_and_modifiers() {
        assert_eq!(key("up").as_deref(), Some("\x1b[A"));
        assert_eq!(key("left").as_deref(), Some("\x1b[D"));
        let up = Keystroke::parse("up").unwrap();
        assert_eq!(to_esc_str(&up, true, true).as_deref(), Some("\x1bOA"));
        assert_eq!(key("ctrl-right").as_deref(), Some("\x1b[1;5C"));
        assert_eq!(key("shift-home").as_deref(), Some("\x1b[1;2H"));
        assert_eq!(key("alt-left").as_deref(), Some("\x1b[1;3D"));
    }

    #[test]
    fn ctrl_letters_are_control_chars() {
        assert_eq!(key("ctrl-c").as_deref(), Some("\x03"));
        assert_eq!(key("ctrl-d").as_deref(), Some("\x04"));
        assert_eq!(key("ctrl-z").as_deref(), Some("\x1a"));
        assert_eq!(key("ctrl-shift-a").as_deref(), Some("\x01"));
        assert_eq!(key("ctrl-[").as_deref(), Some("\x1b"));
        assert_eq!(key("ctrl-space").as_deref(), Some("\x00"));
        assert_eq!(key("ctrl-alt-c").as_deref(), Some("\x1b\x03"));
        assert_eq!(key("ctrl-backspace").as_deref(), Some("\x08"));
    }

    #[test]
    fn alt_is_meta() {
        assert_eq!(key("alt-b").as_deref(), Some("\x1bb"));
        assert_eq!(key("alt-backspace").as_deref(), Some("\x1b\x7f"));
        let alt_b = Keystroke::parse("alt-b").unwrap();
        assert_eq!(to_esc_str(&alt_b, false, false), None);
        // AltGr+2 nun teclado español: compón `@`.
        let altgr = Keystroke {
            key: "2".into(),
            key_char: Some("@".into()),
            modifiers: gpui_kit::Modifiers { alt: true, ..Default::default() },
        };
        assert_eq!(to_esc_str(&altgr, false, true).as_deref(), Some("@"));
    }

    #[test]
    fn clipboard_shortcuts() {
        if !cfg!(target_os = "macos") {
            assert!(is_paste(&Keystroke::parse("ctrl-shift-v").unwrap()));
            assert!(is_paste(&Keystroke::parse("shift-insert").unwrap()));
            assert!(!is_paste(&Keystroke::parse("ctrl-v").unwrap()));
            assert!(is_copy(&Keystroke::parse("ctrl-shift-c").unwrap()));
            assert!(!is_copy(&Keystroke::parse("ctrl-c").unwrap()));
        }
    }

    #[test]
    fn paste_normalizes_newlines() {
        assert_eq!(paste_text("a\nb\r\nc", false), "a\rb\rc");
        assert_eq!(paste_text("ls\n", true), "\x1b[200~ls\r\x1b[201~");
        assert_eq!(paste_text("x\x1b[201~y", true), "\x1b[200~x[201~y\x1b[201~");
    }

    #[test]
    fn convert_eol_adds_carriage_return() {
        assert_eq!(&*convert_eol(b"abc"), b"abc");
        assert_eq!(&*convert_eol(b"a\nb\r\n"), b"a\r\nb\r\r\n");
    }
}
