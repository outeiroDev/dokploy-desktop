//! Pezas comúns dos diálogos de provedores: o `Dialog` co logo no título, os botóns
//! de alta e de editar, e as validacións de zod que se repiten nos formularios.

use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;
use std::sync::LazyLock;

use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::icons::data_tools_icons::{git_icon, github_icon};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `utils.gitProvider.getAll.invalidate()`: a lista volve cargar.
pub type OnSaved = Rc<dyn Fn(&mut Window, &mut App)>;

/// Erros de validación por campo (`FormMessage`).
pub type Errors = HashMap<&'static str, SharedString>;

/// `GithubIcon`, `GitlabIcon`, `BitbucketIcon`, `GiteaIcon`.
pub fn provider_icon(provider: &str, size: Pixels) -> AnyElement {
    if provider == "github" {
        return github_icon().size(size).into_any_element();
    }
    git_icon(provider, size).map_or_else(|| div().into_any_element(), IntoElement::into_any_element)
}

/// `<Dialog><DialogContent className="sm:max-w-*"><DialogHeader><DialogTitle className="flex items-center gap-2">`
/// co logo do provedor (`provider`) e, se o hai, `DialogDescription`.
pub fn open<V: Render>(
    view: Entity<V>,
    width: Pixels,
    title: &'static str,
    provider: Option<&'static str>,
    description: Option<&'static str>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(width)
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title)
                            .when_some(provider, |el, p| el.child(provider_icon(p, px(20.)))),
                    )
                    .when_some(description, |el, d| {
                        el.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child(d),
                        )
                    }),
            )
            .child(
                div()
                    .id("git-provider-form")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

/// Os botóns de alta (`[&>button]:grow`). `colors = Some((bg, hover))` para os de cor
/// (`bg-purple-700 text-white hover:bg-purple-600`...); `None` = `variant="secondary"`.
pub fn add_button(
    id: &'static str,
    provider: &'static str,
    label: &'static str,
    colors: Option<(Hsla, Hsla)>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, hover, fg) = match colors {
        Some((bg, hover)) => (bg, hover, hsla(0., 0., 1., 1.)),
        None => (color::secondary(), color::secondary_hover(), color::foreground()),
    };
    div()
        .id(id)
        .flex()
        .flex_grow(1.)
        .items_center()
        .justify_center()
        .gap_1()
        .h_10()
        .px_4()
        .py_2()
        .rounded(radius::lg())
        .bg(bg)
        .text_color(fg)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(on_click)
        .child(provider_icon(provider, px(16.)))
        .child(label)
}

/// `<Button variant="ghost" size="icon" className="group hover:bg-blue-500/10"><PenBoxIcon className="size-3.5 text-primary" />`
pub fn edit_button(id: impl Into<ElementId>, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(on_click)
        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
}

/// `<a href target="_blank"><ExternalLink className="text-primary size-4" /></a>`
pub fn external_link(id: impl Into<ElementId>, url: String) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .on_click(move |_, _, cx| cx.open_url(&url))
        .child(icon(Lucide::ExternalLink).text_color(color::primary()))
}

/// `text-sm text-muted-foreground`
pub fn muted(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text.into())
}

/// Unha liña de `list-decimal` / `list-disc` (`list-inside`): marcador e contido.
pub fn list_item(marker: impl Into<SharedString>, content: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap_1()
        .child(div().flex_shrink_0().child(marker.into()))
        .child(div().flex_1().min_w_0().child(content))
}

/// Executa `request` e pasa o resultado a `done` dentro da vista.
pub fn run<V: 'static, T: 'static>(
    window: &mut Window,
    cx: &mut Context<V>,
    request: impl Future<Output = anyhow::Result<T>> + 'static,
    done: impl FnOnce(&mut V, anyhow::Result<T>, &mut Window, &mut Context<V>) + 'static,
) {
    cx.spawn_in(window, async move |this, cx| {
        let result = request.await;
        this.update_in(cx, |this, window, cx| {
            done(this, result, window, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// `error.message` do tRPC, ou o erro enteiro se non vén en JSON.
pub fn error_message(err: &anyhow::Error) -> SharedString {
    api_message(err).unwrap_or_else(|| format!("{err:#}")).into()
}

/// `encodeURIComponent`
pub fn encode_uri_component(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `z.string().min(1, { message })`
pub fn required(errors: &mut Errors, field: &'static str, value: &str, message: &'static str) {
    if value.is_empty() {
        errors.insert(field, message.into());
    }
}

/// `z.string().url()`: esquema, `//` e host sen espazos.
pub fn is_url(value: &str) -> bool {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9+.-]*://[^\s/?#]+\S*$").expect("regex"));
    RE.is_match(value)
}

/// `z.string().email()`
pub fn is_email(value: &str) -> bool {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[A-Za-z0-9_'+\-.]*[A-Za-z0-9_+\-]@([A-Za-z0-9][A-Za-z0-9\-]*\.)+[A-Za-z]{2,}$").expect("regex")
    });
    RE.is_match(value)
}

/// `z.union([z.string().url(), z.literal("")]).optional().transform(v => v === "" ? undefined : v)`:
/// a URL interna opcional de GitLab e Gitea.
pub fn internal_url(errors: &mut Errors, field: &'static str, value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    if !is_url(value) {
        errors.insert(field, "Invalid URL".into());
    }
    Some(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::{is_email, is_url};

    #[test]
    fn urls_and_emails_like_zod() {
        assert!(is_url("https://gitlab.com"));
        assert!(is_url("http://gitlab:80"));
        assert!(!is_url("gitlab.com"));
        assert!(!is_url("https://"));
        assert!(is_email("me@example.com"));
        assert!(!is_email(""));
        assert!(!is_email("me@example"));
    }
}
