//! ≈ `domains/redeploy-hint.tsx`: os dominios dun compose van como labels de Docker e só
//! se aplican no seguinte despregue. Os mesmos textos no diálogo, na lista e nos avisos.

use gpui_kit::*;

use crate::components::shared::alert_block::{AlertType, alert_block};

pub const COMPOSE_REDEPLOY_HINT: &str =
    "Whenever you make changes to domains, remember to redeploy your compose to apply the changes.";

pub const COMPOSE_REDEPLOY_TOAST: &str = "Redeploy the compose to apply the changes.";

/// `<ComposeRedeployAlert />`
pub fn compose_redeploy_alert() -> Div {
    alert_block(AlertType::Info, COMPOSE_REDEPLOY_HINT)
}
