use gpui_kit::*;
pub struct SshTab;
impl SshTab { pub fn new(_: String, _: bool, _: &mut Window, _: &mut Context<Self>) -> Self { Self } }
impl Render for SshTab { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div() } }
