//! ChatGPT plan authorization for this locally hosted client. OAuth credentials
//! remain native. Only refresh credentials are persisted via Windows DPAPI. The UI gets only a per-login routing handle.
use super::model_api::http;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, Url};

type Res<T> = Result<T, String>;
const AUTH: &str = "https://auth.openai.com";
const API: &str = "https://api.openai.com/v1";
const DYNAMIC: &str = "dynamic_agent_client";
const SCOPE: &str = "chatgpt.tokens.use.direct";
const EXPIRED: &str = "请重新登录 ChatGPT 并授权使用订阅";
const BAD: &str = "ChatGPT 身份验证失败";
#[derive(Clone, Serialize, Deserialize)]
pub struct Info {
    route: String,
    models: Vec<(String, String)>,
    first: bool,
}
#[derive(Serialize, Deserialize)]
struct Account {
    client: String,
    #[serde(skip)]
    access: String,
    refresh: String,
    #[serde(skip)]
    expires: u64,
    info: Info,
}
static ACTIVE: Mutex<Option<Account>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
#[derive(Serialize, Deserialize)]
struct Registration {
    client: String,
    subject: String,
}
fn remember(a: &Account) -> Res<()> {
    super::vault::save("plan", Some(serde_json::to_vec(a).map_err(|_| BAD)?))
}
pub fn restore() {
    if let Ok(Some(bytes)) = super::vault::read("plan") {
        if let Ok(mut guard) = ACTIVE.lock() {
            *guard = serde_json::from_slice(&bytes).ok();
        }
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn random() -> Res<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| BAD)?;
    Ok(B64.encode(bytes))
}
fn digest(s: &str) -> String {
    B64.encode(Sha256::digest(s.as_bytes()))
}

fn fetch(
    endpoint: &str,
    token: &str,
    method: &str,
    body: &[u8],
    mime: &str,
    timeout: i32,
    progress: &super::model_api::Progress,
) -> Res<Vec<u8>> {
    let url = Url::parse(endpoint).map_err(|_| BAD)?;
    if !matches!(
        endpoint,
        "https://auth.openai.com/api/accounts/oauth/token"
            | "https://auth.openai.com/api/accounts/oauth/revoke"
            | "https://auth.openai.com/.well-known/jwks.json"
            | "https://api.openai.com/v1/models"
            | "https://api.openai.com/v1/responses"
    ) {
        return Err(BAD.into());
    }
    http(&url, token, body, timeout, method, mime, progress).map_err(|e| {
        if e.contains("HTTP 401）") || e.contains("HTTP 403）") {
            EXPIRED.into()
        } else if e.contains("HTTP 429）") {
            "ChatGPT 额度或速率受限，请稍后重试或查看 ChatGPT 用量".into()
        } else if e.contains("HTTP 400）") {
            "ChatGPT 拒绝请求，请检查订阅授权和模型支持".into()
        } else {
            e
        }
    })
}
fn get(url: &str, token: &str) -> Res<Value> {
    serde_json::from_slice(&fetch(
        url,
        token,
        "GET",
        &[],
        "application/json",
        15000,
        &Default::default(),
    )?)
    .map_err(|_| BAD.into())
}
fn form(path: &str, pairs: &[(&str, &str)]) -> Res<Vec<u8>> {
    let body = tauri::Url::parse(AUTH).unwrap();
    let mut body = body;
    body.query_pairs_mut().extend_pairs(pairs);
    fetch(
        &format!("{AUTH}/api/accounts/oauth/{path}"),
        "",
        "POST",
        body.query().unwrap_or_default().as_bytes(),
        "application/x-www-form-urlencoded",
        15000,
        &Default::default(),
    )
}
fn field<'a>(v: &'a Value, key: &str) -> Res<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| BAD.to_owned())
}
fn decode(text: &str) -> Res<Vec<u8>> {
    B64.decode(text).map_err(|_| BAD.into())
}

#[cfg(windows)]
fn signature(n: &[u8], e: &[u8], data: &[u8], sig: &[u8]) -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Security::Cryptography::*;
    if !(256..=1024).contains(&n.len()) || sig.len() != n.len() || !(1..=8).contains(&e.len()) {
        return false;
    }
    let mut blob: Vec<u8> = [
        BCRYPT_RSAPUBLIC_MAGIC,
        (8 * n.len()) as u32,
        e.len() as u32,
        n.len() as u32,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    blob.extend(e);
    blob.extend(n);
    let hash = Sha256::digest(data);
    let padding = BCRYPT_PKCS1_PADDING_INFO {
        pszAlgId: BCRYPT_SHA256_ALGORITHM,
    };
    // Windows CNG performs RS256 validation. All buffers outlive these
    // synchronous calls; close both handles on each successful acquisition.
    unsafe {
        let mut alg = null_mut();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_RSA_ALGORITHM, null(), 0) != 0 {
            return false;
        }
        let mut key = null_mut();
        let mut valid = false;
        if BCryptImportKeyPair(
            alg,
            null_mut(),
            BCRYPT_RSAPUBLIC_BLOB,
            &mut key,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        ) == 0
        {
            valid = BCryptVerifySignature(
                key,
                (&padding as *const BCRYPT_PKCS1_PADDING_INFO).cast(),
                hash.as_ptr(),
                32,
                sig.as_ptr(),
                sig.len() as u32,
                BCRYPT_PAD_PKCS1,
            ) == 0;
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        valid
    }
}
#[cfg(target_os = "macos")]
fn signature(n: &[u8], e: &[u8], data: &[u8], sig: &[u8]) -> bool {
    if !(256..=1024).contains(&n.len()) || sig.len() != n.len() || !(1..=8).contains(&e.len()) {
        return false;
    }
    ring::signature::RsaPublicKeyComponents { n, e }
        .verify(&ring::signature::RSA_PKCS1_2048_8192_SHA256, data, sig)
        .is_ok()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn signature(_: &[u8], _: &[u8], _: &[u8], _: &[u8]) -> bool {
    false
}

fn identity(jwt: &str, jwks: &Value, client: &str, nonce: &str) -> Res<String> {
    let (signed, sig) = jwt.rsplit_once('.').ok_or(BAD)?;
    let (head, claims) = signed.split_once('.').ok_or(BAD)?;
    let header: Value = serde_json::from_slice(&decode(head)?).map_err(|_| BAD)?;
    let kid = field(&header, "kid")?;
    if header["alg"] != "RS256" {
        return Err(BAD.into());
    }
    let key = jwks["keys"]
        .as_array()
        .ok_or(BAD)?
        .iter()
        .find(|k| {
            k["kid"] == kid
                && k["kty"] == "RSA"
                && (k["use"].is_null() || k["use"] == "sig")
                && (k["alg"].is_null() || k["alg"] == "RS256")
        })
        .ok_or(BAD)?;
    if !signature(
        &decode(field(key, "n")?)?,
        &decode(field(key, "e")?)?,
        signed.as_bytes(),
        &decode(sig)?,
    ) {
        return Err(BAD.into());
    }
    let v: Value = serde_json::from_slice(&decode(claims)?).map_err(|_| BAD)?;
    let aud = &v["aud"];
    if v["iss"] != AUTH
        || v["nonce"] != nonce
        || v["exp"].as_u64().unwrap_or(0) <= now()
        || !(aud == client
            || aud.as_array().is_some_and(|a| {
                a.iter().any(|id| id == client) && (a.len() == 1 || v["azp"] == client)
            }))
        || (!v["azp"].is_null() && v["azp"] != client)
    {
        return Err(BAD.into());
    }
    Ok(digest(field(&v, "sub")?))
}
fn callback(target: &str, state: &str, client: &str) -> Option<Res<(String, String)>> {
    if !target.starts_with("/auth/callback?") {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    let one = |name: &str| {
        let mut v = url.query_pairs().filter(|(k, _)| k == name);
        let value = v.next()?.1.to_string();
        (v.next().is_none() && !value.is_empty()).then_some(value)
    };
    if one("state").as_deref() != Some(state) {
        return None;
    }
    if url
        .query_pairs()
        .any(|(k, v)| k == "error" || (k == "iss" && v != AUTH))
    {
        return Some(Err("授权取消或订阅不可用".into()));
    }
    let issued = one("client_id").unwrap_or_else(|| client.to_owned());
    if issued == DYNAMIC || (client != DYNAMIC && issued != client) {
        return Some(Err(BAD.into()));
    }
    Some(one("code").map(|c| (c, issued)).ok_or_else(|| BAD.into()))
}

fn listen(listener: TcpListener, state: &str, client: &str) -> Res<(String, String)> {
    listener.set_nonblocking(true).map_err(|_| BAD)?;
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline {
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(75));
            continue;
        };
        stream.set_nonblocking(false).map_err(|_| BAD)?;
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(|_| BAD)?;
        let mut buf = [0; 16384];
        let mut len = 0;
        while len < buf.len() && !buf[..len].windows(2).any(|b| b == b"\r\n") {
            match stream.read(&mut buf[len..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => len += n,
            }
        }
        let request = String::from_utf8_lossy(&buf[..len]);
        let result = request
            .strip_prefix("GET ")
            .and_then(|s| s.split_once(" HTTP/"))
            .and_then(|(target, _)| callback(target, state, client));
        let message = if result.is_some() {
            "请返回旧日酒馆查看授权结果。"
        } else {
            "无效回调"
        };
        let _=write!(stream,"HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\n{message}");
        if let Some(r) = result {
            return r;
        }
    }
    Err("登录超时，请重试".into())
}
#[cfg(windows)]
fn browser(url: &Url) -> Res<()> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<_> = url.as_str().encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::core::w!("open"),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("无法打开系统浏览器".into());
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn browser(url: &Url) -> Res<()> {
    if url.scheme() != "https" {
        return Err("授权地址无效".into());
    }
    let status = std::process::Command::new("/usr/bin/open")
        .arg(url.as_str())
        .status()
        .map_err(|_| "无法打开浏览器")?;
    if status.success() {
        Ok(())
    } else {
        Err("无法打开浏览器".into())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn browser(_: &Url) -> Res<()> {
    Err("需要 Windows 客户端".into())
}

fn models(v: &Value) -> Res<Vec<(String, String)>> {
    let items: Vec<_> = v["models"]
        .as_array()
        .ok_or("无法读取订阅模型列表")?
        .iter()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| {
            let id = m["slug"].as_str()?;
            Some((
                id.to_string(),
                m["display_name"].as_str().unwrap_or(id).to_string(),
            ))
        })
        .collect();
    if items.is_empty() {
        return Err("当前账号没有可用的订阅模型".into());
    }
    Ok(items)
}
fn permissions(token: &Value) -> Res<()> {
    if !field(token, "scope")?
        .split_whitespace()
        .any(|s| s == SCOPE)
    {
        return Err("未获得 ChatGPT 订阅使用权限".into());
    }
    Ok(())
}
fn login(path: &Path, new_account: bool) -> Res<Info> {
    std::fs::create_dir_all(path).map_err(|_| "无法写入登录配置")?;
    let host_file = path.join("host-id");
    let host = if host_file.exists() {
        std::fs::read_to_string(host_file).map_err(|_| BAD)?
    } else {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|_| BAD)?;
        b[6] = (b[6] & 15) | 64;
        b[8] = (b[8] & 63) | 128;
        let hex = format!("{:032x}", u128::from_be_bytes(b));
        let id = format!(
            "urn:uuid:{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        );
        std::fs::write(host_file, &id).map_err(|_| BAD)?;
        id
    };
    let file = path.join("registration.json");
    let saved: Option<Registration> = if new_account {
        None
    } else {
        std::fs::read(&file)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
    };
    let client = saved.as_ref().map_or(DYNAMIC, |r| &r.client);
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| "无法启动登录回调")?;
    let redirect = format!(
        "http://{}/auth/callback",
        listener.local_addr().map_err(|_| BAD)?
    );
    let (state, nonce, verifier) = (random()?, random()?, random()?);
    let mut url = Url::parse("https://auth.openai.com/api/accounts/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", client),
        ("ext_agent_host_id", &host),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        (
            "scope",
            "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
        ),
        ("resource", API),
        ("state", &state),
        ("nonce", &nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", &digest(&verifier)),
    ]);
    if saved.is_none() {
        url.query_pairs_mut()
            .append_pair("agent_name_hint", "旧日酒馆");
    }
    browser(&url)?;
    let (code, issued) = listen(listener, &state, client)?;
    let token: Value = serde_json::from_slice(&form(
        "token",
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &issued),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &redirect),
            ("resource", API),
        ],
    )?)
    .map_err(|_| BAD)?;
    permissions(&token)?;
    let subject = identity(
        field(&token, "id_token")?,
        &get("https://auth.openai.com/.well-known/jwks.json", "")?,
        &issued,
        &nonce,
    )?;
    if saved.as_ref().is_some_and(|r| r.subject != subject) {
        return Err("账号已变更，请选择其他账号登录".into());
    }
    let access = field(&token, "access_token")?.to_owned();
    let info = Info {
        route: format!("chatgpt:{}", random()?),
        models: models(&get("https://api.openai.com/v1/models", &access)?)?,
        first: saved.is_none(),
    };
    let account = Account {
        client: issued.clone(),
        access,
        refresh: field(&token, "refresh_token")?.to_owned(),
        expires: now() + token["expires_in"].as_u64().unwrap_or(3600).min(86400),
        info: Info {
            first: false,
            ..info.clone()
        },
    };
    std::fs::write(
        file,
        serde_json::to_vec(&Registration {
            client: issued,
            subject,
        })
        .map_err(|_| BAD)?,
    )
    .map_err(|_| "无法保存账号注册信息")?;
    let mut guard = ACTIVE.lock().map_err(|_| BAD)?;
    remember(&account)?;
    *guard = Some(account);
    Ok(info)
}

#[tauri::command]
pub fn plan_status() -> Option<Info> {
    ACTIVE.lock().ok()?.as_ref().map(|a| a.info.clone())
}
#[tauri::command]
pub async fn plan_login(app: tauri::AppHandle, new_account: bool) -> Res<Info> {
    let path = app
        .path()
        .app_local_data_dir()
        .map_err(|_| BAD)?
        .join("chatgpt");
    if BUSY.swap(true, Ordering::AcqRel) {
        return Err("登录进行中".into());
    }
    let res = tauri::async_runtime::spawn_blocking(move || login(&path, new_account)).await;
    BUSY.store(false, Ordering::Release);
    res.map_err(|_| BAD)?
}
#[tauri::command]
pub async fn plan_logout() -> Res<()> {
    if BUSY.load(Ordering::Acquire) {
        return Err("登录进行中".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let account = {
            let mut guard = ACTIVE.lock().map_err(|_| BAD)?;
            super::vault::save("plan", None)?;
            guard.take()
        };
        if let Some(a) = account {
            form(
                "revoke",
                &[
                    ("client_id", &a.client),
                    ("token", &a.refresh),
                    ("token_type_hint", "refresh_token"),
                ],
            )
            .map_err(|_| "已退出本机，远端撤销失败，请在 ChatGPT 设置中检查授权")?;
        }
        Ok(())
    })
    .await
    .map_err(|_| BAD)?
}

fn check(info: &Info, base: &str, model: &str) -> Res<()> {
    if info.route != base || !info.models.iter().any(|(id, _)| id == model) {
        return Err(EXPIRED.into());
    }
    Ok(())
}
pub fn validate(base: &str, model: &str) -> Res<()> {
    check(&plan_status().ok_or(EXPIRED)?, base, model)
}

fn access(base: &str, model: &str) -> Res<String> {
    let mut guard = ACTIVE.lock().map_err(|_| BAD)?;
    let a = guard.as_mut().ok_or(EXPIRED)?;
    check(&a.info, base, model)?;
    if a.expires <= now() + 60 {
        let v: Value = serde_json::from_slice(&form(
            "token",
            &[
                ("grant_type", "refresh_token"),
                ("client_id", &a.client),
                ("refresh_token", &a.refresh),
                ("resource", API),
            ],
        )?)
        .map_err(|_| EXPIRED)?;
        if v.get("scope").is_some() {
            permissions(&v)?;
        }
        a.access = field(&v, "access_token")?.to_owned();
        if let Ok(t) = field(&v, "refresh_token") {
            a.refresh = t.to_owned();
            remember(a)?;
        }
        a.expires = now() + v["expires_in"].as_u64().unwrap_or(3600).min(86400);
    }
    Ok(a.access.clone())
}
fn convert(chat: &Value) -> Res<Value> {
    let content = &chat["messages"][1]["content"];
    let input = if let Some(parts) = content.as_array() {
        let mut converted = vec![];
        for part in parts {
            converted.push(match part["type"].as_str() {
                Some("image_url") => {
                    json!({"type":"input_image","image_url":field(&part["image_url"],"url")?})
                }
                Some("text") => json!({"type":"input_text","text":field(part,"text")?}),
                _ => return Err(BAD.into()),
            });
        }
        Value::Array(converted)
    } else {
        json!(content.as_str().ok_or(BAD)?)
    };
    let mut request = json!({"model":field(chat,"model")?,"instructions":field(&chat["messages"][0],"content")?,"input":[{"role":"user","content":input}],"store":false,"stream":true});
    if let Some(level) = chat["reasoning_effort"].as_str() {
        request["reasoning"] = json!({"effort":level});
    }
    Ok(request)
}
fn completed(bytes: &[u8]) -> Res<Value> {
    let mut text = String::new();
    for line in std::str::from_utf8(bytes).map_err(|_| BAD)?.lines() {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        if data.trim() == "[DONE]" {
            break;
        }
        let event: Value = serde_json::from_str(data.trim()).map_err(|_| "订阅响应格式错误")?;
        match event["type"].as_str() {
            Some("response.output_text.delta") => {
                text.push_str(event["delta"].as_str().unwrap_or_default())
            }
            Some("response.completed") => {
                if let Some(output) = event["response"]["output"].as_array() {
                    let final_text: String = output
                        .iter()
                        .filter_map(|i| i["content"].as_array())
                        .flatten()
                        .filter(|p| p["type"] == "output_text")
                        .filter_map(|p| p["text"].as_str())
                        .collect();
                    if !final_text.is_empty() {
                        text = final_text;
                    }
                }
                if text.trim().is_empty() {
                    return Err("模型没有返回文字".into());
                }
                return Ok(
                    json!({"choices":[{"message":{"content":text}}],"usage":event["response"]["usage"]}),
                );
            }
            Some("error" | "response.failed" | "response.incomplete") => {
                return Err("ChatGPT 请求未完成，请检查授权、额度与模型".into())
            }
            _ => {}
        }
    }
    Err("ChatGPT 响应中断".into())
}
pub(super) fn infer(
    base: &str,
    body: &[u8],
    timeout: i32,
    progress: &super::model_api::Progress,
) -> Res<Value> {
    let request = convert(&serde_json::from_slice(body).map_err(|_| BAD)?)?;
    let model = field(&request, "model")?;
    let token = access(base, model)?;
    let bytes = fetch(
        "https://api.openai.com/v1/responses",
        &token,
        "POST",
        &serde_json::to_vec(&request).map_err(|_| BAD)?,
        "application/json",
        timeout,
        progress,
    )?;
    validate(base, model)?;
    completed(&bytes)
}
#[cfg(test)]
#[path = "chatgpt_tests.rs"]
mod tests;
