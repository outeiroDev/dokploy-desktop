//! Assets da app: os nosos (`crates/app/assets/`) teñen prioridade sobre os de `gpui-kit`.
//!
//! `assets/icons/` leva as iconas que usa a UI tal como están en `lucide-react@0.469.0`,
//! a versión fixada en Dokploy. `gpui-kit` trae Lucide 1.43, onde varias cambiaron
//! de debuxo (tags, git-branch, house, clock, users...). Os ficheiros chámanse como
//! no catálogo de `gpui-kit` para que `IconName` os resolva (`circle-help` →
//! `circle-question-mark.svg`). `trash-2` sérvese con `icon::trash_2()`.
//!
//! Para engadir unha icona: copiar `icons/<nome>.svg` de `lucide-static@0.469.0`.

use std::borrow::Cow;

use gpui_kit::assets::AllAssets;
use gpui_kit::*;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
#[include = "vault-provider-icons/*.svg"]
struct Own;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Own::get(path) {
            Some(file) => Ok(Some(file.data)),
            None => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = AllAssets.list(path)?;
        all.extend(Own::iter().filter(|p| p.starts_with(path)).map(|p| p.to_string().into()));
        all.sort();
        all.dedup();
        Ok(all)
    }
}
