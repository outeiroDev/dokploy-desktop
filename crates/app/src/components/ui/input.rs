//! ≈ `components/ui/input.tsx`: `Input` de gpui-kit coas medidas de Dokploy
//! (`h-10 rounded-lg border-input bg-input/30 px-3 text-sm`).

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;

use crate::globals::{color, radius};

/// Estado dun campo de texto co placeholder dado.
pub fn state(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

/// `<Input className="max-w-xs">`
pub fn input(state: &Entity<InputState>, max_w: Pixels) -> Input {
    Input::new(state)
        .h_10()
        .max_w(max_w)
        .rounded(radius::lg())
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .text_sm()
}
