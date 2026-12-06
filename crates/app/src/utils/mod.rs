//! ≈ `apps/dokploy/src/utils`

pub mod api;
pub mod bundled_icons;
pub mod date;
pub mod dev_script;
pub mod password;
pub mod remote_image;
pub mod schema;
pub mod session;
pub mod slug;
pub mod storage;

pub type Callback = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;
