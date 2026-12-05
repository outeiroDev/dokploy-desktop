//! ≈ `security/ssh-tab.tsx`: axustes do daemon SSH e as chaves autorizadas do usuario.

use dokploy_api::routers::server_security;
use dokploy_api::schema::server_security::{SshSecurity, SshSettings};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Query;
use super::section_header::{error_state, loading_state, section_header};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, bordered};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::badge;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::table::{self, Column};
use crate::components::ui::{sonner, switch};
use crate::globals::color;

const KEY_COLUMNS: [Column; 4] = [Column::flex(0.8), Column::flex(2.4), Column::flex(1.4), Column::flex(0.8).right()];

pub struct SshTab {
    server_id: String,
    can_edit: bool,
    query: Query<SshSecurity>,
    password_authentication: bool,
    permit_root_login: Entity<Select>,
    max_auth_tries: Entity<InputState>,
    applying: bool,
    removing: bool,
    _subs: Vec<Subscription>,
}

impl SshTab {
    pub fn new(server_id: String, can_edit: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let permit_root_login = cx.new(|_| Select::new("prohibit-password", 224.));
        let max_auth_tries = form::input_state("", window, cx);
        form::set_input(&max_auth_tries, "3", window, cx);
        let subs = vec![
            cx.subscribe(&permit_root_login, |_, _, _: &SelectEvent, cx| cx.notify()),
            cx.subscribe(&max_auth_tries, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        let mut this = Self {
            server_id,
            can_edit,
            query: Query::default(),
            password_authentication: false,
            permit_root_login,
            max_auth_tries,
            applying: false,
            removing: false,
            _subs: subs,
        };
        this.refetch(window, cx);
        this
    }

    fn refetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.refetching = self.query.data.is_some() || self.query.error.is_some();
        let id = self.server_id.clone();
        let request = crate::utils::api::call(cx, move |c| async move { server_security::ssh_security(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                if let Ok(data) = &result {
                    this.reset(data, window, cx);
                }
                this.query.set(result);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `useEffect(() => setX(data.settings.x), [data])`
    fn reset(&mut self, data: &SshSecurity, window: &mut Window, cx: &mut Context<Self>) {
        let s = &data.settings;
        self.password_authentication = s.password_authentication;
        let connects_as_root = data.username == "root";
        let mut options = vec![("prohibit-password", "Key only"), ("yes", "Allowed")];
        // `<SelectItem value="no" disabled={connectsAsRoot}>`: aquí non se ofrece.
        if !connects_as_root {
            options.push(("no", "Disabled"));
        }
        let value = s.permit_root_login.clone();
        self.permit_root_login.update(cx, |sel, cx| {
            sel.set_options(options, cx);
            sel.set_value(value, cx);
        });
        form::set_input(&self.max_auth_tries, s.max_auth_tries.to_string(), window, cx);
    }

    fn current(&self, cx: &App) -> (SshSettings, bool) {
        let tries = self.max_auth_tries.read(cx).value().trim().parse::<i64>();
        let settings = SshSettings {
            password_authentication: self.password_authentication,
            permit_root_login: self.permit_root_login.read(cx).value().to_string(),
            max_auth_tries: *tries.as_ref().unwrap_or(&0),
        };
        let valid = tries.is_ok_and(|n| (1..=10).contains(&n));
        (settings, valid)
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (settings, _) = self.current(cx);
        self.applying = true;
        let id = self.server_id.clone();
        let request = crate::utils::api::call(cx, move |c| async move {
            server_security::update_ssh_settings(
                &c,
                &id,
                settings.password_authentication,
                &settings.permit_root_login,
                settings.max_auth_tries,
            )
            .await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.applying = false;
                match result {
                    Ok(()) => {
                        sonner::success("SSH settings applied", None, cx);
                        this.refetch(window, cx);
                    }
                    Err(err) => {
                        sonner::error(ui::message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn remove_key(&mut self, fingerprint: String, window: &mut Window, cx: &mut Context<Self>) {
        self.removing = true;
        let id = self.server_id.clone();
        let request = crate::utils::api::call(cx, move |c| async move {
            server_security::remove_authorized_key(&c, &id, &fingerprint).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Key removed", None, cx);
                        this.refetch(window, cx);
                    }
                    Err(err) => {
                        sonner::error(ui::message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

/// Fila de axuste: etiqueta e descrición á esquerda, control á dereita.
fn setting(title: &'static str, description: String, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(form::label(title))
                .child(div().text_sm().text_color(color::muted_foreground()).child(description)),
        )
        .child(control)
}

impl Render for SshTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let refetching = self.query.refetching;
        if let Some(err) = self.query.error.clone() {
            return error_state(err, refetching, cx.listener(|this, _, window, cx| {
                this.refetch(window, cx);
                cx.notify();
            }))
            .into_any_element();
        }
        let Some(data) = self.query.data.clone() else {
            return loading_state("Reading SSH configuration...").into_any_element();
        };
        let connects_as_root = data.username == "root";
        let (current, tries_valid) = self.current(cx);
        let dirty = current != data.settings;
        let can_edit = self.can_edit;
        let this = cx.entity().downgrade();

        let settings_box = bordered()
            .flex()
            .flex_col()
            .gap_5()
            .when(!can_edit, |el| el.opacity(0.5))
            .child(setting(
                "Password authentication",
                "Allow logging in with a password instead of a key.".into(),
                switch::switch(
                    "ssh-password-auth",
                    self.password_authentication,
                    !can_edit,
                    cx.listener(|this, _, _, cx| {
                        this.password_authentication = !this.password_authentication;
                        cx.notify();
                    }),
                ),
            ))
            .child(setting(
                "Root login",
                if connects_as_root {
                    "Dokploy connects as root, so root login can't be fully disabled.".into()
                } else {
                    "Whether root can log in over SSH.".into()
                },
                div().when(!can_edit, |el| el.occlude()).child(self.permit_root_login.clone()),
            ))
            .child(setting(
                "Max auth tries",
                "Authentication attempts allowed per connection (1-10).".into(),
                div()
                    .w(px(224.))
                    .flex_shrink_0()
                    .child(form::text_input(&self.max_auth_tries).disabled(!can_edit)),
            ))
            .child({
                let this = this.clone();
                div().flex().justify_end().child(
                    Button::new("apply-ssh-settings")
                        .loading(self.applying)
                        .disabled(!can_edit || !dirty || !tries_valid)
                        .on_click(move |_, window, cx| {
                            let this = this.clone();
                            dialog_action::confirm(
                                window,
                                cx,
                                "Apply SSH settings",
                                "The SSH daemon will be reloaded with the new settings and existing sessions stay open. Dokploy then reconnects to verify it still has access; if it can't, the server restores the previous settings automatically within 60 seconds.",
                                move |window, cx| {
                                    this.update(cx, |this, cx| this.apply(window, cx)).ok();
                                },
                            );
                        })
                        .child("Apply settings"),
                )
            });

        let username = data.username.clone();
        let rows: Vec<AnyElement> = if data.authorized_keys.is_empty() {
            vec![
                table::full_row(div().text_center().text_color(color::muted_foreground()).child("No authorized keys found"))
                    .into_any_element(),
            ]
        } else {
            let n = data.authorized_keys.len();
            data.authorized_keys
                .iter()
                .enumerate()
                .map(|(i, key)| {
                    let fingerprint = key.fingerprint.clone();
                    let description = format!(
                        "Anyone using the key {} will no longer be able to log in as {username}.",
                        key.fingerprint
                    );
                    let this = this.clone();
                    table::column_row(
                        ("authorized-key", i),
                        &KEY_COLUMNS,
                        vec![
                            div()
                                .flex()
                                .gap_1()
                                .child(key.kind.clone())
                                .child(div().text_xs().text_color(color::muted_foreground()).child(key.bits.to_string()))
                                .into_any_element(),
                            div()
                                .font_family("monospace")
                                .text_xs()
                                .whitespace_normal()
                                .child(key.fingerprint.clone())
                                .into_any_element(),
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .truncate()
                                        .max_w(px(192.))
                                        .child(if key.comment.is_empty() { "-".into() } else { key.comment.clone() }),
                                )
                                .when(key.used_by_dokploy, |el| el.child(badge::blue("Dokploy")))
                                .into_any_element(),
                            Button::new(("remove-key", i))
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .text_color(color::destructive())
                                .disabled(!can_edit || key.used_by_dokploy || self.removing)
                                .on_click(move |_, window, cx| {
                                    let (this, fingerprint) = (this.clone(), fingerprint.clone());
                                    dialog_action::confirm(window, cx, "Remove authorized key", description.clone(), move |window, cx| {
                                        let fingerprint = fingerprint.clone();
                                        this.update(cx, |this, cx| this.remove_key(fingerprint, window, cx)).ok();
                                    });
                                })
                                .child("Remove")
                                .into_any_element(),
                        ],
                        i + 1 == n,
                    )
                    .into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(section_header(
                "ssh-refresh",
                "SSH",
                format!(
                    "SSH daemon settings (port {}) and the keys allowed to log in as {}.",
                    data.port, data.username
                ),
                refetching,
                cx.listener(|this, _, window, cx| {
                    this.refetch(window, cx);
                    cx.notify();
                }),
            ))
            .when(data.settings.password_authentication, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    "Password authentication is enabled, which makes the server a target for brute force attacks. Dokploy connects with an SSH key, so it is safe to disable it if you also log in with a key.",
                ))
            })
            .child(settings_box)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Authorized keys for {}", data.username)),
                    )
                    .child(
                        table::table()
                            .rounded_lg()
                            .child(table::column_header(
                                &KEY_COLUMNS,
                                ["Type", "Fingerprint", "Comment", "Actions"]
                                    .into_iter()
                                    .map(|h| h.into_any_element())
                                    .collect(),
                            ))
                            .children(rows),
                    ),
            )
            .into_any_element()
    }
}
