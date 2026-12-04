//! ≈ `components/ui/separator.tsx`: `shrink-0 bg-border`.

use gpui_kit::*;

use crate::globals::color;

/// `orientation="vertical"`: `w-px self-stretch`.
pub fn vertical() -> Div {
    div().flex_shrink_0().w_px().bg(color::border())
}

