# API surface

## 0.3.0 service endpoints

The standalone Axum service remains a diagnostics shell. The SQLite catalog is currently accessed by the desktop process directly; it is not exposed over HTTP.

| Method | Route | Response |
|---|---|---|
| GET | `/healthz` | Plain text `ok` |
| GET | `/v1/status` | Service name, application version and preview state |

Default bind address: `127.0.0.1:8080`. Override with `CLOUD_BIND_ADDR`.

Do not bind the diagnostics service to a public interface. It does not implement authentication, authorization or remote file access.

## Planned sync namespaces

The following are design targets only:

- `/v1/auth` — account session and device enrollment
- `/v1/objects` — immutable object metadata and manifest lookup
- `/v1/transfers` — resumable and idempotent transfer sessions
- `/v1/devices` — device registration, cursors and revocation
- `/v1/shares` — scoped sharing permissions
- `/v1/events` — incremental change journal

## Compatibility

All future wire types must be versioned under `/v1`. Breaking changes require a new namespace or explicit migration path. Object identifiers are opaque strings; clients must not derive storage paths from them.
