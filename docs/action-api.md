# BongoCat Action API

[中文文档](action-api.zh-CN.md) | English

BongoCat exposes a small local HTTP JSON API that lets an authorized third-party application control visual cat actions: waving, looking toward a direction, pressing a paw, typing with a paw, and resetting the active override.

The API only controls visual cat actions. It does not execute shell commands, open files, modify settings, or provide access to the user's keyboard input.

## Base URL

```text
http://127.0.0.1:47831
```

- Listen address: `127.0.0.1` only (loopback).
- API version: `1.0`.
- Endpoint and port are fixed for this API version.
- The API is available on Windows, macOS, and Linux.
- The service is enabled by default, but no third-party application is authorized until the user approves it.

## Security Model

- Every application must be explicitly approved by the user in **Settings → System → Third-Party Action API**. Application names are self-reported, so only approve apps you recognize and trust.
- `POST /v1/authorize` never approves an application automatically. The request stays pending until the user clicks **Allow** or **Deny**, or until the 120-second timeout expires.
- Only one authorization request can be pending at a time.
- After approval, the application receives a 256-bit random Bearer token. The token is returned once and is not stored in plaintext.
- BongoCat stores only the BLAKE3 hash of the token and the display name shown in Settings. These records live in the normal `settings.json` file (or the application directory in Portable Mode).
- Approved applications can be revoked at any time from Settings. Subsequent requests using the revoked token return `401`.
- Requests are accepted only on loopback. If a `Host` header is present, it must be `127.0.0.1:47831` or `localhost:47831`.
- `POST` requests must use `Content-Type: application/json`. Cross-origin browser CORS is intentionally not enabled.
- Actions are temporary overrides. `duration_ms` is limited to 50–60000 ms, and `reset` clears the current override immediately.

## Quick Start

### 1. Request authorization

The application sends its display name to `POST /v1/authorize` and waits for the user to approve it. The HTTP request remains open for up to 120 seconds.

```bash
curl -sS -X POST http://127.0.0.1:47831/v1/authorize \
  -H "Content-Type: application/json" \
  -d '{"app":"My Stream Tool"}'
```

While this request is waiting, BongoCat opens **Settings → System** and shows a **Pending Authorization Request** card. Click **Allow**.

Example response:

```json
{
  "ok": true,
  "authorized": true,
  "app": "My Stream Tool",
  "token_type": "Bearer",
  "token": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
}
```

Store the token securely. It is returned only once. Requesting authorization again with the same application name and approving it rotates the token and invalidates the previous token for that name.

### 2. Send an action

Include the token in the `Authorization` header and send JSON to `POST /v1/action`.

```bash
curl -sS -X POST http://127.0.0.1:47831/v1/action \
  -H "Authorization: Bearer $BONGO_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"action":"wave","duration_ms":1200}'
```

Example response:

```json
{
  "ok": true,
  "client": "My Stream Tool",
  "action": "wave",
  "duration_ms": 1200
}
```

### PowerShell example

```powershell
$Base = "http://127.0.0.1:47831"

# Approve the request in BongoCat while this call is waiting.
$auth = Invoke-RestMethod -Method Post -Uri "$Base/v1/authorize" `
  -ContentType "application/json" `
  -Body (@{ app = "My Stream Tool" } | ConvertTo-Json) `
  -TimeoutSec 130

$Headers = @{ Authorization = "Bearer $($auth.token)" }
Invoke-RestMethod -Method Post -Uri "$Base/v1/action" -Headers $Headers `
  -ContentType "application/json" `
  -Body (@{ action = "typing"; side = "right"; pressed = $true; duration_ms = 600 } | ConvertTo-Json)
```

### Python example (standard library)

```python
import json
import urllib.request

BASE = "http://127.0.0.1:47831"


def post(path, payload, token=None, timeout=10):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    request = urllib.request.Request(
        f"{BASE}{path}",
        data=json.dumps(payload).encode("utf-8"),
        headers=headers,
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=timeout) as response:
        return json.load(response)


# Wait up to 130 seconds for the user to approve this request in BongoCat.
auth = post("/v1/authorize", {"app": "My Python Tool"}, timeout=130)
token = auth["token"]

post("/v1/action", {"action": "look", "x": 0.4, "y": -0.2}, token=token)
post("/v1/action", {"action": "reset"}, token=token)
```

## Endpoints

| Method | Path | Authentication | Purpose |
|---|---|---|---|
| `GET` | `/v1/info` | None | API status, version, base URL, and supported actions |
| `GET` | `/v1/actions` | None | Machine-readable action reference |
| `POST` | `/v1/authorize` | None; user approval required | Ask the user to approve the application and obtain a token |
| `POST` | `/v1/action` | `Authorization: Bearer <token>` | Apply a temporary cat action override |

`GET /v1/info` and `GET /v1/actions` do not return secrets or allow actions. When the API is disabled in Settings, `POST` endpoints return `503`.

### `POST /v1/authorize`

Request:

```json
{
  "app": "My Stream Tool"
}
```

- `app` is required and is shown to the user in the approval card. Control characters are removed and the name is limited to 80 characters.
- The request blocks until the user chooses **Allow** or **Deny**, or for 120 seconds.
- If another authorization request is already pending, the server returns `409 authorization_already_pending`.
- If the API is disabled, the server returns `503 action_api_disabled`.

### `POST /v1/action`

Request headers:

```text
Authorization: Bearer <token>
Content-Type: application/json
```

Request body:

```json
{
  "action": "wave",
  "duration_ms": 1000
}
```

## Action Reference

| Action | Additional fields | Default `duration_ms` | Effect |
|---|---|---|---|
| `wave` | None | `1000` | Wave the cat's hand. |
| `look` | `x`, `y` (numbers from `-1.0` to `1.0`, both default to `0.0`) | `2000` | Turn the cat's gaze toward normalized screen coordinates. |
| `paw` | `side`: `"left"` or `"right"`; `pressed`: boolean, default `true` | `1000` | Press or release a mouse/pointer paw. |
| `typing` | `side`: `"left"` or `"right"`; `pressed`: boolean, default `true` | `1000` | Press or release a typing paw. |
| `reset` | None | None | Immediately clear the active API override. |

`duration_ms` accepts an integer from `50` to `60000`. It is ignored by `reset`. If omitted, the action's default duration is used.

Examples:

```json
{"action":"wave","duration_ms":1500}
```

```json
{"action":"look","x":0.25,"y":-0.5,"duration_ms":2000}
```

```json
{"action":"paw","side":"left","pressed":true,"duration_ms":800}
```

```json
{"action":"typing","side":"right","pressed":true,"duration_ms":350}
```

```json
{"action":"typing","side":"right","pressed":false}
```

```json
{"action":"reset"}
```

## Action Semantics

- A new action replaces the current temporary API override.
- `pressed: false` releases the matching `paw` or `typing` override. It does not clear an unrelated active action.
- `reset` clears any active override immediately.
- When `duration_ms` expires, the override ends and normal keyboard, mouse, and gamepad reactions resume.
- API actions take priority over device input while active.
- The selected model is respected. Built-in scenes map the action to their available paw parameters; custom models should define matching parameters such as `挥手`, `鼠标X`, `鼠标Y`, `键盘按下`, `左手按下`, and `右手按下` to display a given action.
- Only visual state is affected. The OS pointer, keyboard state, gamepad state, and user settings are never changed by the API.

## Status and Error Responses

Successful responses have `"ok": true`. Errors have:

```json
{
  "ok": false,
  "error": "authorization_required"
}
```

| HTTP status | Example `error` | Meaning |
|---|---|---|
| `200` | — | Request succeeded. |
| `400` | `content_type_must_be_application_json` | A `POST` request is missing `Content-Type: application/json`. |
| `400` | `invalid_json` / `request_body_required` | The JSON body is missing or malformed. |
| `400` | `duration_ms_out_of_range` | `duration_ms` is outside 50–60000. |
| `400` | `look_coordinates_must_be_between_minus_one_and_one` | `look.x` or `look.y` is invalid. |
| `400` | `side_must_be_left_or_right` | `side` is not `left` or `right`. |
| `400` | `unknown_action` | The requested action name is unsupported. |
| `400` | `app_name_required` | The authorization request has no usable application name. |
| `401` | `authorization_required` | The Bearer token is missing, invalid, or revoked. |
| `403` | `authorization_denied` | The user denied the authorization request. |
| `403` | `invalid_host` | A non-local `Host` header was supplied. |
| `404` | `route_not_found` | Unknown method or path. |
| `408` | `authorization_timeout` | The user did not respond within 120 seconds. |
| `409` | `authorization_already_pending` | Another application is already waiting for approval. |
| `503` | `action_api_disabled` | The Action API is disabled in Settings. |

## Settings and Revocation

Open **Settings → System → Third-Party Action API** to:

- Enable or disable the local API.
- See the endpoint address and whether the service is running.
- Approve or deny a pending authorization request.
- See approved application names.
- Revoke an application's access.

Disabling the API immediately cancels any pending authorization request and clears active API overrides. Revoked tokens return `401` on the next request.

## Limits

- Header size: 16 KiB maximum.
- Request body: 64 KiB maximum.
- Concurrent connections: 16 maximum.
- Read/write timeout: 5 seconds per socket operation (except the authorization wait, which is bounded by the 120-second approval timeout).
- Chunked transfer encoding is not supported; send a `Content-Length` body.
- Maximum active override duration: 60 seconds.
- At most 32 approved application records are kept; if that limit is exceeded, the oldest record is removed.

## Related Files

- Server implementation: `src/action_api.rs`
- Shared authorization and action state: `src/shared.rs`
- Settings persistence: `src/config.rs`
