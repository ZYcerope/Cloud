# API surface

## 0.1.3 diagnostics service

The standalone Axum service remains a diagnostics shell. The SQLite catalog and local journal are accessed by the desktop process directly; they are not exposed over HTTP.

| Method | Route | Response |
|---|---|---|
| GET | `/healthz` | Plain text `ok` |
| GET | `/v1/status` | Service name, application version and preview state |

Default bind address: `127.0.0.1:8080`. Override with `CLOUD_BIND_ADDR`.

Do not bind the diagnostics service to a public interface. It has no authentication, authorization or remote file API.

## Shared wire models

The `cloud-protocol` crate now defines serializable models for:
- account and device records (without credentials);
- platform identifiers and device revocation timestamps;
- immutable object manifests and encrypted chunk descriptors;
- file revision ancestry and conflict copies;
- opaque incremental change cursors;
- share permission, expiry, revocation and download limits.

These are protocol types only. They do not imply the corresponding service endpoints or database implementation exists.

## Planned authenticated sync namespaces

- `/v1/oidc` — provider discovery and authorization callback completion
- `/v1/accounts/me` — account profile and settings
- `/v1/devices` — enrollment, listing, last-seen and revocation
- `/v1/objects` — immutable manifests and object metadata
- `/v1/transfers` — resumable upload/download sessions and missing chunk ranges
- `/v1/changes` — incremental cursor feed and acknowledgements
- `/v1/items/{id}/versions` — version history and restore-as-new-revision
- `/v1/shares` — scoped access links and permission management

All endpoints require server-side authentication and per-object authorization. Share links must not expose raw object-storage paths or encryption keys. Wire routes are design targets, not implemented API routes in 0.1.3.

## Compatibility

All future wire types must be versioned under `/v1`. Breaking changes require a new namespace or explicit migration path. Object IDs and cursors are opaque; clients must not derive storage paths from them.
