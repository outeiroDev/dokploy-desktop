//! Iconas de Lucide (as mesmas que `lucide-react` en Dokploy). `gpui-kit-assets`
//! inclúe o set completo: `assets/icons/<nome-kebab>.svg`.

use gpui_kit::component::Icon;
use gpui_kit::*;

pub use gpui_kit::assets::IconName as Lucide;

/// Icona de 16px (`[&_svg]:size-4`, o tamaño por defecto en shadcn).
pub fn icon(name: Lucide) -> Icon {
    Icon::new(name).size_4()
}

/// Icona de Lucide 0.469 que non existe co mesmo nome no catálogo de gpui-kit
/// (p.ex. `trash-2`): servida dende `crates/app/assets/icons/`.
pub fn icon_path(path: &'static str) -> Icon {
    Icon::empty().path(path).size_4()
}

/// `Trash2` de lucide-react.
pub fn trash_2() -> Icon {
    icon_path("icons/trash-2.svg")
}

/// `<Loader2 className="animate-spin" />`
pub fn spinner(size: Pixels) -> impl IntoElement {
    icon(Lucide::LoaderCircle).size(size).with_animation(
        "spinner",
        Animation::new(std::time::Duration::from_secs(1)).repeat(),
        |icon, delta| icon.rotate(percentage(delta)),
    )
}
