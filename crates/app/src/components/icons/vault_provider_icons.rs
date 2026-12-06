//! ≈ `components/icons/vault-provider-icons.tsx` (`vaultProviderIcons`). Os SVG están en
//! `crates/app/assets/vault-provider-icons/`.
//!
//! Os de `currentColor` (HashiCorp, Infisical, Scaleway, Phase) van coma iconas e herdan
//! a cor do texto; Doppler e Azure levan degradados e van como imaxes. AWS mestura
//! `currentColor` co laranxa, así que o seu SVG ten o `currentColor` cambiado por
//! `foreground` (`#fafafa`, tema escuro).

use std::sync::{Arc, LazyLock};

use gpui_kit::*;

use crate::components::ui::icon::icon_path;
use crate::utils::session::image_from_bytes;

static AWS: LazyLock<Arc<Image>> = LazyLock::new(|| {
    image_from_bytes(include_bytes!("../../../assets/vault-provider-icons/aws.svg").to_vec()).expect("svg")
});
static DOPPLER: LazyLock<Arc<Image>> = LazyLock::new(|| {
    image_from_bytes(include_bytes!("../../../assets/vault-provider-icons/doppler.svg").to_vec()).expect("svg")
});
static AZURE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    image_from_bytes(include_bytes!("../../../assets/vault-provider-icons/azure.svg").to_vec()).expect("svg")
});

/// `vaultProviderIcons[providerType]` co tamaño `size` (`size-7`, `size-4`...).
pub fn vault_provider_icon(provider_type: &str, size: Pixels) -> AnyElement {
    let image = match provider_type {
        "aws" | "aws-parameter-store" => Some(AWS.clone()),
        "doppler" => Some(DOPPLER.clone()),
        "azure" => Some(AZURE.clone()),
        _ => None,
    };
    if let Some(image) = image {
        return img(image)
            .size(size)
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
            .into_any_element();
    }
    let path = match provider_type {
        "infisical" => "vault-provider-icons/infisical.svg",
        "scaleway" => "vault-provider-icons/scaleway.svg",
        "phase" => "vault-provider-icons/phase.svg",
        _ => "vault-provider-icons/hashicorp.svg",
    };
    icon_path(path).size(size).flex_shrink_0().into_any_element()
}
