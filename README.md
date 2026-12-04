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

## Estado

Están todas as rutas do dashboard. As que aínda non están portadas mostran un
`Placeholder` coas carpetas de Dokploy de onde sacalas e un botón "Abrir na web".

| Portado (comprobado contra unha instancia real)                       | Pendente                                              |
| --------------------------------------------------------------------- | ----------------------------------------------------- |
| Layout: tema escuro, sidebar co `MENU`/`isEnabled`, cabeceira, hora   | Popovers de organización, invitacións e conta          |
| Home                                                                   | Diálogo de actualización, onboarding                   |
| Projects: filtros, etiquetas, orde, crear/editar/borrar, env do proxecto | Import/Export de proxectos, `HandleTag`, `VaultImport` |
| Overview (services, backups, domains, deployments + cola)             | Páxina de ambiente e de servizos (`AdvanceBreadcrumb`) |
| Monitoring (gratuíto), Requests, Docker (8 pestanas)                  | Logs/terminal de contedores por WebSocket              |
| Schedules, Sandboxes, Traefik File System                             | Settings                                               |

Débeda técnica: `components/dashboard/docker/ui/` e `components/compat_sst/` son
primitivas feitas en paralelo con nomes iguais ás de `components/ui`; hai que unificalas.

Fóra de alcance: as rutas de auth (`/register`, `/invitation`, `/reset-password`…)
e `/swagger`, porque a app autentícase con API key.
