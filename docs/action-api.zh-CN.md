# BongoCat 动作 API

[English](action-api.md) | 中文

BongoCat 提供一个仅限本机的小型 HTTP JSON API，让经过用户授权的第三方应用控制猫咪的视觉动作：挥手、看向指定方向、按下猫爪、打字喵爪，以及重置当前动作覆盖。

该 API 只控制猫咪的视觉动作，不会执行命令、打开文件、修改设置，也不会向第三方应用提供用户的键盘输入内容。

## 基础地址

```text
http://127.0.0.1:47831
```

- 监听地址仅限 `127.0.0.1`（本机回环）。
- API 版本：`1.0`。
- 当前 API 版本的端口和路径固定。
- Windows、macOS 和 Linux 使用相同的接口。
- 服务默认启用，但在用户批准之前，没有任何第三方应用拥有访问权限。

## 安全模型

- 任何第三方应用都必须由用户在 **设置 → 系统维护 → 第三方动作 API** 中明确批准。应用名称由第三方自行填写，因此只应批准你认识并信任的应用。
- `POST /v1/authorize` 不会自动批准应用。请求会保持待处理状态，直到用户点击 **允许** 或 **拒绝**，或等待超过 120 秒后超时。
- 同一时间只允许一个待处理授权请求。
- 用户批准后，应用会收到一个 256 位随机 Bearer 令牌。令牌只返回一次，不会以明文保存。
- BongoCat 只保存令牌的 BLAKE3 哈希，以及设置页显示的应用名称。这些记录保存在常规的 `settings.json` 中（便携模式下位于程序目录）。
- 用户可以随时在设置页撤销已授权应用；撤销后的令牌再请求时会返回 `401`。
- 服务只接受本机回环连接。如果请求带有 `Host` 请求头，它必须是 `127.0.0.1:47831` 或 `localhost:47831`。
- `POST` 请求必须使用 `Content-Type: application/json`。出于安全考虑，不启用浏览器跨域 CORS。
- 动作是临时覆盖。`duration_ms` 限制在 50–60000 毫秒之间，`reset` 会立即清除当前覆盖。

## 快速开始

### 1. 请求授权

应用向 `POST /v1/authorize` 发送自己的显示名称，然后等待用户批准。该 HTTP 请求最多保持 120 秒。

```bash
curl -sS -X POST http://127.0.0.1:47831/v1/authorize \
  -H "Content-Type: application/json" \
  -d '{"app":"我的直播工具"}'
```

请求等待期间，BongoCat 会打开 **设置 → 系统维护**，并显示“待授权请求”卡片。请点击 **允许**。

响应示例：

```json
{
  "ok": true,
  "authorized": true,
  "app": "我的直播工具",
  "token_type": "Bearer",
  "token": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
}
```

请妥善保存令牌；它只会返回一次。再次使用同名应用授权并点击允许时，会轮换该应用的令牌，旧令牌随即失效。

### 2. 发送动作

在 `Authorization` 请求头中携带令牌，并向 `POST /v1/action` 发送 JSON。

```bash
curl -sS -X POST http://127.0.0.1:47831/v1/action \
  -H "Authorization: Bearer $BONGO_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"action":"wave","duration_ms":1200}'
```

响应示例：

```json
{
  "ok": true,
  "client": "我的直播工具",
  "action": "wave",
  "duration_ms": 1200
}
```

### PowerShell 示例

```powershell
$Base = "http://127.0.0.1:47831"

# 该请求等待期间，请在 BongoCat 中点击“允许”。
$auth = Invoke-RestMethod -Method Post -Uri "$Base/v1/authorize" `
  -ContentType "application/json" `
  -Body (@{ app = "我的直播工具" } | ConvertTo-Json) `
  -TimeoutSec 130

$Headers = @{ Authorization = "Bearer $($auth.token)" }
Invoke-RestMethod -Method Post -Uri "$Base/v1/action" -Headers $Headers `
  -ContentType "application/json" `
  -Body (@{ action = "typing"; side = "right"; pressed = $true; duration_ms = 600 } | ConvertTo-Json)
```

### Python 示例（标准库）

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


# 最多等待 130 秒，让用户在 BongoCat 中批准请求。
auth = post("/v1/authorize", {"app": "Python 工具"}, timeout=130)
token = auth["token"]

post("/v1/action", {"action": "look", "x": 0.4, "y": -0.2}, token=token)
post("/v1/action", {"action": "reset"}, token=token)
```

## 接口列表

| 方法 | 路径 | 认证 | 用途 |
|---|---|---|---|
| `GET` | `/v1/info` | 无 | 查询 API 状态、版本、基础地址和支持的动作 |
| `GET` | `/v1/actions` | 无 | 获取机器可读的动作参考 |
| `POST` | `/v1/authorize` | 无；必须由用户批准 | 请求用户批准应用并获取令牌 |
| `POST` | `/v1/action` | `Authorization: Bearer <token>` | 应用一个临时猫咪动作覆盖 |

`GET /v1/info` 和 `GET /v1/actions` 不会返回密钥，也不能控制动作。在设置页关闭 API 后，所有 `POST` 接口都会返回 `503`。

### `POST /v1/authorize`

请求体：

```json
{
  "app": "我的直播工具"
}
```

- `app` 为必填项，会显示在授权卡片中。控制字符会被移除，名称最多 80 个字符。
- 请求会等待用户点击 **允许** 或 **拒绝**，最多等待 120 秒。
- 如果已有另一个授权请求在等待，服务器返回 `409 authorization_already_pending`。
- 如果动作 API 已关闭，服务器返回 `503 action_api_disabled`。

### `POST /v1/action`

请求头：

```text
Authorization: Bearer <token>
Content-Type: application/json
```

请求体：

```json
{
  "action": "wave",
  "duration_ms": 1000
}
```

## 动作参考

| 动作 | 额外字段 | 默认 `duration_ms` | 效果 |
|---|---|---|---|
| `wave` | 无 | `1000` | 猫咪挥手。 |
| `look` | `x`、`y`（数值范围 `-1.0` 到 `1.0`，默认均为 `0.0`） | `2000` | 让猫咪视线转向归一化坐标。 |
| `paw` | `side`：`"left"` 或 `"right"`；`pressed`：布尔值，默认 `true` | `1000` | 按下或松开鼠标/指针猫爪。 |
| `typing` | `side`：`"left"` 或 `"right"`；`pressed`：布尔值，默认 `true` | `1000` | 按下或松开打字猫爪。 |
| `reset` | 无 | 无 | 立即清除当前 API 动作覆盖。 |

`duration_ms` 接受 `50` 到 `60000` 的整数，`reset` 会忽略该字段。省略时使用对应动作的默认时长。

示例：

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

## 动作语义

- 新动作会替换当前临时 API 动作覆盖。
- `pressed: false` 只会松开匹配的 `paw` 或 `typing` 覆盖，不会清除无关的当前动作。
- `reset` 会立即清除任何活动覆盖。
- `duration_ms` 到期后，覆盖结束，正常的键盘、鼠标和手柄响应恢复。
- API 动作生效时优先于输入设备状态。
- 动作会尊重当前选择的模型。内置场景会把动作映射到其可用的猫爪参数；自定义模型应定义匹配参数（例如 `挥手`、`鼠标X`、`鼠标Y`、`键盘按下`、`左手按下`、`右手按下`）才能显示对应动作。
- API 只影响视觉状态，绝不会改变系统指针、键盘状态、手柄状态或用户设置。

## 状态与错误响应

成功响应包含 `"ok": true`。错误响应格式如下：

```json
{
  "ok": false,
  "error": "authorization_required"
}
```

| HTTP 状态码 | 示例 `error` | 含义 |
|---|---|---|
| `200` | — | 请求成功。 |
| `400` | `content_type_must_be_application_json` | `POST` 请求缺少 `Content-Type: application/json`。 |
| `400` | `invalid_json` / `request_body_required` | JSON 请求体缺失或格式错误。 |
| `400` | `duration_ms_out_of_range` | `duration_ms` 超出 50–60000。 |
| `400` | `look_coordinates_must_be_between_minus_one_and_one` | `look.x` 或 `look.y` 无效。 |
| `400` | `side_must_be_left_or_right` | `side` 不是 `left` 或 `right`。 |
| `400` | `unknown_action` | 请求的动作不受支持。 |
| `400` | `app_name_required` | 授权请求没有可用的应用名称。 |
| `401` | `authorization_required` | Bearer 令牌缺失、无效或已撤销。 |
| `403` | `authorization_denied` | 用户拒绝了授权请求。 |
| `403` | `invalid_host` | 提供了非本机的 `Host` 请求头。 |
| `404` | `route_not_found` | 方法或路径不存在。 |
| `408` | `authorization_timeout` | 用户在 120 秒内没有响应。 |
| `409` | `authorization_already_pending` | 已有另一个应用正在等待授权。 |
| `503` | `action_api_disabled` | 设置页中已关闭动作 API。 |

## 设置页与撤销

打开 **设置 → 系统维护 → 第三方动作 API** 可以：

- 启用或关闭本地 API；
- 查看接口地址以及服务是否正在运行；
- 允许或拒绝待处理的授权请求；
- 查看已授权应用名称；
- 撤销某个应用的访问权限。

关闭 API 会立即取消待处理授权请求并清除当前 API 动作覆盖。被撤销的令牌在下一次请求时会返回 `401`。

## 限制

- 请求头最大 16 KiB。
- 请求体最大 64 KiB。
- 最大并发连接数为 16。
- 单次套接字读写超时为 5 秒；授权等待单独受 120 秒超时限制。
- 不支持分块传输编码（chunked），请发送带 `Content-Length` 的请求体。
- 单个动作覆盖最长持续 60 秒。
- 最多保留 32 个已授权应用记录；超过上限时会移除最早的记录。

## 相关文件

- 服务实现：`src/action_api.rs`
- 共享授权与动作状态：`src/shared.rs`
- 设置持久化：`src/config.rs`
