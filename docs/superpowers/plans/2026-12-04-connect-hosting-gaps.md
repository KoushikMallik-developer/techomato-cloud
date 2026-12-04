# Connect Hosting Gaps Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkboxes.

**Goal:** Safe deploys, custom ports and build variables in Techomato Cloud.
**Architecture:** Core writes one Traefik file-provider route per app and rewrites it after the new containers answer.
**Tech Stack:** Rust (Axum, Tokio), React + Fluent UI, Docker, Traefik v3.
**Spec:** docs/superpowers/specs/2026-12-04-connect-hosting-gaps-design.md

## Global Constraints
- A failed deploy leaves the old version serving. Old containers get up to 30 s to stop.
- Existing apps move to the new routing on their next deploy.
- No new dependencies. No push, tag or release. Commit only when the owner asks.

## Review Focus
1. App named like a balancer ("lb-api"): route ids and files must not collide (app ids are `app-{name}`). Task 1.
2. Request graphs across old (`name@docker`) and new (`app-name@file`) services. Task 1.
3. Second replica slow or broken: no switch until every replica answers. Task 2.
4. Build variable values must not appear in deploy logs, and names the docker CLI reads are refused. Task 3.
5. Custom port duplicating 80/443, port 0, bad protocol: refused. Task 4.

### Task 1: File-provider routes (`core/src/apps.rs`, `core/src/lb.rs`)
Produces: `route_config(a: &App, containers: &[String]) -> Value`, `write_route(a, containers) -> io::Result<()>`,
`remove_route(name)`; file `{DYNAMIC_DIR}/app-{name}.yaml`, written via temp file + rename.
- [ ] Test: HTTPS app gets `app-web`, `app-web-tls` (certResolver `le`), `tc-https@docker` redirect, one server
  `http://<container>:<port>` per container, healthCheck when `health_path` set; no domains means `x.localhost`.
- [ ] Test: `parse_metrics` adds `app-web@file` and `web@docker` into `web`; `lb-api@file` stays `lb-api`.
- [ ] Run `cargo test` (fails), implement, drop `traefik.*` labels (keep `techomato.app`), run (passes).

### Task 2: Switch then drain (`core/src/apps.rs`)
Produces: `ready(ip, port, health_path, secs) -> bool` (TCP connect; with a path, HTTP status 200-399).
- [ ] Test `ready` against a local listener answering 200, 503, and nothing.
- [ ] Deploy: every replica ready (90 s), then write route, wait 5 s, `docker stop -t 30` old containers
  (apps and workers) and remove them. Missing container IP is a failure. App delete removes the route.

### Task 3: Build variables (`apps.rs`, `runtimes.rs`, `cmd.rs`, `report.rs`, `desktop/src/pages/Apps.tsx`)
Produces: `App.build_env: BTreeMap<String,String>`.
- [ ] Test: generated Dockerfiles carry `ARG KEY` after the building `FROM` (static and multi-stage included), never values.
- [ ] Test: `validate` refuses bad names and names `cmd::cli_reads` knows.
- [ ] Pass `--build-arg KEY` (Buildpacks `--env KEY`) with the value in the child environment.
- [ ] Mask like `env` in listings, viewer reads and alert emails. UI field with a "visible in the built app" hint.

### Task 4: Custom ports (`network.rs`, `store.rs`, `main.rs`, `desktop/src/pages/Network.tsx`)
Produces: `CustomPort { port: u16, proto: String, note: String }`, `Data.custom_ports`,
`GET/POST /api/custom-ports`, `DELETE /api/custom-ports/{proto}/{port}`.
- [ ] Test: validation refuses port 0, 80/443 TCP, 8082, proto other than `tcp`/`udp`.
- [ ] Add opens `ufw allow` + `ufw route allow`; delete closes both and the UPnP mapping; `wanted_ports` includes them.
- [ ] Admin-only like the firewall routes. Outside test reports UDP as not checkable.

### Task 5: Docs and verification (`desktop/src/docs.ts`, `README.md`)
- [ ] Document the three features. Run `cargo test`, Linux `cargo check`, `npm run build`, `npm run lint`.
- [ ] Real deploy against local Docker: redeploy under steady requests, count failures.
