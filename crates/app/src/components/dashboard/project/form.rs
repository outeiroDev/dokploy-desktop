//! Pezas comúns dos formularios de `components/dashboard/project/`:
//! `slugify` (`lib/slug.ts`), `APP_NAME_REGEX` (`utils/schema.ts`), `FormLabel`/`FormMessage`,
//! un `Select` de ancho completo (`SelectTrigger` dentro dun `FormItem`) e o
//! selector "Select a Server" que repiten add-application/compose/database/import.

use std::time::{Duration, Instant};

use dokploy_api::routers::{server, settings};
use dokploy_api::schema::ServerOption;
use gpui_kit::component::input::InputState;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::{api, session};

/// `gpui_base::POPUP_PRIORITY`: por riba das capas dos diálogos.
const POPUP_PRIORITY: usize = 100;

/// Valor do servidor local en todos os selectores de servidor.
pub const DOKPLOY: &str = "dokploy";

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

/// `FormLabel`: `text-sm font-medium`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text.into())
}

/// `FormLabel` co `HelpCircle` e o seu tooltip.
pub fn label_with_help(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    help: &'static str,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap_1()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
        .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground()))
        .tooltip(move |window, cx| Tooltip::new(help).build(window, cx))
}

/// `FormMessage`: `text-sm text-destructive`.
pub fn message(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::destructive()).child(text.into())
}

/// `FormItem` (`grid gap-2`): etiqueta, control e erro.
pub fn field(label_el: impl IntoElement, control: impl IntoElement, error: Option<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(label_el)
        .child(control)
        .when_some(error, |el, e| el.child(message(e)))
}

/// `DialogHeader` dos diálogos: título e descrición opcional.
pub fn dialog_title(title: impl Into<SharedString>, description: Option<&'static str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .when_some(description, |el, d| {
            el.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(color::muted_foreground())
                    .child(d),
            )
        })
}

pub enum FormSelectEvent {
    Change,
}

/// Opción do `Select`: valor, texto e un texto secundario á dereita (`Default`, IP...).
#[derive(Clone)]
pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub hint: Option<SharedString>,
}

impl SelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            hint: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// `Select` de shadcn ocupando todo o ancho do formulario (`SelectTrigger` = `w-full h-10`).
pub struct FormSelect {
    options: Vec<SelectOption>,
    value: SharedString,
    placeholder: SharedString,
    /// `SelectLabel` ao final do grupo (`Servers (n)`).
    footer: Option<SharedString>,
    open: bool,
    closed_at: Option<Instant>,
    /// Ancho do disparador no último frame (`min-w-(--radix-select-trigger-width)`).
    trigger_width: std::rc::Rc<std::cell::Cell<Pixels>>,
}

impl EventEmitter<FormSelectEvent> for FormSelect {}

impl FormSelect {
    pub fn new(placeholder: impl Into<SharedString>) -> Self {
        Self {
            options: Vec::new(),
            value: SharedString::default(),
            placeholder: placeholder.into(),
            footer: None,
            open: false,
            closed_at: None,
            trigger_width: std::rc::Rc::new(std::cell::Cell::new(px(240.))),
        }
    }

    pub fn with_options(mut self, options: Vec<SelectOption>, value: impl Into<SharedString>) -> Self {
        self.options = options;
        self.value = value.into();
        self
    }

    pub fn set_options(&mut self, options: Vec<SelectOption>, cx: &mut Context<Self>) {
        self.options = options;
        cx.notify();
    }

    pub fn set_footer(&mut self, footer: Option<SharedString>, cx: &mut Context<Self>) {
        self.footer = footer;
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    /// Cambia o valor sen emitir `Change` (reset do formulario).
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    fn select(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.open = false;
        if value != self.value {
            self.value = value;
            cx.emit(FormSelectEvent::Change);
        }
        cx.notify();
    }
}

impl Render for FormSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.options.iter().find(|o| o.value == self.value).cloned();
        let is_placeholder = selected.is_none();

        let trigger = div()
            .id("form-select-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .w_full()
            .h_10()
            .py_2()
            .pr_2()
            .pl_2p5()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), 0.3))
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .text_sm()
            .whitespace_nowrap()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                let just_closed = this.closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                this.open = !this.open && !just_closed;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .when(is_placeholder, |el| {
                        el.text_color(color::muted_foreground()).child(self.placeholder.clone())
                    })
                    .when_some(selected, |el, o| {
                        el.child(div().truncate().child(o.label)).when_some(o.hint, |el, h| {
                            el.child(div().text_xs().text_color(color::muted_foreground()).child(h))
                        })
                    }),
            )
            .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()));

        let menu = self.open.then(|| {
            let items = self.options.iter().enumerate().map(|(i, o)| {
                let is_selected = o.value == self.value;
                let value = o.value.clone();
                div()
                    .id(("form-select-item", i))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py_1p5()
                    .pr_8()
                    .pl_2()
                    .rounded(radius::md())
                    .text_sm()
                    .cursor_pointer()
                    .hover(|s| s.bg(color::secondary()))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(value.clone(), cx)))
                    .child(o.label.clone())
                    .when_some(o.hint.clone(), |el, h| {
                        el.child(div().text_xs().text_color(color::muted_foreground()).child(h))
                    })
                    .when(is_selected, |el| el.child(div().absolute().right_2().child(icon(Lucide::Check))))
            });
            let content = div()
                .id("form-select-content")
                .flex()
                .flex_col()
                .min_w(self.trigger_width.get())
                .max_h(px(384.))
                .overflow_y_scroll()
                .p_1()
                .rounded(radius::lg())
                .bg(color::card())
                .text_color(color::foreground())
                .shadow_md()
                .border_1()
                .border_color(color::alpha(color::foreground(), 0.1))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open = false;
                    this.closed_at = Some(Instant::now());
                    cx.notify();
                }))
                .children(items)
                .when_some(self.footer.clone(), |el, f| {
                    // `SelectLabel`: `px-2 py-1.5 text-xs text-muted-foreground`
                    el.child(div().px_2().py_1p5().text_xs().text_color(color::muted_foreground()).child(f))
                });
            // Coma `dropdown_menu::popover_below`, pero por riba dos diálogos (que usan
            // `deferred` con prioridade 10+): a mesma prioridade que os popups de gpui-kit.
            div().absolute().top_full().left_0().size_0().child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(div().mt_1().child(content)),
                )
                .with_priority(POPUP_PRIORITY),
            )
        });

        let width = self.trigger_width.clone();
        div()
            .relative()
            .w_full()
            .child(trigger)
            .child(
                canvas(move |bounds, _, _| width.set(bounds.size.width), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(menu)
    }
}

/// "Select a Server" dos diálogos de crear servizos (`server.withSSHKey`,
/// `settings.isCloud`, `settings.getWebServerSettings`).
/// O estado (lista e `showLocalOption = !isCloud && !remoteServersOnly`) vai á vista
/// vía `HasServerChoice`.
pub struct ServerChoice;

impl ServerChoice {
    /// `with_ip`: amosar a IP á dereita (add-application/compose/import).
    pub fn load<T: HasServerChoice + 'static>(with_ip: bool, window: &mut Window, cx: &mut Context<T>) -> Entity<FormSelect> {
        let select = cx.new(|_| FormSelect::new("Dokploy"));
        let request = api::call(cx, |c| async move {
            let servers = server::with_ssh_key_options(&c).await.unwrap_or_default();
            let remote_only = settings::get_web_server_settings(&c)
                .await
                .ok()
                .flatten()
                .is_some_and(|s| s.remote_servers_only);
            Ok((servers, remote_only))
        });
        let target = select.clone();
        cx.spawn_in(window, async move |this, cx| {
            let Ok((servers, remote_only)) = request.await else { return };
            this.update(cx, |this, cx| {
                let is_cloud = session::session(cx).read(cx).is_cloud;
                let show_local = !is_cloud && !remote_only;
                let mut options = Vec::new();
                if show_local {
                    options.push(SelectOption::new(DOKPLOY, "Dokploy").hint("Default"));
                }
                options.extend(servers.iter().map(|s| {
                    let o = SelectOption::new(s.server_id.clone(), s.name.clone());
                    if with_ip { o.hint(s.ip_address.clone()) } else { o }
                }));
                let total = options.len();
                target.update(cx, |s, cx| {
                    s.set_options(options, cx);
                    s.set_footer(Some(format!("Servers ({total})").into()), cx);
                    s.set_placeholder(if show_local { "Dokploy" } else { "Select a Server" }, cx);
                    if show_local {
                        s.set_value(DOKPLOY, cx);
                    }
                });
                this.set_servers(servers, show_local, cx);
            })
            .ok();
        })
        .detach();
        select
    }
}

/// As vistas co selector de servidor gardan a lista e se se mostra o local.
pub trait HasServerChoice {
    fn set_servers(&mut self, servers: Vec<ServerOption>, show_local: bool, cx: &mut Context<Self>)
    where
        Self: Sized;
}

/// `serverId === "dokploy" ? undefined : serverId` (baleiro = sen elixir).
pub fn server_id(select: &Entity<FormSelect>, cx: &App) -> Option<String> {
    let value = select.read(cx).value();
    (!value.is_empty() && value != DOKPLOY).then(|| value.to_string())
}

/// `generateRandomPassword` de `lib/password-utils.ts` (alfanumérico, `/dev/urandom`).
pub fn generate_password(len: usize) -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::io::Read;
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut bytes = vec![0u8; len * 4];
    let from_os = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !from_os {
        let state = std::collections::hash_map::RandomState::new();
        for (i, chunk) in bytes.chunks_mut(8).enumerate() {
            let mut h = state.build_hasher();
            h.write_usize(i);
            h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
            let v = h.finish().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }
    bytes
        .chunks(4)
        .map(|c| CHARSET[u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize % CHARSET.len()] as char)
        .collect()
}

/// `<Input type="password" enablePasswordGenerator>`: ollo para amosar e botón que xera un contrasinal.
pub fn password_input(id: &'static str, state: &Entity<InputState>) -> gpui_kit::component::input::Input {
    let target = state.clone();
    gpui_kit::component::input::Input::new(state)
        .h_10()
        .mask_toggle()
        .suffix(
            div()
                .id(id)
                .cursor_pointer()
                .child(icon(Lucide::RefreshCcw).text_color(color::muted_foreground()))
                .on_click(move |_, window, cx| {
                    let password = generate_password(20);
                    target.update(cx, |s, cx| s.set_value(password, window, cx));
                }),
        )
}

/// `error.message` dun erro da API: o `message` do corpo JSON se o hai.
pub fn error_message(err: &anyhow::Error) -> String {
    if let Some(dokploy_api::Error::Api { body, .. }) = err.downcast_ref::<dokploy_api::Error>()
        && let Ok(json) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(message) = json
            .get("message")
            .or_else(|| json.pointer("/error/message"))
            .or_else(|| json.pointer("/error/json/message"))
            .and_then(serde_json::Value::as_str)
    {
        return message.to_string();
    }
    format!("{err:#}")
}

#[cfg(test)]
mod tests {
    use super::{slugify, validate_app_name};

    #[test]
    fn slug_like_dokploy() {
        assert_eq!(slugify("My Project!"), "my-project");
        assert_eq!(slugify("  Hello   World "), "hello-world");
        assert_eq!(slugify("¡¡!!"), "service");
        assert_eq!(slugify(""), "");
    }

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

    #[test]
    fn password_like_dokploy() {
        let p = super::generate_password(24);
        assert_eq!(p.len(), 24);
        assert!(p.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
