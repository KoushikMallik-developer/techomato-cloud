# Techomato Cloud: hosting gaps for Techomato Connect

## Intent
Techomato Connect (internal chat and calls, up to 1,000 users) will be self-hosted on Techomato Cloud.
Fix the gaps that hurt its deploys and calls.

## Goals
1. A new app version gets traffic only after it answers (on the health check path, if set).
2. Old app and worker containers stop gracefully (up to 30 s) after traffic has moved.
3. Custom ports (single port, TCP or UDP) can be added under Network: opened in the firewall and forwarded by UPnP.
5. Per-app build variables, separate from runtime variables, for every build type.

## Non-goals
DNS-based certificates, per-app volumes, release commands, clustering, port ranges, UDP reachability testing.

## Constraints
A failed deploy leaves the old version serving. Existing apps move to the new routing on their next deploy.
No push, tag or release without approval.

## Approaches for goal 1
- A (chosen): Core writes Traefik's file-provider route for each app and switches it after the new version
  answers. Works with any image; bigger change.
- B: Docker health checks, so Traefik skips unready containers. Smaller, but needs a command inside the
  image and replaces the image's own check.

## How
- Request and error graphs read the new service names.
- Build variables: ARG lines in generated Dockerfiles, --build-arg for the user's Dockerfile (which must
  declare them), --env for Buildpacks. The UI warns that build values can end up in the image or website.

## Left to the builder
File layout, UI wording, tests.
