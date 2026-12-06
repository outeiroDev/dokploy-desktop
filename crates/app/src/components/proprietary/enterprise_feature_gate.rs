//! ≈ `components/proprietary/enterprise-feature-gate.tsx`: `EnterpriseFeatureLocked` e
//! `EnterpriseFeatureGate` (pinta o contido só se a instancia ten licenza enterprise).
//!
//! En Dokploy cada `EnterpriseFeatureGate` fai `licenseKey.haveValidLicenseKey.useQuery()`
//! (cacheado por react-query); aquí a vista que o usa garda o resultado (`fetch_license`)
//! e pásallo a `gate` (`None` = `isPending`).

use dokploy_api::routers::proprietary::license_key;
use gpui_kit::*;

use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};

/// `lockedProps` (`title`, `description`, `ctaLabel`); `ctaHref` é sempre a licenza.
#[derive(Clone, Copy)]
pub struct LockedProps {
    pub title: &'static str,
    pub description: &'static str,
    pub cta_label: &'static str,
}

impl Default for LockedProps {
    fn default() -> Self {
        Self {
            title: "Enterprise feature",
            description: "This feature is part of Dokploy Enterprise. Add a valid license to use it.",
            cta_label: "Go to License",
        }
    }
}

/// `api.licenseKey.haveValidLicenseKey.useQuery()`: `apply` recibe `Some(valid)`
/// (un erro conta como sen licenza, igual que `!haveValidLicense` con `data` baleiro).
pub fn fetch_license<V: 'static>(cx: &mut Context<V>, apply: impl FnOnce(&mut V, bool) + 'static) {
    fetch(cx, |c| async move { license_key::have_valid_license_key(&c).await }, move |this: &mut V, r, _| {
        apply(this, r.unwrap_or(false))
    });
}

/// `<EnterpriseFeatureLocked>` (sen `compact`, que estas páxinas non usan).
pub fn enterprise_feature_locked(id: impl Into<ElementId>, props: LockedProps) -> Div {
    // `Card className="border-dashed bg-transparent"`
    div()
        .flex()
        .flex_col()
        .rounded(radius::xl())
        .border_1()
        .border_dashed()
        .border_color(color::border())
        .text_sm()
        .child(
            card::card_header().child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .rounded_full()
                            .bg(color::muted())
                            .p_4()
                            .child(icon(Lucide::Lock).size_8().text_color(color::muted_foreground())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(props.title))
                            .child(
                                div()
                                    .max_w(px(384.))
                                    .text_center()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child(props.description),
                            ),
                    ),
            ),
        )
        .child(
            card::card_content().child(
                div().flex().justify_center().child(
                    Button::new(id)
                        .variant(Variant::Secondary)
                        .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::License), window, cx))
                        .child(props.cta_label),
                ),
            ),
        )
}

/// `<EnterpriseFeatureGate lockedProps>{children}</EnterpriseFeatureGate>`.
pub fn gate(
    id: impl Into<ElementId>,
    have_valid_license: Option<bool>,
    locked: LockedProps,
    window: &Window,
    children: impl FnOnce() -> AnyElement,
) -> AnyElement {
    let id: ElementId = id.into();
    match have_valid_license {
        // `flex items-center gap-2 justify-center min-h-[25vh]` + "Checking license..."
        None => div()
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .min_h(window.viewport_size().height * 0.25)
            .child(ui::spin(id, icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground())))
            .child(div().text_sm().text_color(color::muted_foreground()).child("Checking license..."))
            .into_any_element(),
        Some(false) => enterprise_feature_locked(id, locked).into_any_element(),
        Some(true) => children(),
    }
}

/// Variante sen consulta propia: le `have_valid_license`, que xa carga a sesión
/// (`ManageCustomRoles` vive dentro de Users, onde a sesión xa está lista).
pub fn gate_session(
    id: impl Into<ElementId>,
    locked: LockedProps,
    children: impl IntoElement,
    cx: &App,
) -> AnyElement {
    if crate::utils::session::session(cx).read(cx).have_valid_license {
        children.into_any_element()
    } else {
        enterprise_feature_locked(id, locked).into_any_element()
    }
}
