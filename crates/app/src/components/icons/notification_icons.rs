//! ≈ `components/icons/notification-icons.tsx` + as iconas de Lucide que usa
//! `notificationsMap` (`Mail`, `PenBoxIcon`). Os SVG están en `crates/app/assets/notification-icons/`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use dokploy_api::schema::notification::NotificationType;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon, icon_path};
use crate::globals::color;
use crate::utils::session::image_from_bytes;

/// Logos a cor (`fill` propios): imaxes.
static ICONS: LazyLock<HashMap<NotificationType, Arc<Image>>> = LazyLock::new(|| {
    use NotificationType::*;
    let svg = |bytes: &[u8]| image_from_bytes(bytes.to_vec()).expect("svg");
    HashMap::from([
        (Slack, svg(include_bytes!("../../../assets/notification-icons/slack.svg"))),
        (Telegram, svg(include_bytes!("../../../assets/notification-icons/telegram.svg"))),
        (Discord, svg(include_bytes!("../../../assets/notification-icons/discord.svg"))),
        (Mattermost, svg(include_bytes!("../../../assets/notification-icons/mattermost.svg"))),
        (Teams, svg(include_bytes!("../../../assets/notification-icons/teams.svg"))),
        (Lark, svg(include_bytes!("../../../assets/notification-icons/lark.svg"))),
        (Gotify, svg(include_bytes!("../../../assets/notification-icons/gotify.svg"))),
        (Pushover, svg(include_bytes!("../../../assets/notification-icons/pushover.svg"))),
    ])
});

/// Icona do provedor de tamaño `size`. `NtfyIcon` e `ResendIcon` usan `currentColor`
/// (van coma iconas de Lucide); `Mail`, `PenBoxIcon` e `ResendIcon` levan `text-muted-foreground`.
pub fn notification_icon(kind: NotificationType, size: Pixels) -> AnyElement {
    if let Some(image) = ICONS.get(&kind) {
        return img(image.clone())
            .size(size)
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
            .into_any_element();
    }
    let muted = color::muted_foreground();
    match kind {
        NotificationType::Ntfy => icon_path("notification-icons/ntfy.svg").size(size).into_any_element(),
        NotificationType::Resend => icon_path("notification-icons/resend.svg")
            .size(size)
            .text_color(muted)
            .into_any_element(),
        NotificationType::Email => icon(Lucide::Mail).size(size).text_color(muted).into_any_element(),
        _ => icon(Lucide::SquarePen).size(size).text_color(muted).into_any_element(),
    }
}
