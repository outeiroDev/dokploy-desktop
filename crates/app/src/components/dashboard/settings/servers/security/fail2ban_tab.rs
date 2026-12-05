use gpui_kit::*;
pub struct Fail2banTab;
impl Fail2banTab { pub fn new(_: String, _: bool, _: &mut Window, _: &mut Context<Self>) -> Self { Self } }
impl Render for Fail2banTab { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div() } }
