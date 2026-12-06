//! ≈ `components/shared/skipped-domains-toast.ts`

use gpui_kit::App;

use crate::components::ui::sonner;

/// `warnSkippedDomains(skippedDomains)`
pub fn warn_skipped_domains(skipped_domains: &[String], cx: &mut App) {
    if skipped_domains.is_empty() {
        return;
    }
    sonner::warning(
        "Some template domains were not created",
        Some("Your role does not allow them. Add a domain from the allowed list in the Domains tab.".into()),
        cx,
    );
}
