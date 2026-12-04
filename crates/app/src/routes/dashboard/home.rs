//! `/dashboard/home` · `apps/dokploy/src/routes/dashboard/home.tsx`
//!
//! Pendente: o asistente de onboarding (`OnboardingWizard` / `CloudOnboarding`),
//! que Dokploy só mostra en instancias novas (`project.onboardingStatus`).

use gpui_kit::*;

use crate::components::dashboard::home::show_home::ShowHome;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(ShowHome::new).into()
}
