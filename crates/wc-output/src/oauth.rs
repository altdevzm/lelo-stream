use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OAuthProvider {
    YouTube,
    Facebook,
}

#[derive(Debug, Clone)]
pub struct OAuthResult {
    pub provider: OAuthProvider,
    pub access_token: String,
    pub rtmp_address: Option<String>,
    pub stream_key: Option<String>,
    pub live_chat_or_video_id: Option<String>,
    pub summary: String,
}

/// Launch a real local loopback OAuth2 flow (`http://127.0.0.1:<port>/callback`):
/// 1. Opens the system browser to Google/Facebook OAuth consent using the user's Client ID.
/// 2. Receives `?code=...` on localhost.
/// 3. Exchanges the code for an access token via `curl` and queries YouTube/Facebook Live ingest details.
pub fn run_loopback_oauth_flow(
    provider: OAuthProvider,
    client_id: String,
    client_secret: String,
    on_complete: impl FnOnce(Result<OAuthResult, String>) + Send + 'static,
) -> Result<String, String> {
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return Err("Enter both OAuth Client ID and Client Secret first.".into());
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to bind OAuth loopback port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to read loopback addr: {e}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let auth_url = match provider {
        OAuthProvider::YouTube => format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.force-ssl&access_type=offline&prompt=consent",
            url_encode(client_id.trim()),
            url_encode(&redirect_uri),
        ),
        OAuthProvider::Facebook => format!(
            "https://www.facebook.com/v19.0/dialog/oauth?client_id={}&redirect_uri={}&response_type=code&scope=publish_video,pages_read_engagement",
            url_encode(client_id.trim()),
            url_encode(&redirect_uri),
        ),
    };

    open_system_browser(&auth_url);

    let auth_url_ret = auth_url.clone();
    thread::Builder::new()
        .name("wc-oauth-loopback".into())
        .spawn(move || {
            let _ = listener.set_nonblocking(false);
            let res = accept_and_exchange(listener, provider, &client_id, &client_secret, &redirect_uri);
            on_complete(res);
        })
        .map_err(|e| format!("Failed to spawn OAuth thread: {e}"))?;

    Ok(auth_url_ret)
}

fn accept_and_exchange(
    listener: TcpListener,
    provider: OAuthProvider,
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
) -> Result<OAuthResult, String> {
    let (mut stream, _) = listener
        .accept()
        .map_err(|e| format!("OAuth callback accept failed: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let code = extract_query_param(&req, "code")
        .ok_or_else(|| "OAuth sign-in cancelled or missing authorization code".to_string())?;

    let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html><body style='background:#181a20;color:#fff;font-family:sans-serif;text-align:center;padding:48px'><h2>Sign-in Received</h2><p>You can close this browser tab and return to Lelo Stream.</p></body></html>";
    let _ = stream.write_all(html.as_bytes());
    let _ = stream.flush();

    match provider {
        OAuthProvider::YouTube => {
            let out = Command::new("curl")
                .args([
                    "-sS",
                    "--max-time",
                    "10",
                    "-X",
                    "POST",
                    "https://oauth2.googleapis.com/token",
                    "-d",
                    &format!("code={}", url_encode(&code)),
                    "-d",
                    &format!("client_id={}", url_encode(client_id.trim())),
                    "-d",
                    &format!("client_secret={}", url_encode(client_secret.trim())),
                    "-d",
                    &format!("redirect_uri={}", url_encode(redirect_uri)),
                    "-d",
                    "grant_type=authorization_code",
                ])
                .output()
                .map_err(|e| format!("curl token exchange failed: {e}"))?;
            let json: serde_json::Value = serde_json::from_slice(&out.stdout)
                .map_err(|e| format!("Invalid YouTube OAuth response: {e}"))?;
            let token = json
                .get("access_token")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    json.get("error_description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("YouTube OAuth token exchange rejected")
                        .to_string()
                })?
                .to_string();

            // Fetch active YouTube Live Broadcast & Live Chat ID
            let b_out = Command::new("curl")
                .args([
                    "-sS",
                    "--max-time",
                    "8",
                    "-H",
                    &format!("Authorization: Bearer {token}"),
                    "https://www.googleapis.com/youtube/v3/liveBroadcasts?part=snippet,contentDetails&broadcastStatus=upcoming,active&mine=true",
                ])
                .output()
                .ok();
            let mut chat_id = None;
            if let Some(bo) = b_out {
                if let Ok(bj) = serde_json::from_slice::<serde_json::Value>(&bo.stdout) {
                    chat_id = bj
                        .pointer("/items/0/snippet/liveChatId")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                }
            }

            // Fetch YouTube RTMP stream ingestion key
            let s_out = Command::new("curl")
                .args([
                    "-sS",
                    "--max-time",
                    "8",
                    "-H",
                    &format!("Authorization: Bearer {token}"),
                    "https://www.googleapis.com/youtube/v3/liveStreams?part=cdn&mine=true",
                ])
                .output()
                .ok();
            let mut rtmp_address = Some("rtmp://a.rtmp.youtube.com/live2".to_string());
            let mut stream_key = None;
            if let Some(so) = s_out {
                if let Ok(sj) = serde_json::from_slice::<serde_json::Value>(&so.stdout) {
                    if let Some(addr) = sj.pointer("/items/0/cdn/ingestionInfo/ingestionAddress").and_then(|v| v.as_str()) {
                        rtmp_address = Some(addr.to_string());
                    }
                    if let Some(k) = sj.pointer("/items/0/cdn/ingestionInfo/streamName").and_then(|v| v.as_str()) {
                        stream_key = Some(k.to_string());
                    }
                }
            }

            Ok(OAuthResult {
                provider,
                access_token: token,
                rtmp_address,
                stream_key: stream_key.clone(),
                live_chat_or_video_id: chat_id.clone(),
                summary: format!(
                    "YouTube OAuth connected (stream key: {}, live chat: {})",
                    if stream_key.is_some() { "fetched" } else { "none active" },
                    if chat_id.is_some() { "fetched" } else { "none active" }
                ),
            })
        }
        OAuthProvider::Facebook => {
            let url = format!(
                "https://graph.facebook.com/v19.0/oauth/access_token?client_id={}&redirect_uri={}&client_secret={}&code={}",
                url_encode(client_id.trim()),
                url_encode(redirect_uri),
                url_encode(client_secret.trim()),
                url_encode(&code),
            );
            let out = Command::new("curl")
                .args(["-sS", "--max-time", "10", &url])
                .output()
                .map_err(|e| format!("curl Facebook token exchange failed: {e}"))?;
            let json: serde_json::Value = serde_json::from_slice(&out.stdout)
                .map_err(|e| format!("Invalid Facebook OAuth response: {e}"))?;
            let token = json
                .get("access_token")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    json.pointer("/error/message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Facebook OAuth token exchange rejected")
                        .to_string()
                })?
                .to_string();

            Ok(OAuthResult {
                provider,
                access_token: token,
                rtmp_address: Some("rtmps://live-api-s.facebook.com:443/rtmp/".into()),
                stream_key: None,
                live_chat_or_video_id: None,
                summary: "Facebook OAuth connected — access token stored for Live & Audience Hub".into(),
            })
        }
    }
}

pub fn extract_query_param(http_request: &str, key: &str) -> Option<String> {
    let first_line = http_request.lines().next()?;
    let path = first_line.split_whitespace().nth(1)?;
    let query = path.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn open_system_browser(url: &str) {
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_query_param_parser_extracts_code() {
        let req = "GET /callback?state=xyz&code=4%2F0AfJohX_TEST_CODE&scope=yt HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert_eq!(
            extract_query_param(req, "code").as_deref(),
            Some("4%2F0AfJohX_TEST_CODE")
        );
    }
}
