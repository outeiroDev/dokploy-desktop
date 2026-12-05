use gpui_kit::*;
pub struct ActivityTab;
impl ActivityTab { pub fn new(_: String, _: bool, _: &mut Window, _: &mut Context<Self>) -> Self { Self } }
impl Render for ActivityTab { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div() } }
