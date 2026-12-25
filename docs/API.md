# API surface

## 0.1.1 endpoints

The current service is intentionally limited to diagnostics.

| Method | Route | Response |
|---|---|---|
| GET | `/healthz` | Plain text `ok` |
| GET | `/v1/status` | Service name, version and preview state |

Default bind address: `127.0.0.1:8080`. Override with `CLOUD_BIND_ADDR`.

## Future API namespaces

The following are design namespaces only; they are not implemented in 0.1.1.

- `/v1/auth` — device enrollment and session lifecycle
- `/v1/objects` — metadata and object lookup
- `/v1/transfers` — resumable transfer sessions
- `/v1/devices` — registered clients and revocation
- `/v1/shares` — scoped sharing permissions
- `/v1/events` — incremental change journal

## Compatibility

All future wire types must be versioned under `/v1`. Breaking changes require a new namespace or explicit migration path. Object identifiers are opaque strings; clients must not derive storage paths from them.
