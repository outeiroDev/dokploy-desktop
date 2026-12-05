//! Datos comúns que en Dokploy saen de `useQuery` repartidos polo layout
//! (`user.get`, `user.getPermissions`, `settings.isCloud`, `organization.active`...).
//! Aquí cárganse unha vez e calquera vista pode observalos.

use std::sync::Arc;

use dokploy_api::routers::{organization, proprietary::license_key, settings, user};
use dokploy_api::schema::{Member, Organization, Permissions, UpdateData};
use gpui_kit::*;

use crate::utils::api;

#[derive(Default)]
pub struct Session {
    /// `api.user.get`
    pub auth: Option<Member>,
    /// `api.user.getPermissions`
    pub permissions: Permissions,
    /// `api.settings.isCloud`
    pub is_cloud: bool,
    /// `api.settings.getDokployVersion`
    pub version: Option<String>,
    /// `api.organization.active`
    pub organization: Option<Organization>,
    /// Logo da organización xa descargado.
    pub logo: Option<Arc<Image>>,
    /// `api.licenseKey.haveValidLicenseKey`
    pub have_valid_license: bool,
    /// `api.user.getInvitations` (+ ownership transfer, aínda non portado)
    pub pending_invitations: usize,
    /// `api.settings.getUpdateData`
    pub update: UpdateData,
    /// `organization.active` aínda cargando (o selector mostra un spinner).
    pub loading_organization: bool,
}

struct GlobalSession(Entity<Session>);

impl Global for GlobalSession {}

pub fn init(cx: &mut App) {
    let session = cx.new(|cx| {
        load(cx);
        Session {
            loading_organization: true,
            ..Default::default()
        }
    });
    cx.set_global(GlobalSession(session));
}

pub fn session(cx: &App) -> Entity<Session> {
    cx.global::<GlobalSession>().0.clone()
}

/// Volve cargar a sesión (`utils.user.get.invalidate()`), p.ex. despois de editar o perfil.
pub fn reload(cx: &mut App) {
    session(cx).update(cx, |_, cx| load(cx));
}

/// Lanza unha query e garda o resultado coa función `apply`.
fn fetch<T, Fut>(
    cx: &mut Context<Session>,
    request: impl FnOnce(Arc<dokploy_api::Client>) -> Fut + 'static,
    apply: impl FnOnce(&mut Session, T, &mut Context<Session>) + 'static,
) where
    T: Send + 'static,
    Fut: Future<Output = dokploy_api::Result<T>> + Send + 'static,
{
    let request = api::call(cx, request);
    cx.spawn(async move |this, cx| match request.await {
        Ok(value) => {
            this.update(cx, |this, cx| {
                apply(this, value, cx);
                cx.notify();
            })
            .ok();
        }
        Err(err) => eprintln!("dokploy-desk: {err:#}"),
    })
    .detach();
}

fn load(cx: &mut Context<Session>) {
    fetch(cx, |c| async move { user::get(&c).await }, |s, v, _| s.auth = Some(v));
    fetch(cx, |c| async move { user::get_permissions(&c).await }, |s, v, _| s.permissions = v);
    fetch(cx, |c| async move { settings::is_cloud(&c).await }, |s, v, _| s.is_cloud = v);
    fetch(cx, |c| async move { settings::get_dokploy_version(&c).await }, |s, v, _| {
        s.version = Some(v)
    });
    fetch(cx, |c| async move { license_key::have_valid_license_key(&c).await }, |s, v, _| {
        s.have_valid_license = v
    });
    fetch(cx, |c| async move { user::get_invitations(&c).await }, |s, v, _| {
        s.pending_invitations = v.len()
    });
    fetch(cx, |c| async move { settings::get_update_data(&c).await }, |s, v, _| s.update = v);
    fetch(cx, |c| async move { organization::active(&c).await }, |s, org, cx| {
        s.loading_organization = false;
        if let Some(url) = org.as_ref().and_then(|o| o.logo.clone()).filter(|u| !u.is_empty()) {
            fetch(cx, move |c| async move { c.fetch_bytes(&url).await }, |s, bytes, _| {
                s.logo = image_from_bytes(bytes);
            });
        }
        s.organization = org;
    });
}

/// Detecta o formato polos primeiros bytes (o logo pode ser png, svg, jpg...).
pub fn image_from_bytes(bytes: Vec<u8>) -> Option<Arc<Image>> {
    let format = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xFF, 0xD8, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', ..] => ImageFormat::Gif,
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => ImageFormat::Webp,
        b if b.trim_ascii_start().starts_with(b"<") => ImageFormat::Svg,
        _ => return None,
    };
    Some(Arc::new(Image::from_bytes(format, bytes)))
}
