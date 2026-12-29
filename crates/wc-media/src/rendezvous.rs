use crate::frame::VideoFrame;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Real Browser-to-Studio Rendezvous Guest Ingest Server:
/// Serves an interactive HTML5 `getUserMedia()` guest camera page on `http://<LAN-IP>:<port>/guest/<session_id>`
/// and receives real JPEG camera frames from remote guests' browsers into live studio `VideoFrame`s!
pub struct RendezvousServer {
    running: Arc<AtomicBool>,
    pub port: u16,
    pub invite_url: String,
    guest_frames: Arc<RwLock<HashMap<String, VideoFrame>>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl RendezvousServer {
    pub fn start(session_id: &str) -> Result<Self, String> {
        let listener = TcpListener::bind("0.0.0.0:0")
            .map_err(|e| format!("Failed to start Rendezvous server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to get Rendezvous port: {e}"))?
            .port();
        let _ = listener.set_nonblocking(true);

        let lan_ip = detect_lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());
        let invite_url = format!("http://{lan_ip}:{port}/guest/{session_id}");
        let running = Arc::new(AtomicBool::new(true));
        let guest_frames: Arc<RwLock<HashMap<String, VideoFrame>>> =
            Arc::new(RwLock::new(HashMap::new()));

        let run_t = running.clone();
        let frames_t = guest_frames.clone();
        let sess = session_id.to_string();

        let handle = thread::Builder::new()
            .name("wc-rendezvous-http".into())
            .spawn(move || {
                while run_t.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let f = frames_t.clone();
                            let s = sess.clone();
                            let _ = thread::spawn(move || handle_client(stream, &s, f));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(20));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| format!("Failed to spawn Rendezvous thread: {e}"))?;

        Ok(Self {
            running,
            port,
            invite_url,
            guest_frames,
            handle: Some(handle),
        })
    }

    pub fn active_guests(&self) -> Vec<String> {
        let now = Instant::now();
        self.guest_frames
            .read()
            .iter()
            .filter(|(_, f)| now.duration_since(f.captured_at) < Duration::from_secs(10))
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub fn latest_guest_frame(&self, guest_name: &str) -> Option<VideoFrame> {
        self.guest_frames.read().get(guest_name).cloned()
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for RendezvousServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_client(
    mut stream: TcpStream,
    session_id: &str,
    frames: Arc<RwLock<HashMap<String, VideoFrame>>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut header_buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 2048];
    let mut header_end = None;

    while header_buf.len() < 16384 {
        match stream.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                header_buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_header_end(&header_buf) {
                    header_end = Some(pos);
                    break;
                }
            }
        }
    }
    let Some(hend) = header_end else { return; };
    let head = String::from_utf8_lossy(&header_buf[..hend]).to_string();
    let first = head.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    if method == "GET" && path.starts_with("/guest/") {
        let html = build_guest_html(session_id);
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            html.len(),
            html
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "POST" && path.starts_with("/ingest/") {
        let content_len = head
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                if k.eq_ignore_ascii_case("content-length") {
                    v.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0)
            .min(2 * 1024 * 1024);

        let mut body = header_buf[hend..].to_vec();
        while body.len() < content_len {
            let need = (content_len - body.len()).min(tmp.len());
            match stream.read(&mut tmp[..need]) {
                Ok(0) | Err(_) => break,
                Ok(n) => body.extend_from_slice(&tmp[..n]),
            }
        }

        let guest = path
            .trim_start_matches("/ingest/")
            .split('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("RemoteGuest")
            .to_string();

        if let Ok(img) = image::load_from_memory(&body) {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut map = frames.write();
            let seq = map.get(&guest).map(|f| f.sequence + 1).unwrap_or(1);
            map.insert(
                guest,
                VideoFrame {
                    width: w,
                    height: h,
                    rgba: Arc::new(rgba.into_raw()),
                    pts_secs: 0.0,
                    captured_at: Instant::now(),
                    sequence: seq,
                },
            );
        }

        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK");
        return;
    }

    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
}

fn detect_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

fn build_guest_html(session_id: &str) -> String {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>Lelo Stream Remote Guest</title>
<style>body{{background:#181a20;color:#fff;font-family:sans-serif;text-align:center;padding:24px}}
video{{width:min(640px,92vw);border:2px solid #df9b08;border-radius:6px;background:#000}}
input,button{{padding:8px 14px;margin:6px;border-radius:4px;border:1px solid #444;background:#262932;color:#fff}}
button{{background:#df9b08;color:#111;font-weight:bold;cursor:pointer}}</style></head>
<body><h2>Lelo Stream Remote Guest Session: {session_id}</h2>
<p><input id="name" value="Guest1" placeholder="Your Name"><button onclick="start()">Join Studio Camera</button></p>
<video id="v" autoplay playsinline muted></video><p id="st">Ready to connect</p>
<script>
async function start(){{
  const name = encodeURIComponent(document.getElementById('name').value || 'Guest1');
  const stream = await navigator.mediaDevices.getUserMedia({{video:{{width:640,height:360}},audio:false}});
  const v = document.getElementById('v'); v.srcObject = stream;
  const c = document.createElement('canvas'); c.width = 640; c.height = 360;
  const ctx = c.getContext('2d');
  document.getElementById('st').textContent = 'LIVE — streaming camera to studio...';
  setInterval(()=>{{
    ctx.drawImage(v,0,0,640,360);
    c.toBlob(b=>{{ if(b) fetch('/ingest/'+name,{{method:'POST',body:b}}).catch(()=>{{}}); }}, 'image/jpeg', 0.72);
  }}, 120);
}}
</script></body></html>"#
    )
}
