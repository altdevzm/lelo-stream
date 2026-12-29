use chrono::Local;
use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::RwLock;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct StageDisplayState {
    pub current_title: String,
    pub current_section: String,
    pub current_body: String,
    pub current_reference: String,
    pub next_label: String,
    pub next_body: String,
    pub upcoming_service_item: String,
    pub speaker_notes: String,
    pub live_active: bool,
    pub blanked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChurchRemoteCommand {
    PrevSlide,
    NextSlide,
    SendPreviewLive,
    ToggleBlank,
    ClearOutput,
    RestoreOutput,
}

/// Embedded LAN HTTP server providing:
/// - `/stage`: Dedicated Stage Display (NEVER appears on public livestream!)
/// - `/remote`: Touchscreen Remote Control for tablets/phones on the church Wi-Fi
pub struct ChurchRemoteServer {
    running: Arc<AtomicBool>,
    pub stage_url: String,
    pub remote_url: String,
    stage_state: Arc<RwLock<StageDisplayState>>,
    cmd_rx: Receiver<ChurchRemoteCommand>,
    handle: Option<thread::JoinHandle<()>>,
}

impl ChurchRemoteServer {
    pub fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("0.0.0.0:0")
            .map_err(|e| format!("Failed to start Church Stage/Remote server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to read port: {e}"))?
            .port();
        let _ = listener.set_nonblocking(true);

        let ip = detect_lan_ip().unwrap_or_else(|| "127.0.0.1".into());
        let stage_url = format!("http://{ip}:{port}/stage");
        let remote_url = format!("http://{ip}:{port}/remote");

        let running = Arc::new(AtomicBool::new(true));
        let stage_state = Arc::new(RwLock::new(StageDisplayState::default()));
        let (cmd_tx, cmd_rx) = bounded(64);

        let run_t = running.clone();
        let st_t = stage_state.clone();
        let handle = thread::Builder::new()
            .name("wc-church-remote-http".into())
            .spawn(move || {
                while run_t.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let s = st_t.clone();
                            let tx = cmd_tx.clone();
                            let _ = thread::spawn(move || handle_http(stream, s, tx));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(20));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        Ok(Self {
            running,
            stage_url,
            remote_url,
            stage_state,
            cmd_rx,
            handle: Some(handle),
        })
    }

    pub fn update_stage(&self, st: StageDisplayState) {
        *self.stage_state.write() = st;
    }

    pub fn poll_commands(&self) -> Vec<ChurchRemoteCommand> {
        let mut out = Vec::new();
        while let Ok(c) = self.cmd_rx.try_recv() {
            out.push(c);
        }
        out
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ChurchRemoteServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_http(
    mut stream: TcpStream,
    state: Arc<RwLock<StageDisplayState>>,
    tx: Sender<ChurchRemoteCommand>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf).unwrap_or(0);
    if n == 0 {
        return;
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("/");

    if path == "/api/stage" {
        let s = state.read().clone();
        let clock = Local::now().format("%H:%M:%S").to_string();
        let json = format!(
            r#"{{"clock":"{}","title":"{}","section":"{}","body":"{}","reference":"{}","next_label":"{}","next_body":"{}","upcoming":"{}","notes":"{}","live":{},"blanked":{}}}"#,
            esc(&clock),
            esc(&s.current_title),
            esc(&s.current_section),
            esc(&s.current_body),
            esc(&s.current_reference),
            esc(&s.next_label),
            esc(&s.next_body),
            esc(&s.upcoming_service_item),
            esc(&s.speaker_notes),
            s.live_active,
            s.blanked
        );
        send_resp(&mut stream, "application/json", &json);
        return;
    }

    if let Some(cmd_name) = path.strip_prefix("/api/cmd/") {
        let cmd = match cmd_name {
            "prev" => Some(ChurchRemoteCommand::PrevSlide),
            "next" => Some(ChurchRemoteCommand::NextSlide),
            "live" => Some(ChurchRemoteCommand::SendPreviewLive),
            "blank" => Some(ChurchRemoteCommand::ToggleBlank),
            "clear" => Some(ChurchRemoteCommand::ClearOutput),
            "restore" => Some(ChurchRemoteCommand::RestoreOutput),
            _ => None,
        };
        if let Some(c) = cmd {
            let _ = tx.try_send(c);
        }
        send_resp(&mut stream, "application/json", r#"{"ok":true}"#);
        return;
    }

    if path == "/stage" {
        send_resp(&mut stream, "text/html; charset=utf-8", STAGE_HTML);
        return;
    }

    send_resp(&mut stream, "text/html; charset=utf-8", REMOTE_HTML);
}

fn send_resp(stream: &mut TcpStream, ctype: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "")
}

fn detect_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

const STAGE_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Church Stage Display</title>
<style>body{margin:0;background:#080a0f;color:#fff;font-family:sans-serif;padding:24px;display:flex;flex-direction:column;height:100vh;box-sizing:border-box}
.top{display:flex;justify-content:space-between;border-bottom:2px solid #df9b08;padding-bottom:10px;font-size:22px;color:#df9b08}
.cur{flex:1;display:flex;flex-direction:column;justify-content:center;font-size:48px;line-height:1.3;white-space:pre-line;padding:18px 0}
.nxt{border-top:1px solid #333;padding-top:12px;color:#9aa4ba;font-size:26px;white-space:pre-line}
.notes{margin-top:10px;color:#f5c84c;font-size:20px}</style></head>
<body><div class="top"><span id="hdr">STAGE DISPLAY</span><span id="clk">--:--:--</span></div>
<div class="cur" id="cur">Waiting for live slide...</div>
<div class="nxt"><b>NEXT:</b> <span id="nxt">-</span></div>
<div class="notes" id="notes"></div>
<script>setInterval(async()=>{try{const d=await (await fetch('/api/stage')).json();
document.getElementById('clk').textContent=d.clock;
document.getElementById('hdr').textContent=(d.live?'LIVE · ':'PREVIEW · ')+(d.title||'STAGE DISPLAY')+(d.section?' ('+d.section+')':'');
document.getElementById('cur').textContent=d.blanked?'[BLANKED]':(d.body||'—');
document.getElementById('nxt').textContent=(d.next_label?d.next_label+': ':'')+(d.next_body||d.upcoming||'End of item');
document.getElementById('notes').textContent=d.notes?('NOTES: '+d.notes):'';}catch(e){}},400);</script></body></html>"#;

const REMOTE_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Church Remote</title>
<style>body{margin:0;background:#14171f;color:#fff;font-family:sans-serif;padding:16px}
h2{color:#df9b08;margin:0 0 12px}.box{background:#1f2430;padding:14px;border-radius:8px;margin-bottom:14px;white-space:pre-line;min-height:80px}
.grid{display:grid;grid-template-columns:1fr 1fr;gap:12px}
button{padding:20px;font-size:20px;font-weight:bold;border:none;border-radius:8px;background:#2b3142;color:#fff}
button.gold{background:#df9b08;color:#111}button.red{background:#c9302c}</style></head>
<body><h2>Church Presentation Remote</h2>
<div class="box" id="cur">Connecting...</div>
<div class="grid">
<button onclick="c('prev')">◀ PREVIOUS</button><button class="gold" onclick="c('next')">NEXT ▶</button>
<button class="gold" onclick="c('live')">SEND TO LIVE</button><button onclick="c('blank')">BLANK</button>
<button class="red" onclick="c('clear')">CLEAR</button><button onclick="c('restore')">RESTORE</button>
</div><script>function c(x){fetch('/api/cmd/'+x)}
setInterval(async()=>{try{const d=await (await fetch('/api/stage')).json();
document.getElementById('cur').textContent=(d.title?d.title+'\n':'')+(d.body||'No active slide');}catch(e){}},600);</script></body></html>"#;
