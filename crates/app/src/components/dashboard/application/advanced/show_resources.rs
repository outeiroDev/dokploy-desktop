//! ≈ `advanced/show-resources.tsx` (+ `components/ui/number-input.tsx`): límites e reservas
//! de CPU/memoria, `/dev/shm` e ulimits. Reutilizable polas bases de datos.

use std::collections::HashMap;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value, json};

use super::{ServiceData, reload, update_service};
use crate::components::dashboard::application::advanced::json_number_text;
use crate::components::dashboard::shared::form_select::{FormSelect, SelectOption};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, form, tooltip};
use crate::globals::{color, radius};
use crate::utils::api::OnError;
use crate::utils::api;

const CPU_STEP: f64 = 0.25;
const MEMORY_STEP_MB: f64 = 256.;

const ULIMIT_PRESETS: &[(&str, &str)] = &[
    ("nofile", "nofile (Open Files)"),
    ("nproc", "nproc (Processes)"),
    ("memlock", "memlock (Locked Memory)"),
    ("stack", "stack (Stack Size)"),
    ("core", "core (Core File Size)"),
    ("cpu", "cpu (CPU Time)"),
    ("data", "data (Data Segment)"),
    ("fsize", "fsize (File Size)"),
    ("locks", "locks (File Locks)"),
    ("msgqueue", "msgqueue (Message Queues)"),
    ("nice", "nice (Nice Priority)"),
    ("rtprio", "rtprio (Real-time Priority)"),
    ("sigpending", "sigpending (Pending Signals)"),
];

/// `formatNumber`: enteiros tal cal, o resto con dous decimais.
fn format_number(value: f64) -> String {
    if value.fract() == 0. { format!("{value}") } else { format!("{value:.2}") }
}

/// `UnitConverter` de `number-input.tsx`.
#[derive(Clone, Copy)]
pub enum Converter {
    /// `createConverter(1_000_000_000, cpu => "N CPU")`
    Cpu,
    /// `createConverter(1024 * 1024, mb => "N MB" | "N GB")`
    Memory,
}

impl Converter {
    fn multiplier(self) -> f64 {
        match self {
            Self::Cpu => 1_000_000_000.,
            Self::Memory => 1024. * 1024.,
        }
    }

    pub fn to_value(self, raw: &str) -> f64 {
        raw.trim().parse::<i64>().map(|v| v as f64 / self.multiplier()).unwrap_or(0.)
    }

    pub fn raw_from(self, value: f64) -> String {
        if value <= 0. { String::new() } else { format!("{}", (value * self.multiplier()).round() as i64) }
    }

    pub fn format_display(self, value: f64) -> String {
        if value <= 0. {
            return String::new();
        }
        match self {
            Self::Cpu => format!("{} CPU", format_number(value)),
            Self::Memory if value >= 1024. => format!("{} GB", format_number(value / 1024.)),
            Self::Memory => format!("{} MB", format_number(value)),
        }
    }
}

/// Campos con `NumberInputWithSteps`: (clave, etiqueta, axuda, placeholder, paso, conversor).
const STEP_FIELDS: &[(&str, &str, &str, &str, f64, Converter)] = &[
    (
        "memoryLimit",
        "Memory Limit",
        "Memory hard limit in bytes. Example: 1GB = 1073741824 bytes. Use +/- buttons to adjust by 256 MB.",
        "1073741824 (1GB in bytes)",
        MEMORY_STEP_MB,
        Converter::Memory,
    ),
    (
        "memoryReservation",
        "Memory Reservation",
        "Memory soft limit in bytes. Example: 256MB = 268435456 bytes. Use +/- buttons to adjust by 256 MB.",
        "268435456 (256MB in bytes)",
        MEMORY_STEP_MB,
        Converter::Memory,
    ),
    (
        "cpuLimit",
        "CPU Limit",
        "CPU quota in units of 10^-9 CPUs. Example: 2 CPUs = 2000000000. Use +/- buttons to adjust by 0.25 CPU.",
        "2000000000 (2 CPUs)",
        CPU_STEP,
        Converter::Cpu,
    ),
    (
        "cpuReservation",
        "CPU Reservation",
        "CPU shares (relative weight). Example: 1 CPU = 1000000000. Use +/- buttons to adjust by 0.25 CPU.",
        "1000000000 (1 CPU)",
        CPU_STEP,
        Converter::Cpu,
    ),
    (
        "shmSize",
        "SHM Size",
        "Size of /dev/shm (shared memory) in bytes. Default is 64MB. Use +/- buttons to adjust by 256 MB.",
        "67108864 (64MB in bytes)",
        MEMORY_STEP_MB,
        Converter::Memory,
    ),
];

struct Ulimit {
    name: Entity<FormSelect>,
    soft: Entity<InputState>,
    hard: Entity<InputState>,
}

pub struct ShowResources {
    service: Entity<ServiceData>,
    /// Un input por `STEP_FIELDS`.
    inputs: Vec<Entity<InputState>>,
    ulimits: Vec<Ulimit>,
    errors: HashMap<String, SharedString>,
    pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl ShowResources {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inputs: Vec<Entity<InputState>> = STEP_FIELDS
            .iter()
            .map(|(_, _, _, placeholder, ..)| form::input_state(*placeholder, window, cx))
            .collect();
        let mut subscriptions: Vec<Subscription> = inputs
            .iter()
            // O texto de axuda (`1 GB`, `2 CPU`) depende do valor.
            .map(|i| cx.subscribe(i, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }))
            .collect();
        subscriptions.push(cx.observe_in(&service, window, |this, _, window, cx| this.reset(window, cx)));
        let mut this = Self {
            service,
            inputs,
            ulimits: Vec::new(),
            errors: HashMap::new(),
            pending: false,
            _subscriptions: subscriptions,
        };
        this.reset(window, cx);
        this
    }

    fn push_ulimit(&mut self, name: &str, soft: String, hard: String, window: &mut Window, cx: &mut Context<Self>) {
        let select = FormSelect::build(
            "Select ulimit",
            ULIMIT_PRESETS.iter().map(|(v, l)| SelectOption::new(*v, *l)).collect(),
            cx,
        );
        select.update(cx, |s, cx| s.set_value(name, cx));
        let soft_state = form::input_state("65535", window, cx);
        let hard_state = form::input_state("65535", window, cx);
        form::set_value(&soft_state, soft, window, cx);
        form::set_value(&hard_state, hard, window, cx);
        self.ulimits.push(Ulimit {
            name: select,
            soft: soft_state,
            hard: hard_state,
        });
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.read(cx);
        if service.data.is_none() {
            return;
        }
        let values: Vec<String> = STEP_FIELDS
            .iter()
            .map(|(key, ..)| service.field(key).and_then(Value::as_str).unwrap_or_default().to_string())
            .collect();
        let ulimits: Vec<(String, String, String)> = service
            .field("ulimitsSwarm")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|u| {
                        let name = u.get("Name").and_then(Value::as_str).unwrap_or_default().to_string();
                        (name, json_number_text(u.get("Soft")), json_number_text(u.get("Hard")))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (state, value) in self.inputs.clone().iter().zip(values) {
            form::set_value(state, value, window, cx);
        }
        self.ulimits.clear();
        for (name, soft, hard) in ulimits {
            self.push_ulimit(&name, soft, hard, window, cx);
        }
        cx.notify();
    }

    fn step(&mut self, ix: usize, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (.., step, converter) = STEP_FIELDS[ix];
        let state = self.inputs[ix].clone();
        let current = converter.to_value(&form::value(&state, cx));
        let next = if up { current + step } else { (current - step).max(0.) };
        form::set_value(&state, converter.raw_from(next), window, cx);
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.errors.clear();
        let mut fields = Map::new();
        for ((key, ..), state) in STEP_FIELDS.iter().zip(&self.inputs) {
            let value = form::value(state, cx);
            if *key == "shmSize"
                && !value.is_empty()
                && !(value.chars().all(|c| c.is_ascii_digit())
                    && !value.starts_with('0')
                    && value.parse::<u64>().is_ok_and(|v| v <= 9_007_199_254_740_991))
            {
                self.errors
                    .insert((*key).into(), "SHM size must be a positive integer in bytes".into());
            }
            fields.insert((*key).into(), if value.is_empty() { Value::Null } else { value.into() });
        }
        let mut ulimits = Vec::new();
        for (ix, u) in self.ulimits.iter().enumerate() {
            let name = u.name.read(cx).selected().unwrap_or_default().to_string();
            if name.is_empty() {
                self.errors.insert(format!("{ix}.Name"), "Name is required".into());
            }
            let mut limit = |key: &str, state: &Entity<InputState>| {
                let text = form::value(state, cx);
                // `z.coerce.number().int().min(-1)`: vacío → 0, como `Number("")`.
                let n = if text.trim().is_empty() { Some(0) } else { text.trim().parse::<i64>().ok() };
                match n {
                    Some(n) if n >= -1 => n,
                    Some(_) => {
                        self.errors.insert(format!("{ix}.{key}"), "Must be >= -1".into());
                        0
                    }
                    None => {
                        self.errors.insert(format!("{ix}.{key}"), "Expected integer, received float".into());
                        0
                    }
                }
            };
            let soft = limit("Soft", &u.soft);
            let hard = limit("Hard", &u.hard);
            ulimits.push(json!({ "Name": name, "Soft": soft, "Hard": hard }));
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        fields.insert(
            "ulimitsSwarm".into(),
            if ulimits.is_empty() { Value::Null } else { Value::Array(ulimits) },
        );
        self.pending = true;
        cx.notify();
        let request = update_service(&self.service, fields, cx);
        api::mutate(
            request,
            "Resources Updated",
            OnError::Toast("Error updating the resources"),
            window,
            cx,
            |this, ok, _, cx| {
                this.pending = false;
                if ok {
                    reload(&this.service, cx);
                }
            },
        );
    }

    /// `FormItem` con etiqueta + tooltip e `NumberInputWithSteps`.
    fn step_field(&self, ix: usize, cx: &Context<Self>) -> Div {
        let (key, label, help, _, _, converter) = STEP_FIELDS[ix];
        let state = &self.inputs[ix];
        let numeric = converter.to_value(&form::value(state, cx));
        let display = converter.format_display(numeric);
        let outline_icon = |id: (&'static str, usize), glyph: Lucide| {
            Button::new(id)
                .variant(Variant::Outline)
                .size(Size::IconSm)
                .child(icon(glyph))
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(form::label(label))
                    .child(tooltip::info(("resources-info", ix), help)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                outline_icon(("resources-dec", ix), Lucide::Minus)
                                    .disabled(numeric <= 0.)
                                    .on_click(cx.listener(move |this, _, window, cx| this.step(ix, false, window, cx))),
                            )
                            .child(div().flex_1().child(form::input(state)))
                            .child(
                                outline_icon(("resources-inc", ix), Lucide::Plus)
                                    .on_click(cx.listener(move |this, _, window, cx| this.step(ix, true, window, cx))),
                            ),
                    )
                    .when(!display.is_empty(), |el| {
                        el.child(
                            div()
                                .w_full()
                                .text_center()
                                .text_xs()
                                .text_color(color::muted_foreground())
                                .child(display),
                        )
                    }),
            )
            .when_some(self.errors.get(key).cloned(), |el, e| el.child(form::message(e)))
    }

    fn ulimit_row(&self, ix: usize, u: &Ulimit, cx: &Context<Self>) -> Div {
        let small_label = |t: &'static str| div().text_xs().font_weight(FontWeight::MEDIUM).child(t);
        let err = |k: &str| self.errors.get(&format!("{ix}.{k}")).cloned();
        div()
            .flex()
            .items_start()
            .gap_3()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.3))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(small_label("Type"))
                    .child(u.name.clone())
                    .children(err("Name").map(form::message)),
            )
            .child(
                div()
                    .w_32()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(small_label("Soft Limit"))
                    .child(form::input(&u.soft))
                    .children(err("Soft").map(form::message)),
            )
            .child(
                div()
                    .w_32()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(small_label("Hard Limit"))
                    .child(form::input(&u.hard))
                    .children(err("Hard").map(form::message)),
            )
            .child(
                div().mt_6().child(
                    Button::new(("ulimit-remove", ix))
                        .variant(Variant::Ghost)
                        .size(Size::Icon)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if ix < this.ulimits.len() {
                                this.ulimits.remove(ix);
                            }
                            cx.notify();
                        }))
                        .child(crate::components::ui::icon::trash_2().text_color(color::destructive())),
                ),
            )
    }
}

impl Render for ShowResources {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ulimits: Vec<Div> = self.ulimits.iter().enumerate().map(|(ix, u)| self.ulimit_row(ix, u, cx)).collect();
        let has_ulimits = !ulimits.is_empty();
        layout::card()
            .child(card::card_header().child(layout::header_text(
                "Resources",
                "If you want to decrease or increase the resources to a specific. application or database",
            )))
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(alert_block(
                        AlertType::Info,
                        "Please remember to click Redeploy after modify the resources to apply the changes.",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_8()
                            .w_full()
                            // `grid md:grid-cols-2 gap-4`
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_4()
                                    .child(div().flex().gap_4().child(self.step_field(0, cx)).child(self.step_field(1, cx)))
                                    .child(div().flex().gap_4().child(self.step_field(2, cx)).child(self.step_field(3, cx))),
                            )
                            .child(div().flex().gap_4().child(self.step_field(4, cx)).child(div().flex_1()))
                            // Ulimits
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_4()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(div().text_base().font_weight(FontWeight::MEDIUM).child("Ulimits"))
                                                    .child(tooltip::info(
                                                        "ulimits-info",
                                                        "Set resource limits for the container. Each ulimit has a soft limit (warning threshold) and hard limit (maximum allowed). Use -1 for unlimited.",
                                                    )),
                                            )
                                            .child(
                                                Button::new("add-ulimit")
                                                    .variant(Variant::Outline)
                                                    .size(Size::Sm)
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.push_ulimit("nofile", "65535".into(), "65535".into(), window, cx);
                                                        cx.notify();
                                                    }))
                                                    .child(icon(Lucide::Plus).mr_1())
                                                    .child("Add Ulimit"),
                                            ),
                                    )
                                    .when(has_ulimits, |el| el.child(div().flex().flex_col().gap_3().children(ulimits)))
                                    .when(!has_ulimits, |el| {
                                        el.child(form::description(
                                            "No ulimits configured. Click \"Add Ulimit\" to set resource limits.",
                                        ))
                                    }),
                            )
                            .child(
                                div().flex().w_full().justify_end().child(
                                    Button::new("save-resources")
                                        .loading(self.pending)
                                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                        .child("Save"),
                                ),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Converter;

    #[test]
    fn converters_match_number_input() {
        assert_eq!(Converter::Cpu.to_value("2000000000"), 2.);
        assert_eq!(Converter::Cpu.raw_from(0.25), "250000000");
        assert_eq!(Converter::Cpu.format_display(1.25), "1.25 CPU");
        assert_eq!(Converter::Memory.raw_from(256.), "268435456");
        assert_eq!(Converter::Memory.format_display(256.), "256 MB");
        assert_eq!(Converter::Memory.format_display(1536.), "1.50 GB");
        assert_eq!(Converter::Memory.raw_from(0.), "");
        assert_eq!(Converter::Memory.to_value("abc"), 0.);
    }
}
