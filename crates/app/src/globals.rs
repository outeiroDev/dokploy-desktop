//! ≈ `apps/dokploy/src/globals.css`: tema escuro de Dokploy.
//!
//! Os valores son os do bloco `.dark` en `oklch` do final de `globals.css`, que é o que
//! gaña en cascada (o bloco HSL de `@layer base` queda sobrescrito). Comprobados
//! contra unha captura do panel: fondo `#0a0a0a`, sidebar `#171717`, activo `#2e2e2e`.
//!
//! Escala de Tailwind: GPUI usa a mesma (`p_4` = 1rem = 16px, `text_sm` = 14px...),
//! así que as clases portan tal cal. Só os radios cambian: `--radius: 0.625rem`.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

/// Fonte de `--font-sans` (Inter Variable).
pub const FONT_SANS: &str = "Inter";

/// `--radius-*` (Tailwind v4 inline: sm = r·0.6, md = r·0.8, lg = r, xl = r·1.4).
pub mod radius {
    use gpui_kit::{Pixels, px};
    pub fn sm() -> Pixels {
        px(6.)
    }
    pub fn md() -> Pixels {
        px(8.)
    }
    pub fn lg() -> Pixels {
        px(10.)
    }
    pub fn xl() -> Pixels {
        px(14.)
    }
}

/// Variables de cor do tema escuro.
pub mod color {
    use gpui_kit::{Hsla, hsla, rgb};

    fn white(alpha: f32) -> Hsla {
        hsla(0., 0., 1., alpha)
    }

    /// `oklch(0.145 0 0)`
    pub fn background() -> Hsla {
        rgb(0x0a0a0a).into()
    }
    /// `oklch(0.985 0 0)`
    pub fn foreground() -> Hsla {
        rgb(0xfafafa).into()
    }
    /// `oklch(0.205 0 0)`
    pub fn card() -> Hsla {
        rgb(0x171717).into()
    }
    /// `oklch(0.922 0 0)`
    pub fn primary() -> Hsla {
        rgb(0xe5e5e5).into()
    }
    /// `oklch(0.205 0 0)`
    pub fn primary_foreground() -> Hsla {
        rgb(0x171717).into()
    }
    /// `oklch(0.269 0 0)` (= muted = accent)
    pub fn secondary() -> Hsla {
        rgb(0x262626).into()
    }
    /// `color-mix(in oklch, var(--secondary), var(--foreground) 5%)`
    pub fn secondary_hover() -> Hsla {
        rgb(0x2f2f2f).into()
    }
    pub fn muted() -> Hsla {
        secondary()
    }
    /// `oklch(0.708 0 0)`
    pub fn muted_foreground() -> Hsla {
        rgb(0xa1a1a1).into()
    }
    /// `oklch(0.704 0.191 22.216)`
    pub fn destructive() -> Hsla {
        rgb(0xff6467).into()
    }
    /// `oklch(1 0 0 / 10%)`
    pub fn border() -> Hsla {
        white(0.10)
    }
    /// `oklch(1 0 0 / 15%)`
    pub fn input() -> Hsla {
        white(0.15)
    }
    /// `oklch(0.556 0 0)`
    pub fn ring() -> Hsla {
        rgb(0x737373).into()
    }
    /// `oklch(0.205 0 0)`
    pub fn sidebar() -> Hsla {
        rgb(0x171717).into()
    }
    pub fn sidebar_foreground() -> Hsla {
        foreground()
    }
    /// `oklch(0.269 0 0)`
    pub fn sidebar_accent() -> Hsla {
        rgb(0x262626).into()
    }
    pub fn sidebar_border() -> Hsla {
        border()
    }
    /// `oklch(0.488 0.243 264.376)`
    pub fn sidebar_primary() -> Hsla {
        rgb(0x1447e6).into()
    }

    /// Cores de Tailwind v4 usadas directamente nas clases.
    pub fn emerald_400() -> Hsla {
        rgb(0x00d492).into()
    }
    pub fn emerald_500() -> Hsla {
        rgb(0x00bc7d).into()
    }
    pub fn amber_500() -> Hsla {
        rgb(0xfe9a00).into()
    }
    pub fn red_500() -> Hsla {
        rgb(0xfb2c36).into()
    }
    pub fn blue_500() -> Hsla {
        rgb(0x2b7fff).into()
    }
    pub fn yellow_500() -> Hsla {
        rgb(0xf0b100).into()
    }
    pub fn orange_500() -> Hsla {
        rgb(0xff6900).into()
    }
    pub fn green_500() -> Hsla {
        rgb(0x00c950).into()
    }
    /// Fondos e textos de `AlertBlock` en escuro (`*-950` / `*-400`).
    pub fn orange_950() -> Hsla {
        rgb(0x441306).into()
    }
    pub fn orange_400() -> Hsla {
        rgb(0xff8904).into()
    }
    pub fn red_950() -> Hsla {
        rgb(0x460809).into()
    }
    pub fn red_400() -> Hsla {
        rgb(0xff6467).into()
    }
    pub fn blue_950() -> Hsla {
        rgb(0x162456).into()
    }
    pub fn blue_400() -> Hsla {
        rgb(0x51a2ff).into()
    }
    pub fn green_950() -> Hsla {
        rgb(0x032e15).into()
    }
    pub fn green_400() -> Hsla {
        rgb(0x05df72).into()
    }

    /// `--chart-N` do bloco `.dark` HSL (o bloco `oklch` non as redefine).
    pub fn chart_1() -> Hsla {
        hsla(220. / 360., 0.70, 0.50, 1.)
    }
    pub fn chart_2() -> Hsla {
        hsla(340. / 360., 0.75, 0.55, 1.)
    }
    pub fn chart_3() -> Hsla {
        hsla(30. / 360., 0.80, 0.55, 1.)
    }
    pub fn chart_4() -> Hsla {
        hsla(280. / 360., 0.65, 0.60, 1.)
    }
    pub fn chart_5() -> Hsla {
        hsla(160. / 360., 0.60, 0.45, 1.)
    }

    /// `color/<alpha>` de Tailwind.
    pub fn alpha(color: Hsla, alpha: f32) -> Hsla {
        color.opacity(alpha)
    }
}

/// Aplica o tema escuro de Dokploy aos compoñentes de `gpui-kit`.
pub fn init(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = FONT_SANS.into();
    theme.font_size = px(16.);
    // Botóns e inputs de Dokploy usan `rounded-lg`.
    theme.radius = radius::lg();
    theme.radius_lg = radius::lg();

    let c = &mut theme.colors;
    c.background = color::background();
    c.foreground = color::foreground();
    c.border = color::border();
    c.input = color::input();
    c.ring = color::ring();
    c.primary = color::primary();
    c.primary_foreground = color::primary_foreground();
    c.secondary = color::secondary();
    c.secondary_hover = color::secondary_hover();
    c.secondary_foreground = color::foreground();
    c.muted = color::muted();
    c.muted_foreground = color::muted_foreground();
    c.accent = color::secondary();
    c.accent_foreground = color::foreground();
    c.popover = color::card();
    c.popover_foreground = color::foreground();
    c.danger = color::destructive();
    c.sidebar = color::sidebar();
    c.sidebar_foreground = color::sidebar_foreground();
    c.sidebar_accent = color::sidebar_accent();
    c.sidebar_accent_foreground = color::foreground();
    c.sidebar_border = color::sidebar_border();
    c.sidebar_primary = color::sidebar_primary();
    // `components/ui/chart.tsx`: grid `stroke-border/50`, ticks `fill-muted-foreground`.
    c.chart_1 = color::chart_1();
    c.chart_2 = color::chart_2();
    c.chart_3 = color::chart_3();
    c.chart_4 = color::chart_4();
    c.chart_5 = color::chart_5();
    c.chart_grid = color::alpha(color::border(), 0.5);
}
