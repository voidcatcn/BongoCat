use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::{ActionApiAuthorization, MAX_ACTION_API_APP_NAME_CHARS};
use crate::shared::{ApiAction, ApiAuthDecision, KeySide, Shared};

pub const LISTEN_ADDR: &str = "127.0.0.1:47831";

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_CONNECTIONS: usize = 16;
const MAX_TOKEN_CHARS: usize = 128;
const AUTH_WAIT: Duration = Duration::from_secs(120);
const MIN_DURATION_MS: u64 = 50;
const MAX_DURATION_MS: u64 = 60_000;
const DEFAULT_WAVE_MS: u64 = 1_000;
const DEFAULT_LOOK_MS: u64 = 2_000;
const DEFAULT_PAW_MS: u64 = 1_000;

static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn is_running() -> bool {
    RUNNING.load(Ordering::Acquire)
}

pub fn spawn(shared: Arc<Shared>) -> bool {
    if RUNNING.load(Ordering::Acquire) {
        return true;
    }
    let listener = match TcpListener::bind(LISTEN_ADDR) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("无法启动第三方动作 API（{LISTEN_ADDR}）：{error}");
            return false;
        }
    };
    RUNNING.store(true, Ordering::Release);
    let active = Arc::new(AtomicUsize::new(0));
    let spawn_result = thread::Builder::new()
        .name("bongo-action-api".to_owned())
        .spawn(move || accept_loop(listener, shared, active));
    if let Err(error) = spawn_result {
        RUNNING.store(false, Ordering::Release);
        eprintln!("无法启动第三方动作 API 线程：{error}");
        return false;
    }
    true
}

pub fn approve_pending(shared: &Shared, id: u64, app: &str) -> Result<()> {
    if !shared.settings().action_api_enabled {
        bail!("动作 API 已关闭");
    }
    let Some((pending_id, pending_app)) = shared.pending_api_auth() else {
        bail!("授权请求已过期");
    };
    if pending_id != id || pending_app != app {
        bail!("授权请求已过期");
    }
    let app = clean_app_name(app);
    if app.is_empty() {
        bail!("应用名称不能为空");
    }
    let token = generate_token()?;
    let token_hash = hash_token(&token);
    let previous = shared.settings().action_api_authorizations;
    shared.update_settings(|settings| {
        settings
            .action_api_authorizations
            .retain(|authorization| authorization.app != app);
        settings
            .action_api_authorizations
            .push(ActionApiAuthorization {
                app: app.clone(),
                token_hash: token_hash.clone(),
            });
    });
    if let Err(error) = shared.save_settings() {
        shared.update_settings(|settings| {
            settings.action_api_authorizations = previous.clone();
        });
        let _ = shared.save_settings();
        return Err(error).context("保存第三方应用授权失败");
    }
    if !shared.resolve_pending_api_auth(id, ApiAuthDecision::Approved { token }) {
        shared.update_settings(|settings| {
            settings.action_api_authorizations = previous;
        });
        let _ = shared.save_settings();
        bail!("授权请求已过期");
    }
    Ok(())
}

pub fn deny_pending(shared: &Shared, id: u64) -> bool {
    shared.resolve_pending_api_auth(id, ApiAuthDecision::Denied)
}

pub fn revoke_app(shared: &Shared, app: &str) -> Result<()> {
    let previous = shared.settings().action_api_authorizations;
    shared.update_settings(|settings| {
        settings
            .action_api_authorizations
            .retain(|authorization| authorization.app != app);
    });
    if let Err(error) = shared.save_settings() {
        shared.update_settings(|settings| {
            settings.action_api_authorizations = previous;
        });
        let _ = shared.save_settings();
        return Err(error).context("保存撤销后的授权列表失败");
    }
    Ok(())
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>, active: Arc<AtomicUsize>) {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                eprintln!("第三方动作 API 接收连接失败：{error}");
                continue;
            }
        };
        if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            active.fetch_sub(1, Ordering::SeqCst);
            drop(stream);
            continue;
        }
        let shared = Arc::clone(&shared);
        let worker_active = Arc::clone(&active);
        let worker = thread::Builder::new()
            .name("bongo-action-api-request".to_owned())
            .spawn(move || {
                handle_connection(stream, &shared);
                worker_active.fetch_sub(1, Ordering::SeqCst);
            });
        if let Err(error) = worker {
            active.fetch_sub(1, Ordering::SeqCst);
            eprintln!("创建第三方动作 API 请求线程失败：{error}");
        }
    }
}

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct Response {
    status: u16,
    body: Value,
}

impl Response {
    fn ok(body: Value) -> Self {
        Self { status: 200, body }
    }

    fn error(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            body: json!({ "ok": false, "error": message.into() }),
        }
    }
}

fn handle_connection(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let response = match read_request(&mut stream) {
        Ok(request) => route(shared, request),
        Err(error) => Response::error(400, error),
    };
    let _ = write_response(&mut stream, &response);
}

fn route(shared: &Shared, request: Request) -> Response {
    if !host_is_allowed(&request) {
        return Response::error(403, "invalid_host");
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/v1/info") => Response::ok(json!({
            "ok": true,
            "name": "BongoCat",
            "version": env!("CARGO_PKG_VERSION"),
            "api_version": "1.0",
            "base_url": format!("http://{LISTEN_ADDR}"),
            "enabled": shared.settings().action_api_enabled,
            "authorization_required": true,
            "actions": ["wave", "look", "paw", "typing", "reset"]
        })),
        ("GET", "/v1/actions") => Response::ok(actions_document()),
        ("POST", "/v1/authorize") => authorize(shared, &request),
        ("POST", "/v1/action") => action(shared, &request),
        _ => Response::error(404, "route_not_found"),
    }
}

fn host_is_allowed(request: &Request) -> bool {
    let Some(host) = request.headers.get("host") else {
        return true;
    };
    let host = host.trim().to_ascii_lowercase();
    matches!(host.as_str(), "127.0.0.1:47831" | "localhost:47831")
}

fn has_json_content_type(request: &Request) -> bool {
    request.headers.get("content-type").is_some_and(|value| {
        value
            .split(';')
            .next()
            .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/json"))
    })
}

fn authorize(shared: &Shared, request: &Request) -> Response {
    if !shared.settings().action_api_enabled {
        return Response::error(503, "action_api_disabled");
    }
    if !has_json_content_type(request) {
        return Response::error(400, "content_type_must_be_application_json");
    }
    let body = match parse_json::<AuthorizeRequest>(&request.body) {
        Ok(body) => body,
        Err(error) => return Response::error(400, error),
    };
    let app = clean_app_name(&body.app);
    if app.is_empty() {
        return Response::error(400, "app_name_required");
    }
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let Some(request_id) = shared.register_pending_api_auth(app.clone(), sender) else {
        return Response::error(409, "authorization_already_pending");
    };
    shared.show_settings();
    shared.wake_pet();
    match receiver.recv_timeout(AUTH_WAIT) {
        Ok(ApiAuthDecision::Approved { token }) => Response::ok(json!({
            "ok": true,
            "authorized": true,
            "app": app,
            "token_type": "Bearer",
            "token": token
        })),
        Ok(ApiAuthDecision::Denied) => Response::error(403, "authorization_denied"),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            shared.clear_pending_api_auth(request_id);
            Response::error(408, "authorization_timeout")
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Response::error(500, "authorization_channel_closed")
        }
    }
}

fn action(shared: &Shared, request: &Request) -> Response {
    if !shared.settings().action_api_enabled {
        return Response::error(503, "action_api_disabled");
    }
    let Some(client) = authorized_app(shared, request) else {
        return Response::error(401, "authorization_required");
    };
    if !has_json_content_type(request) {
        return Response::error(400, "content_type_must_be_application_json");
    }
    let body = match parse_json::<ActionRequest>(&request.body) {
        Ok(body) => body,
        Err(error) => return Response::error(400, error),
    };
    let action = body.action.to_ascii_lowercase();
    let duration = match parse_duration(body.duration_ms, &action) {
        Ok(duration) => duration,
        Err(error) => return Response::error(400, error),
    };
    let response_action = match action.as_str() {
        "wave" => {
            shared.set_api_action(ApiAction::Wave, duration);
            action
        }
        "look" => {
            let x = body.x.unwrap_or(0.0);
            let y = body.y.unwrap_or(0.0);
            if !x.is_finite()
                || !y.is_finite()
                || !(-1.0..=1.0).contains(&x)
                || !(-1.0..=1.0).contains(&y)
            {
                return Response::error(400, "look_coordinates_must_be_between_minus_one_and_one");
            }
            shared.set_api_action(ApiAction::Look { x, y }, duration);
            action
        }
        "paw" | "typing" => {
            let side = match parse_side(body.side.as_deref()) {
                Ok(side) => side,
                Err(error) => return Response::error(400, error),
            };
            let pressed = body.pressed.unwrap_or(true);
            let api_action = if action == "paw" {
                ApiAction::Paw(side)
            } else {
                ApiAction::Typing(side)
            };
            if pressed {
                shared.set_api_action(api_action, duration);
            } else {
                shared.release_api_action(api_action);
            }
            action
        }
        "reset" => {
            shared.clear_api_action();
            action
        }
        _ => return Response::error(400, "unknown_action"),
    };
    Response::ok(json!({
        "ok": true,
        "client": client,
        "action": response_action,
        "duration_ms": if response_action == "reset" { Value::Null } else { json!(duration) }
    }))
}

fn actions_document() -> Value {
    json!({
        "ok": true,
        "api_version": "1.0",
        "base_url": format!("http://{LISTEN_ADDR}"),
        "authorization_required": true,
        "semantics": {
            "active_override": "New actions replace the current temporary override; actions expire automatically.",
            "release": "Set pressed to false to release the matching paw or typing override.",
            "reset": "Clears any active override immediately."
        },
        "common_parameters": {
            "duration_ms": {
                "type": "integer",
                "minimum": MIN_DURATION_MS,
                "maximum": MAX_DURATION_MS,
                "description": "Temporary override duration; 50-60000 ms"
            }
        },
        "actions": [
            {"name": "wave", "description": "Wave the cat hand", "default_duration_ms": DEFAULT_WAVE_MS},
            {"name": "look", "description": "Turn the cat gaze toward normalized coordinates", "parameters": {"x": {"minimum": -1.0, "maximum": 1.0, "default": 0.0}, "y": {"minimum": -1.0, "maximum": 1.0, "default": 0.0}}, "default_duration_ms": DEFAULT_LOOK_MS},
            {"name": "paw", "description": "Press or release the left or right pointer paw", "parameters": {"side": {"enum": ["left", "right"], "required": true}, "pressed": {"type": "boolean", "default": true}}, "default_duration_ms": DEFAULT_PAW_MS},
            {"name": "typing", "description": "Press or release the left or right typing paw", "parameters": {"side": {"enum": ["left", "right"], "required": true}, "pressed": {"type": "boolean", "default": true}}, "default_duration_ms": DEFAULT_PAW_MS},
            {"name": "reset", "description": "Clear the current API action override"}
        ]
    })
}

fn parse_json<T: for<'de> Deserialize<'de>>(body: &[u8]) -> std::result::Result<T, String> {
    if body.is_empty() {
        return Err("request_body_required".to_owned());
    }
    serde_json::from_slice(body).map_err(|_| "invalid_json".to_owned())
}

fn parse_duration(value: Option<u64>, action: &str) -> std::result::Result<u64, String> {
    let default = match action {
        "wave" => DEFAULT_WAVE_MS,
        "look" => DEFAULT_LOOK_MS,
        "paw" | "typing" => DEFAULT_PAW_MS,
        "reset" => 0,
        _ => return Err("unknown_action".to_owned()),
    };
    let Some(value) = value else {
        return Ok(default);
    };
    if !(MIN_DURATION_MS..=MAX_DURATION_MS).contains(&value) {
        return Err("duration_ms_out_of_range".to_owned());
    }
    Ok(value)
}

fn parse_side(value: Option<&str>) -> std::result::Result<KeySide, String> {
    match value.map(str::to_ascii_lowercase).as_deref() {
        Some("left") => Ok(KeySide::Left),
        Some("right") => Ok(KeySide::Right),
        _ => Err("side_must_be_left_or_right".to_owned()),
    }
}

fn authorized_app(shared: &Shared, request: &Request) -> Option<String> {
    let value = request.headers.get("authorization")?;
    let mut parts = value.split_whitespace();
    let scheme = parts.next()?;
    let token = parts.next()?;
    if !scheme.eq_ignore_ascii_case("bearer")
        || parts.next().is_some()
        || token.is_empty()
        || token.len() > MAX_TOKEN_CHARS
    {
        return None;
    }
    let token_hash = hash_token(token);
    shared
        .settings()
        .action_api_authorizations
        .into_iter()
        .find(|authorization| constant_time_eq(&authorization.token_hash, &token_hash))
        .map(|authorization| authorization.app)
}

fn clean_app_name(name: &str) -> String {
    name.chars()
        .filter(|character| !character.is_control())
        .take(MAX_ACTION_API_APP_NAME_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn generate_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|error| anyhow!("无法生成授权令牌：{error}"))?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut token = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        token.push(HEX[(byte >> 4) as usize] as char);
        token.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Ok(token)
}

fn hash_token(token: &str) -> String {
    blake3::hash(token.as_bytes()).to_hex().to_string()
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |difference, (left, right)| difference | (left ^ right))
        == 0
}

fn read_request(stream: &mut TcpStream) -> std::result::Result<Request, String> {
    let mut bytes = Vec::new();
    let header_end = loop {
        let mut chunk = [0u8; 4096];
        let read = stream.read(&mut chunk).map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("empty_http_request".to_owned());
        }
        bytes.extend_from_slice(&chunk[..read]);
        if bytes.len() > MAX_HEADER_BYTES + MAX_BODY_BYTES {
            return Err("http_request_too_large".to_owned());
        }
        if let Some(index) = find_header_end(&bytes) {
            break index;
        }
        if bytes.len() > MAX_HEADER_BYTES {
            return Err("http_headers_too_large".to_owned());
        }
    };
    let header = std::str::from_utf8(&bytes[..header_end - 4])
        .map_err(|_| "http_headers_not_utf8".to_owned())?;
    let mut lines = header.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| "missing_request_line".to_owned())?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| "missing_method".to_owned())?
        .to_ascii_uppercase();
    let path = parts.next().ok_or_else(|| "missing_path".to_owned())?;
    let path = path.split('?').next().unwrap_or(path).to_owned();
    let mut headers = HashMap::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err("invalid_header".to_owned());
        };
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
    }
    if headers
        .get("transfer-encoding")
        .is_some_and(|value| !value.eq_ignore_ascii_case("identity"))
    {
        return Err("chunked_transfer_not_supported".to_owned());
    }
    let content_length = headers
        .get("content-length")
        .map(|value| {
            value
                .parse::<usize>()
                .map_err(|_| "invalid_content_length".to_owned())
        })
        .transpose()?
        .unwrap_or(0);
    if content_length > MAX_BODY_BYTES {
        return Err("request_body_too_large".to_owned());
    }
    let mut body = bytes[header_end..].to_vec();
    body.truncate(content_length);
    while body.len() < content_length {
        let mut chunk = [0u8; 4096];
        let read = stream.read(&mut chunk).map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("request_body_truncated".to_owned());
        }
        body.extend_from_slice(&chunk[..read]);
        if body.len() > MAX_BODY_BYTES {
            return Err("request_body_too_large".to_owned());
        }
    }
    body.truncate(content_length);
    Ok(Request {
        method,
        path,
        headers,
        body,
    })
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| index + 4)
}

fn write_response(stream: &mut TcpStream, response: &Response) -> std::io::Result<()> {
    let body = serde_json::to_vec(&response.body).unwrap_or_else(|_| b"{}".to_vec());
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        408 => "Request Timeout",
        409 => "Conflict",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Error",
    };
    write!(
        stream,
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        response.status,
        reason,
        body.len()
    )?;
    stream.write_all(&body)?;
    stream.flush()
}

#[derive(Debug, Deserialize)]
struct AuthorizeRequest {
    app: String,
}

#[derive(Debug, Deserialize)]
struct ActionRequest {
    action: String,
    #[serde(default)]
    duration_ms: Option<u64>,
    #[serde(default)]
    x: Option<f32>,
    #[serde(default)]
    y: Option<f32>,
    #[serde(default)]
    side: Option<String>,
    #[serde(default)]
    pressed: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;
    use std::sync::mpsc;

    fn request(method: &str, path: &str, body: &str, token: Option<&str>) -> Request {
        let mut headers = HashMap::new();
        headers.insert("host".to_owned(), LISTEN_ADDR.to_owned());
        if method == "POST" {
            headers.insert("content-type".to_owned(), "application/json".to_owned());
        }
        if let Some(token) = token {
            headers.insert("authorization".to_owned(), format!("Bearer {token}"));
        }
        Request {
            method: method.to_owned(),
            path: path.to_owned(),
            headers,
            body: body.as_bytes().to_vec(),
        }
    }

    fn shared_with_token(token: &str) -> Arc<Shared> {
        Shared::new(Settings {
            action_api_authorizations: vec![ActionApiAuthorization {
                app: "Test App".to_owned(),
                token_hash: hash_token(token),
            }],
            ..Settings::default()
        })
    }

    #[test]
    fn tokens_are_long_and_hashed() {
        let token = generate_token().expect("token");
        assert_eq!(token.len(), 64);
        let hash = hash_token(&token);
        assert_eq!(hash.len(), 64);
        assert!(constant_time_eq(&hash, &hash));
        assert!(!constant_time_eq(&hash, "0"));
    }

    #[test]
    fn action_parameter_validation_is_bounded() {
        assert!(parse_duration(None, "wave").is_ok());
        assert!(parse_duration(Some(49), "wave").is_err());
        assert!(parse_duration(Some(60_001), "wave").is_err());
        assert_eq!(parse_side(Some("LEFT")).unwrap(), KeySide::Left);
        assert!(parse_side(Some("middle")).is_err());
        assert!(parse_json::<ActionRequest>(b"{}").is_err());
        assert!(parse_json::<ActionRequest>(br#"{"action":"wave"}"#).is_ok());
        assert_eq!(clean_app_name("\u{7}  Test App  "), "Test App");
        assert_eq!(
            clean_app_name(&"x".repeat(MAX_ACTION_API_APP_NAME_CHARS + 12)).len(),
            MAX_ACTION_API_APP_NAME_CHARS
        );
    }

    #[test]
    fn authorized_actions_require_a_valid_bearer_token() {
        let shared = shared_with_token("secret-token");

        let missing = route(
            &shared,
            request("POST", "/v1/action", r#"{"action":"wave"}"#, None),
        );
        assert_eq!(missing.status, 401);
        assert_eq!(
            missing.body["error"].as_str(),
            Some("authorization_required")
        );

        let wrong = route(
            &shared,
            request("POST", "/v1/action", r#"{"action":"wave"}"#, Some("wrong")),
        );
        assert_eq!(wrong.status, 401);

        let mut lower_scheme = request(
            "POST",
            "/v1/action",
            r#"{"action":"wave"}"#,
            Some("secret-token"),
        );
        lower_scheme
            .headers
            .insert("authorization".to_owned(), "bearer secret-token".to_owned());
        let allowed = route(&shared, lower_scheme);
        assert_eq!(allowed.status, 200);
        assert_eq!(allowed.body["client"].as_str(), Some("Test App"));
        assert_eq!(shared.api_action(), Some(ApiAction::Wave));
    }

    #[test]
    fn actions_map_to_overrides_and_release_only_matching_inputs() {
        let shared = shared_with_token("token");
        let token = Some("token");

        let typing = route(
            &shared,
            request(
                "POST",
                "/v1/action",
                r#"{"action":"typing","side":"right","pressed":true,"duration_ms":250}"#,
                token,
            ),
        );
        assert_eq!(typing.status, 200);
        assert_eq!(shared.api_action(), Some(ApiAction::Typing(KeySide::Right)));

        let unrelated_release = route(
            &shared,
            request(
                "POST",
                "/v1/action",
                r#"{"action":"paw","side":"left","pressed":false}"#,
                token,
            ),
        );
        assert_eq!(unrelated_release.status, 200);
        assert_eq!(shared.api_action(), Some(ApiAction::Typing(KeySide::Right)));

        let matching_release = route(
            &shared,
            request(
                "POST",
                "/v1/action",
                r#"{"action":"typing","side":"right","pressed":false}"#,
                token,
            ),
        );
        assert_eq!(matching_release.status, 200);
        assert_eq!(shared.api_action(), None);

        let look = route(
            &shared,
            request(
                "POST",
                "/v1/action",
                r#"{"action":"look","x":0.5,"y":-0.25}"#,
                token,
            ),
        );
        assert_eq!(look.status, 200);
        assert_eq!(
            shared.api_action(),
            Some(ApiAction::Look { x: 0.5, y: -0.25 })
        );
    }

    #[test]
    fn disabled_api_and_invalid_requests_are_rejected() {
        let disabled = Shared::new(Settings {
            action_api_enabled: false,
            ..Settings::default()
        });
        let authorize = route(
            &disabled,
            request("POST", "/v1/authorize", r#"{"app":"Test"}"#, None),
        );
        assert_eq!(authorize.status, 503);

        let shared = shared_with_token("token");
        let mut missing_content_type = request("POST", "/v1/authorize", r#"{"app":"Test"}"#, None);
        missing_content_type.headers.remove("content-type");
        let content_type = route(&shared, missing_content_type);
        assert_eq!(content_type.status, 400);
        assert_eq!(
            content_type.body["error"].as_str(),
            Some("content_type_must_be_application_json")
        );

        let mut wrong_host = request("GET", "/v1/info", "", None);
        wrong_host
            .headers
            .insert("host".to_owned(), "evil.example:47831".to_owned());
        let host = route(&shared, wrong_host);
        assert_eq!(host.status, 403);
        assert_eq!(host.body["error"].as_str(), Some("invalid_host"));

        let invalid_look = route(
            &shared,
            request(
                "POST",
                "/v1/action",
                r#"{"action":"look","x":1.5,"y":0}"#,
                Some("token"),
            ),
        );
        assert_eq!(invalid_look.status, 400);
    }

    #[test]
    fn pending_authorization_accepts_only_one_request_and_resolves() {
        let shared = Shared::new(Settings::default());
        let (sender, receiver) = mpsc::sync_channel(1);
        let id = shared
            .register_pending_api_auth("Test App".to_owned(), sender)
            .expect("first request");
        let (second_sender, _second_receiver) = mpsc::sync_channel(1);
        assert!(
            shared
                .register_pending_api_auth("Other".to_owned(), second_sender)
                .is_none()
        );
        assert_eq!(shared.pending_api_auth(), Some((id, "Test App".to_owned())));
        assert!(deny_pending(&shared, id));
        assert!(matches!(
            receiver.recv().expect("decision"),
            ApiAuthDecision::Denied
        ));
        assert!(shared.pending_api_auth().is_none());
    }

    #[test]
    fn http_action_round_trip_over_loopback_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let shared = shared_with_token("token");
        let server_shared = Arc::clone(&shared);
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_connection(stream, &server_shared);
        });
        let body = r#"{"action":"wave","duration_ms":250}"#;
        let request = format!(
            "POST /v1/action HTTP/1.1\r\nHost: 127.0.0.1:47831\r\nAuthorization: Bearer token\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let mut client = TcpStream::connect(address).unwrap();
        client.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        server.join().unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(response.contains("\"action\":\"wave\""), "{response}");
        assert_eq!(shared.api_action(), Some(ApiAction::Wave));
    }

    #[test]
    fn http_request_parser_rejects_oversized_headers() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            let mut request = b"GET /v1/info HTTP/1.1\r\nHost: localhost\r\n".to_vec();
            request.extend(std::iter::repeat_n(b'x', MAX_HEADER_BYTES + 8));
            request.extend_from_slice(b"\r\n\r\n");
            let _ = stream.write_all(&request);
        });
        let (mut server, _) = listener.accept().unwrap();
        client.join().unwrap();
        assert!(read_request(&mut server).is_err());
    }
}
