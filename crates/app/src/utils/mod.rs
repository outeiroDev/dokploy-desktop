//! ≈ `apps/dokploy/src/utils`

pub mod api;
pub mod date;
pub mod remote_image;
pub mod session;
pub mod storage;

pub type Callback = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;
