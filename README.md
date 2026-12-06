# dokploy-desk

Cliente desktop de [Dokploy](https://github.com/Dokploy/dokploy) feito con GPUI (`gpui-kit`).
Só fala coa API de Dokploy (`x-api-key`): non depende de swarm, SSH nin de expoñer o panel.

```sh
DOKPLOY_URL=https://dokploy.example.com DOKPLOY_API_KEY=... nix develop -c cargo run
# deep link a calquera ruta de Dokploy:
nix develop -c cargo run -- /dashboard/settings/ssh-keys
```

## Estrutura: a mesma que Dokploy

O código segue a árbore do repo de Dokploy para que portar unha pantalla sexa
abrir o ficheiro co mesmo nome nos dous lados.

| dokploy-desk                                  | Dokploy                                             |
| --------------------------------------------- | --------------------------------------------------- |
| `crates/app/src/router.rs`                    | `apps/dokploy/src/routeTree.gen.ts`, `router.tsx`   |
| `crates/app/src/routes/**`                    | `apps/dokploy/src/routes/**`                        |
| `crates/app/src/components/layouts/side.rs`   | `apps/dokploy/src/components/layouts/side.tsx`      |
| `crates/app/src/components/dashboard/<x>/`    | `apps/dokploy/src/components/dashboard/<x>/`        |
| `crates/app/src/components/shared/`           | `apps/dokploy/src/components/shared/`               |
| `crates/app/src/components/ui/`               | `apps/dokploy/src/components/ui/` (shadcn)          |
| `crates/app/src/globals.rs`                   | `apps/dokploy/src/globals.css` (tema escuro)        |
| `crates/app/src/utils/api.rs`                 | `apps/dokploy/src/utils/api.ts`                     |
| `crates/api/src/routers/<x>.rs`               | `apps/dokploy/server/api/routers/<x>.ts`            |
| `crates/api/src/schema/<x>.rs`                | `packages/server/src/db/schema/<x>.ts`              |

Regras de nomes:

- `kebab-case.tsx` → `snake_case.rs` (`ssh-keys.tsx` → `ssh_keys.rs`).
- `index.tsx` → `index.rs`; os directorios `$param` colapsan e os parámetros
  van nos campos de `Route` e como argumentos de `page(...)`.
- Procedure tRPC → función libre: `api.project.all` → `routers::project::all(&client)`.
- `Route::path()` devolve a mesma URL que Dokploy (hai un test de ida e volta).
- Iconas: as de `crates/app/assets/icons/` son de `lucide-static@0.469.0` (a versión
  de `lucide-react` en Dokploy) e teñen prioridade sobre as de `gpui-kit` (Lucide 1.43).
  Para unha icona nova, copiala desa versión.

## Primitivas canónicas

Ao portar quedaron varias versións dalgunhas pezas. En código novo usa estas:

| Peza                      | Usa                                                                        |
| ------------------------- | -------------------------------------------------------------------------- |
| Formulario                | `components/ui/form.rs` (`item`, `label`, `description`, `message`, `field`; inputs: `input`, `input_state`, `value`, `set_value`, `copy_input`, `password_input`) |
| Select nun formulario     | `components/dashboard/shared/form_select.rs` (`FormSelect`, a todo o ancho e por riba dos diálogos) |
| Mutation con toast        | `utils::api::mutate` (+ `OnError`, `error_message`)                     |
| Select                    | `components/ui/select.rs` (`Select` con estado ou `select(...)` sen estado, fóra de diálogos); dentro dun diálogo `components/dashboard/shared/select_field.rs` |
| Combobox (select con busca) | `components/dashboard/shared/combobox.rs`                                |
| Táboa                     | `components/ui/table.rs` (`Column`; `TableState`, `sortable_header`, `data_row` e `pagination` para orde e paxinación) |
| Card                      | `components/ui/card.rs`                                                    |
| Confirmación              | `components/shared/dialog_action.rs` (`confirm`, `confirm_destructive`)     |
| Toast                     | `components/ui/sonner.rs` (`sonner::success`, `error`, `warning`, `info`)   |
| Carga de datos (query)    | `utils::api::call` + `utils::api::Remote<T>`; a páxina dun servizo comparte `application_query` / `compose_query` |
| Diálogo                   | `window.open_dialog` de `gpui-kit` + `components/ui/dialog.rs` (`header`)   |
| Logs dunha subscription   | `components/shared/drawer_logs.rs` (`DrawerLogs`, `subscribe`, `open`)     |
| Chamada á API             | sempre unha función de `crates/api/src/routers/<x>.rs`, nunca `client.query` dende a app |

## Estado

Están portadas todas as rutas do dashboard, Settings incluído (xa non hai `Placeholder`).

| Portado                                                                | Pendente                                              |
| --------------------------------------------------------------------- | ----------------------------------------------------- |
| Layout: tema escuro, sidebar co `MENU`/`isEnabled`, cabeceira, hora   | Popovers de organización, invitacións e conta          |
| Home                                                                   | Onboarding                                             |
| Projects: filtros, etiquetas, orde, crear/editar/borrar, env do proxecto, Import/Export, `HandleTag` | `VaultImport`                  |
| Overview (services, backups, domains, deployments + cola)             |                                                       |
| Páxinas de ambiente e de servizos (aplicación, compose, bases de datos) |                                                       |
| Monitoring (gratuíto e de pago), Requests, Docker (8 pestanas)        |                                                       |
| Schedules, Sandboxes, Traefik File System, Networks                   |                                                       |
| Terminais de contedor e de servidor                                    |                                                       |
| Settings: Web Server, Remote Servers, SSH Keys, Git, Registry, S3 Destinations, Notifications, Profile, Users, Sessions, Deployments, Tags, Certificates, Secrets, License, AI, Logs & Metrics, DNS, Audit Logs, SSO, Whitelabeling, Billing/Invoices/Cloud Servers, Custom Roles |  |

Só na web (a app abre Dokploy no navegador):

- Passkeys, 2FA, OAuth dos provedores Git, rexistrar/editar provedores SSO e xerar o
  token SCIM: better-auth precisa unha sesión con cookie do navegador, non a API key.
- Subscribirse a un plan novo de Stripe: precisa Stripe.js.

As accións de `certificate-conflicts` están agochadas: Dokploy v0.31.8 non ten eses procedementos.

Fóra de alcance: as rutas de auth (`/register`, `/invitation`, `/reset-password`…)
e `/swagger`, porque a app autentícase con API key.
