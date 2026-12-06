//! ≈ `components/proprietary/enterprise-feature-gate.tsx`: `EnterpriseFeatureLocked` e
//! `EnterpriseFeatureGate`.
//!
//! O `licenseKey.haveValidLicenseKey` xa o carga a sesión (`have_valid_license`), así que
//! non hai estado "Checking license...".

use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::card::{card_title, description};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::session;

/// `lockedProps` de `EnterpriseFeatureGate`.
pub struct Locked {
    pub title: &'static str,
    pub description: &'static str,
    pub cta_label: &'static str,
}

impl Default for Locked {
    fn default() -> Self {
        Self {
            title: "Enterprise feature",
            description: "This feature is part of Dokploy Enterprise. Add a valid license to use it.",
            cta_label: "Go to License",
        }
    }
}

/// `EnterpriseFeatureLocked` (variante non compacta): leva a `/dashboard/settings/license`.
pub fn locked(id: &'static str, props: Locked) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_6()
        .p_6()
        .border_1()
        .border_dashed()
        .border_color(color::border())
        .rounded(radius::xl())
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .text_center()
                .child(
                    div()
                        .p_4()
                        .rounded_full()
                        .bg(color::muted())
                        .child(icon(Lucide::Lock).size_8().text_color(color::muted_foreground())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(card_title(props.title).text_lg())
                        .child(div().max_w(px(384.)).child(description(props.description))),
                ),
        )
        .child(
            div().flex().justify_center().child(
                Button::new(id)
                    .variant(Variant::Secondary)
                    .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::License), window, cx))
                    .child(props.cta_label),
            ),
        )
}

/// `EnterpriseFeatureGate`: `children` só con licenza válida.
pub fn gate(id: &'static str, props: Locked, children: impl IntoElement, cx: &App) -> AnyElement {
    if session::session(cx).read(cx).have_valid_license {
        children.into_any_element()
    } else {
        locked(id, props).into_any_element()
    }
}
