//! ≈ `components/dashboard/settings/destination/handle-destinations.tsx`: diálogo para
//! engadir ou editar un destino S3 (flags de rclone, cifrado e "Test connection").

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::LazyLock;

use dokploy_api::routers::{destination, server};
use dokploy_api::schema::destination::{Destination, DestinationInput};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use super::constants::S3_PROVIDERS;
use crate::components::dashboard::application::advanced::form;
use crate::components::dashboard::settings::group_select::{Group, GroupSelect};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::{sonner, switch};
use crate::globals::{color, radius};
use crate::utils::{Callback, api, session};

/// `ADDITIONAL_FLAG_ERROR` de `packages/server/src/db/validations/destination.ts`.
pub const ADDITIONAL_FLAG_ERROR: &str =
    "Invalid flag format. Must start with -- (e.g. --s3-sign-accept-encoding=false)";

/// Valida un flag adicional como o `zod` de Dokploy (`min(1)` + `ADDITIONAL_FLAG_REGEX`).
pub fn validate_flag(flag: &str) -> Result<(), &'static str> {
    static FLAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^--[a-zA-Z0-9-]+(=[a-zA-Z0-9._:/@-]+)?$").expect("regex válida")
    });
    if flag.is_empty() {
        Err("Flag cannot be empty")
    } else if FLAG.is_match(flag) {
        Ok(())
    } else {
        Err(ADDITIONAL_FLAG_ERROR)
    }
}

/// O botón "Generate": 32 bytes aleatorios en hexadecimal (`crypto.getRandomValues`).
fn generate_key() -> String {
    let mut bytes = [0u8; 32];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_err()
    {
        // Sen /dev/urandom: hashes aleatorios de std (RandomState) como reserva.
        use std::hash::{BuildHasher as _, Hasher as _};
        let state = std::collections::hash_map::RandomState::new();
        for (i, chunk) in bytes.chunks_mut(8).enumerate() {
            let mut h = state.build_hasher();
            h.write_usize(i);
            chunk.copy_from_slice(&h.finish().to_le_bytes());
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct HandleDestinations {
    destination_id: Option<String>,
    name: Entity<InputState>,
    provider: Entity<GroupSelect>,
    access_key: Entity<InputState>,
    secret_access_key: Entity<InputState>,
    bucket: Entity<InputState>,
    region: Entity<InputState>,
    endpoint: Entity<InputState>,
    /// `useFieldArray("additionalFlags")`
    flags: Vec<Entity<InputState>>,
    encryption_enabled: bool,
    encryption_key: Entity<InputState>,
    /// `typeof destination?.encryptionKey === "string"`
    has_stored_key: bool,
    /// Só en cloud: servidor dende o que probar.
    server: Entity<GroupSelect>,
    errors: HashMap<String, SharedString>,
    /// `connectionError?.message || error?.message`
    error: Option<SharedString>,
    pending: bool,
    testing: bool,
    on_saved: Callback,
    _subscriptions: Vec<Subscription>,
}

/// `<HandleDestinations destinationId? />`: abre o diálogo (con `destination_id` edita).
pub fn open(destination_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let title = if destination_id.is_some() { "Update Destination" } else { "Add Destination" };
    let view = cx.new(|cx| HandleDestinations::new(destination_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        // `sm:max-w-2xl`
        dialog
            .w(px(672.))
            .title(form::dialog_title(
                title,
                Some(
                    "In this section, you can configure and add new destinations for your backups. Please ensure that you provide the correct information to guarantee secure and efficient storage."
                        .into(),
                ),
            ))
            .child(
                div()
                    .id("destination-form-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl HandleDestinations {
    fn new(destination_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let provider = cx.new(|cx| {
            let mut select = GroupSelect::new("Select a S3 Provider");
            let items = S3_PROVIDERS.iter().map(|(k, n)| (k.to_string(), n.to_string()));
            select.set_groups(vec![Group::new(None, items)], cx);
            select
        });
        let server = cx.new(|_| GroupSelect::new("Select a server"));
        let encryption_key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("At least 16 characters")
                .masked(true)
        });
        let session = session::session(cx);
        let subscriptions = vec![
            cx.observe(&provider, |_, _, cx| cx.notify()),
            cx.observe(&server, |_, _, cx| cx.notify()),
            cx.observe(&session, |_, _, cx| cx.notify()),
        ];

        // `server.withSSHKey` (o selector só se ve en cloud)
        let request = api::call(cx, |c| async move { server::with_ssh_key_options(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let servers = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let items = servers.into_iter().map(|s| (s.server_id, s.name));
                let groups = vec![
                    Group::new(Some("Servers"), items),
                    Group::new(None, [("none".to_string(), "None".to_string())]),
                ];
                this.server.update(cx, |s, cx| s.set_groups(groups, cx));
            })
            .ok();
        })
        .detach();

        // `destination.one` → `form.reset`
        if let Some(id) = destination_id.clone() {
            let request = api::call(cx, move |c| async move { destination::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(d) = request.await {
                    this.update_in(cx, |this, window, cx| this.fill(d, window, cx)).ok();
                }
            })
            .detach();
        }

        Self {
            destination_id,
            name: form::input_state("S3 Bucket", window, cx),
            provider,
            access_key: form::input_state("xcas41dasde", window, cx),
            secret_access_key: form::input_state("asd123asdasw", window, cx),
            bucket: form::input_state("dokploy-bucket", window, cx),
            region: form::input_state("us-east-1", window, cx),
            endpoint: form::input_state("https://us.bucket.aws/s3", window, cx),
            flags: Vec::new(),
            encryption_enabled: false,
            encryption_key,
            has_stored_key: false,
            server,
            errors: HashMap::new(),
            error: None,
            pending: false,
            testing: false,
            on_saved,
            _subscriptions: subscriptions,
        }
    }

    fn fill(&mut self, d: Destination, window: &mut Window, cx: &mut Context<Self>) {
        form::set(&self.name, d.name, window, cx);
        let provider = d.provider.unwrap_or_default();
        self.provider.update(cx, |s, cx| s.set_value(provider, cx));
        form::set(&self.access_key, d.access_key, window, cx);
        form::set(&self.secret_access_key, d.secret_access_key, window, cx);
        form::set(&self.bucket, d.bucket, window, cx);
        form::set(&self.region, d.region, window, cx);
        form::set(&self.endpoint, d.endpoint, window, cx);
        self.flags.clear();
        for flag in d.additional_flags.unwrap_or_default() {
            self.add_flag(Some(flag), window, cx);
        }
        self.encryption_enabled = d.encryption_enabled;
        self.has_stored_key = d.encryption_key.is_some();
        form::set(&self.encryption_key, d.encryption_key.unwrap_or_default(), window, cx);
        // `readOnly={hasStoredKey}`
        let stored = self.has_stored_key;
        self.encryption_key.update(cx, |s, cx| s.set_disabled(stored, cx));
        cx.notify();
    }

    /// `append({ value })`
    fn add_flag(&mut self, value: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let state = form::input_state("--s3-sign-accept-encoding=false", window, cx);
        if let Some(value) = value {
            form::set(&state, value, window, cx);
        }
        self.flags.push(state);
        cx.notify();
    }

    fn flag_values(&self, cx: &App) -> Vec<String> {
        self.flags.iter().map(|f| form::value(f, cx)).collect()
    }

    fn input(&self, cx: &App) -> DestinationInput {
        DestinationInput {
            destination_id: self.destination_id.clone(),
            name: form::value(&self.name, cx),
            provider: self.provider.read(cx).value().to_string(),
            access_key: form::value(&self.access_key, cx),
            secret_access_key: form::value(&self.secret_access_key, cx),
            bucket: form::value(&self.bucket, cx),
            region: form::value(&self.region, cx),
            endpoint: form::value(&self.endpoint, cx),
            additional_flags: self.flag_values(cx),
            ..Default::default()
        }
    }

    /// `addDestination` de zod. `with_name = false` é o `form.trigger([...])` do test.
    fn validate(&mut self, input: &DestinationInput, with_name: bool) -> bool {
        self.errors.clear();
        let mut required = |key: &str, value: &str, message: &'static str| {
            if value.is_empty() {
                self.errors.insert(key.to_string(), message.into());
            }
        };
        if with_name {
            required("name", &input.name, "Name is required");
        }
        required("provider", &input.provider, "Provider is required");
        required("accessKeyId", &input.access_key, "Access Key Id is required");
        required("secretAccessKey", &input.secret_access_key, "Secret Access Key is required");
        required("bucket", &input.bucket, "Bucket is required");
        required("endpoint", &input.endpoint, "Endpoint is required");
        for (ix, flag) in input.additional_flags.iter().enumerate() {
            if let Err(message) = validate_flag(flag) {
                self.errors.insert(format!("additionalFlags.{ix}"), message.into());
            }
        }
        self.errors.is_empty()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let mut input = self.input(cx);
        if !self.validate(&input, true) {
            cx.notify();
            return;
        }
        let key = form::value(&self.encryption_key, cx);
        if !self.has_stored_key && self.encryption_enabled && key.len() < 16 {
            self.errors.insert(
                "encryptionKey".into(),
                "The encryption key must be at least 16 characters".into(),
            );
            cx.notify();
            return;
        }
        input.encryption_enabled = Some(self.encryption_enabled);
        input.encryption_key = (!self.has_stored_key && self.encryption_enabled).then_some(key);

        let editing = self.destination_id.is_some();
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing {
                destination::update(&c, &input).await
            } else {
                destination::create(&c, &input).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            format!("Destination {}", if editing { "Updated" } else { "Created" }),
                            None,
                            cx,
                        );
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        let message = form::error_message(&err);
                        sonner::error(
                            format!("Error {} the Destination", if editing { "Updating" } else { "Creating" }),
                            cx,
                        );
                        this.error = Some(message.into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleTestConnection(serverId?)`
    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let mut input = self.input(cx);
        if !self.validate(&input, false) {
            sonner::error("Please fill all required fields", cx);
            cx.notify();
            return;
        }
        let server_id = if is_cloud { self.server.read(cx).selected() } else { None };
        if is_cloud && server_id.is_none() {
            sonner::error("Please select a server", cx);
            return;
        }
        input.destination_id = None;
        input.name = "Test".into();
        input.server_id = server_id;

        self.testing = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { destination::test_connection(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.testing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Connection Success", None, cx);
                    }
                    Err(err) => {
                        sonner::error("Error connecting to provider", cx);
                        this.error = Some(form::error_message(&err).into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.get(key).cloned()
    }

    fn text_field(&self, key: &str, label: &'static str, state: &Entity<InputState>) -> Div {
        form::item(
            Some(form::label(label).into_any_element()),
            form::input(state),
            None,
            self.error(key),
        )
    }

    /// "Additional Flags (Optional)" con "Add Flag" e un input + papeleira por flag.
    fn flags_field(&self, cx: &mut Context<Self>) -> Div {
        let rows = self.flags.iter().enumerate().map(|(ix, state)| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(form::input(state)))
                        .child(
                            Button::new(("remove-flag", ix))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if ix < this.flags.len() {
                                        this.flags.remove(ix);
                                        this.errors.retain(|k, _| !k.starts_with("additionalFlags."));
                                        cx.notify();
                                    }
                                }))
                                .child(trash_2().text_color(color::muted_foreground())),
                        ),
                )
                .when_some(self.error(&format!("additionalFlags.{ix}")), |el, e| el.child(form::message(e)))
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(form::label("Additional Flags (Optional)"))
                    .child(
                        Button::new("add-flag")
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .on_click(cx.listener(|this, _, window, cx| this.add_flag(None, window, cx)))
                            .child(icon(Lucide::Plus))
                            .child("Add Flag"),
                    ),
            )
            .children(rows)
    }

    fn encryption_fields(&self, cx: &mut Context<Self>) -> Div {
        let stored = self.has_stored_key;
        let key_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(form::input(&self.encryption_key).mask_toggle()))
            // `enableCopyButton`
            .child({
                let state = self.encryption_key.clone();
                Button::new("copy-encryption-key")
                    .variant(Variant::Ghost)
                    .size(Size::Icon)
                    .on_click(move |_, _, cx| {
                        let value = state.read(cx).value().to_string();
                        cx.write_to_clipboard(ClipboardItem::new_string(value));
                    })
                    .child(icon(Lucide::Copy))
            })
            .when(!stored, |el| {
                el.child(
                    Button::new("generate-encryption-key")
                        .variant(Variant::Secondary)
                        .on_click(cx.listener(|this, _, window, cx| {
                            form::set(&this.encryption_key, generate_key(), window, cx);
                            this.errors.remove("encryptionKey");
                            cx.notify();
                        }))
                        .child(icon(Lucide::KeyRound))
                        .child("Generate"),
                )
            });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Encryption Key"))
                    .child(key_row)
                    .child(form::description(if stored {
                        "The key cannot be changed once saved. To use a different key, create a new destination."
                    } else {
                        "Generate a key or paste your own. It cannot be changed once saved."
                    }))
                    .when_some(self.error("encryptionKey"), |el, e| el.child(form::message(e))),
            )
            .child(alert_block(
                AlertType::Warning,
                "Store this key outside Dokploy. Without it, encrypted backups cannot be restored.",
            ))
            .when(self.encryption_enabled, |el| {
                el.child(alert_block(
                    AlertType::Info,
                    "New backups are encrypted; existing backups stay as they are.",
                ))
            })
    }

    fn test_button(&self, id: &'static str, text: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(id)
            .variant(Variant::Secondary)
            .loading(self.testing)
            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
            .child(text)
    }
}

impl Render for HandleDestinations {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.destination_id.is_some();
        let is_cloud = session::session(cx).read(cx).is_cloud;

        let encrypt_switch = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_4()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(form::label("Encrypt backups"))
                    .child(form::description(
                        "Encrypts backups before they are uploaded to this destination.",
                    )),
            )
            .child(switch::switch(
                "encrypt-backups",
                self.encryption_enabled,
                false,
                cx.listener(|this, _, _, cx| {
                    this.encryption_enabled = !this.encryption_enabled;
                    cx.notify();
                }),
            ));

        let submit = Button::new("submit-destination")
            .loading(self.pending)
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
            .child(if editing { "Update" } else { "Create" });

        let footer = if is_cloud {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w_full()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .p_2()
                        .rounded(radius::lg())
                        .border_1()
                        .border_color(color::border())
                        .child(form::description(
                            "Select a server to test the destination. If you don't have a server choose the default one.",
                        ))
                        .child(form::item(
                            Some(form::label("Server (Optional)").into_any_element()),
                            self.server.clone(),
                            None,
                            None,
                        ))
                        .child(self.test_button("test-connection", "Test Connection", cx)),
                )
                .child(div().flex().justify_end().child(submit))
        } else {
            div()
                .flex()
                .flex_row()
                .gap_4()
                .w_full()
                .justify_between()
                .child(self.test_button("test-connection", "Test connection", cx))
                .child(submit)
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(self.text_field("name", "Name", &self.name))
            .child(form::item(
                Some(form::label("Provider").into_any_element()),
                self.provider.clone(),
                None,
                self.error("provider"),
            ))
            .child(self.text_field("accessKeyId", "Access Key Id", &self.access_key))
            .child(self.text_field("secretAccessKey", "Secret Access Key", &self.secret_access_key))
            .child(self.text_field("bucket", "Bucket", &self.bucket))
            .child(self.text_field("region", "Region", &self.region))
            .child(self.text_field("endpoint", "Endpoint", &self.endpoint))
            .child(self.flags_field(cx))
            .child(encrypt_switch)
            .when(self.encryption_enabled || self.has_stored_key, |el| el.child(self.encryption_fields(cx)))
            .child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::{ADDITIONAL_FLAG_ERROR, generate_key, validate_flag};

    #[test]
    fn flags_like_dokploy() {
        assert_eq!(validate_flag("--s3-sign-accept-encoding=false"), Ok(()));
        assert_eq!(validate_flag("--s3-no-head"), Ok(()));
        assert_eq!(validate_flag(""), Err("Flag cannot be empty"));
        assert_eq!(validate_flag("-x"), Err(ADDITIONAL_FLAG_ERROR));
        assert_eq!(validate_flag("--a=b c"), Err(ADDITIONAL_FLAG_ERROR));
        assert_eq!(validate_flag("--a=$(rm)"), Err(ADDITIONAL_FLAG_ERROR));
    }

    #[test]
    fn generated_key_is_64_hex_chars() {
        let key = generate_key();
        assert_eq!(key.len(), 64);
        assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
