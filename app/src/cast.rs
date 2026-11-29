//! „Zuschauen“: Bild und Ton des eigenen Streams an eingeladene Freunde weiterleiten (über den OVERLIME-Server).
//! Die Daten der Konsole werden unverändert durchgereicht, nichts wird neu berechnet oder gespeichert.
//! Oberfläche steht in `cast_ui.rs`.

use crate::ffi::Stream;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::Message;

const AUTH_PREFIX: &[u8] = b"overlime-voice-v1";
const KIND_VIDEO: u8 = 2;
const MAX_PACKET: usize = 2 * 1024 * 1024;

type Ws = tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>;

fn timeouts(ws: &mut Ws, read_ms: u64) {
    let read = Some(Duration::from_millis(read_ms));
    let write = Some(Duration::from_secs(3));
    match ws.get_mut() {
        MaybeTlsStream::Plain(s) => {
            let _ = s.set_read_timeout(read);
            let _ = s.set_write_timeout(write);
            let _ = s.set_nodelay(true);
        }
        MaybeTlsStream::Rustls(s) => {
            let _ = s.sock.set_read_timeout(read);
            let _ = s.sock.set_write_timeout(write);
            let _ = s.sock.set_nodelay(true);
        }
        _ => {}
    }
}

fn is_timeout(e: &tungstenite::Error) -> bool {
    matches!(e, tungstenite::Error::Io(io) if matches!(io.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

/// Verbindet und meldet sich mit demselben Schlüssel wie der Sprachchat an.
fn connect(server: &str, secret: &[u8; 32], name: &str, mode: &str, host: &str, stop: &AtomicBool) -> Result<Ws, String> {
    let (mut ws, _) = tungstenite::connect(server).map_err(|e| format!("Keine Verbindung zum Server ({e})"))?;
    timeouts(&mut ws, 20);
    let key = SigningKey::from_bytes(secret);
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(10) && !stop.load(Ordering::Relaxed) {
        match ws.read() {
            Ok(Message::Text(t)) => {
                let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                match v["t"].as_str() {
                    Some("hello") => {
                        let nonce = v["nonce"].as_str().and_then(|n| B64.decode(n).ok()).ok_or("Ungültige Antwort vom Server")?;
                        let mut msg = AUTH_PREFIX.to_vec();
                        msg.extend_from_slice(&nonce);
                        let sig = key.sign(&msg);
                        let auth = json!({ "t": "auth", "pub": B64.encode(key.verifying_key().to_bytes()), "sig": B64.encode(sig.to_bytes()), "name": name, "mode": mode, "host": host });
                        ws.send(Message::Text(auth.to_string())).map_err(|e| e.to_string())?;
                    }
                    Some("ok") => return Ok(ws),
                    Some("error") => return Err(v["msg"].as_str().unwrap_or("Fehler").to_string()),
                    _ => {}
                }
            }
            Ok(_) => {}
            Err(e) if is_timeout(&e) => {}
            Err(e) => return Err(format!("Verbindung zum Server verloren ({e})")),
        }
    }
    Err("Der Server antwortet nicht. Ist er schon auf dem neuen Stand?".to_string())
}

#[derive(Default)]
pub struct HostState {
    /// (Code, Name) der Zuschauer, die gerade zuschauen
    pub viewers: Vec<(String, String)>,
    pub error: String,
    pub ended: bool,
}

/// Gastgeber: läuft neben dem eigenen Stream.
pub struct Host {
    stop: Arc<AtomicBool>,
    allowed: Arc<Mutex<HashSet<String>>>,
    pub state: Arc<Mutex<HostState>>,
    pub sent_bytes: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Host {
    pub fn start(stream: Arc<Stream>, server: &str, secret: [u8; 32], name: &str) -> Host {
        let stop = Arc::new(AtomicBool::new(false));
        let allowed: Arc<Mutex<HashSet<String>>> = Arc::default();
        let state: Arc<Mutex<HostState>> = Arc::default();
        let sent_bytes = Arc::new(AtomicU64::new(0));
        let (s, a, st, sent) = (stop.clone(), allowed.clone(), state.clone(), sent_bytes.clone());
        let (server, name) = (server.to_string(), name.to_string());
        let thread = std::thread::spawn(move || {
            if let Err(e) = host_loop(&stream, &server, &secret, &name, &s, &a, &st, &sent) {
                st.lock().unwrap().error = e;
            }
            stream.cast_enable(false);
            let mut g = st.lock().unwrap();
            g.ended = true;
            g.viewers.clear();
        });
        Host { stop, allowed, state, sent_bytes, thread: Some(thread) }
    }

    pub fn allowed(&self) -> HashSet<String> {
        self.allowed.lock().unwrap().clone()
    }

    pub fn set_allowed(&self, id: &str, on: bool) {
        let mut a = self.allowed.lock().unwrap();
        if on {
            a.insert(id.to_string());
        } else {
            a.remove(id);
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn host_loop(stream: &Arc<Stream>, server: &str, secret: &[u8; 32], name: &str, stop: &AtomicBool, allowed: &Mutex<HashSet<String>>, state: &Mutex<HostState>, sent: &AtomicU64) -> Result<(), String> {
    let mut ws = connect(server, secret, name, "cast", "", stop)?;
    timeouts(&mut ws, 2);
    let mut told: HashSet<String> = HashSet::new();
    let mut packet = vec![0u8; MAX_PACKET];
    let mut active = false;
    let mut last_video = Instant::now();
    let mut last_key = Instant::now() - Duration::from_secs(10);
    let mut last_ping = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let now_allowed = allowed.lock().unwrap().clone();
        if now_allowed != told {
            told = now_allowed;
            ws.send(Message::Text(json!({ "t": "allow", "ids": told.iter().collect::<Vec<_>>() }).to_string())).map_err(|e| e.to_string())?;
        }
        // Pakete nur einsammeln, solange jemand zuschaut
        let watching = !state.lock().unwrap().viewers.is_empty();
        if watching != active {
            active = watching;
            stream.cast_enable(active);
            last_video = Instant::now();
            if active {
                stream.cast_request_key();
                last_key = Instant::now();
            }
        }
        let mut any = false;
        for _ in 0..40 {
            let n = stream.cast_pop(&mut packet);
            if n == 0 {
                break;
            }
            any = true;
            if packet[0] == KIND_VIDEO {
                last_video = Instant::now();
            }
            sent.fetch_add(n as u64, Ordering::Relaxed);
            ws.send(Message::Binary(packet[..n].to_vec())).map_err(|e| format!("Übertragung abgebrochen ({e})"))?;
        }
        // Kam länger kein Bild durch (Stau), ein neues vollständiges Bild anfordern
        if active && last_video.elapsed() > Duration::from_secs(1) && last_key.elapsed() > Duration::from_secs(1) {
            stream.cast_request_key();
            last_key = Instant::now();
        }
        if last_ping.elapsed() > Duration::from_secs(15) {
            last_ping = Instant::now();
            ws.send(Message::Text(json!({ "t": "ping" }).to_string())).map_err(|e| e.to_string())?;
        }
        match ws.read() {
            Ok(Message::Text(t)) => {
                let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                match v["t"].as_str() {
                    Some("viewers") => {
                        let list = v["list"].as_array().map(|a| a.iter().filter_map(|x| Some((x["id"].as_str()?.to_string(), x["name"].as_str().unwrap_or("").to_string()))).collect()).unwrap_or_default();
                        state.lock().unwrap().viewers = list;
                    }
                    Some("key") if active && last_key.elapsed() > Duration::from_millis(700) => {
                        stream.cast_request_key();
                        last_key = Instant::now();
                    }
                    Some("error") => return Err(v["msg"].as_str().unwrap_or("Fehler").to_string()),
                    _ => {}
                }
            }
            Ok(Message::Close(_)) => return Err("Der Server hat die Übertragung beendet".to_string()),
            Ok(_) => {}
            Err(e) if is_timeout(&e) => {}
            Err(e) => return Err(format!("Verbindung zum Server verloren ({e})")),
        }
        if !any {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let _ = ws.close(None);
    Ok(())
}

#[derive(Default)]
pub struct WatchState {
    /// Decoder, sobald das erste Bild unterwegs ist
    pub stream: Option<Arc<Stream>>,
    pub host_name: String,
    pub error: String,
    pub ended: bool,
}

/// Zuschauer: empfängt und decodiert.
pub struct Watch {
    stop: Arc<AtomicBool>,
    pub state: Arc<Mutex<WatchState>>,
    pub recv_bytes: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watch {
    pub fn start(server: &str, secret: [u8; 32], name: &str, host_id: &str, hw_decode: bool) -> Watch {
        let stop = Arc::new(AtomicBool::new(false));
        let state: Arc<Mutex<WatchState>> = Arc::default();
        let recv_bytes = Arc::new(AtomicU64::new(0));
        let (s, st, rb) = (stop.clone(), state.clone(), recv_bytes.clone());
        let (server, name, host_id) = (server.to_string(), name.to_string(), host_id.to_string());
        let thread = std::thread::spawn(move || {
            if let Err(e) = watch_loop(&server, &secret, &name, &host_id, hw_decode, &s, &st, &rb) {
                st.lock().unwrap().error = e;
            }
            st.lock().unwrap().ended = true;
        });
        Watch { stop, state, recv_bytes, thread: Some(thread) }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn watch_loop(server: &str, secret: &[u8; 32], name: &str, host_id: &str, hw_decode: bool, stop: &AtomicBool, state: &Mutex<WatchState>, recv: &AtomicU64) -> Result<(), String> {
    let mut ws = connect(server, secret, name, "watch", host_id, stop)?;
    timeouts(&mut ws, 20);
    let mut decoder: Option<Arc<Stream>> = None;
    let mut audio_header: Option<Vec<u8>> = None;
    let mut last_ping = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if last_ping.elapsed() > Duration::from_secs(15) {
            last_ping = Instant::now();
            ws.send(Message::Text(json!({ "t": "ping" }).to_string())).map_err(|e| e.to_string())?;
        }
        match ws.read() {
            Ok(Message::Binary(d)) => {
                if d.len() < 3 || d.len() > MAX_PACKET {
                    continue;
                }
                recv.fetch_add(d.len() as u64, Ordering::Relaxed);
                let (kind, flags, data) = (d[0], d[1], &d[2..]);
                if kind == 4 {
                    audio_header = Some(data.to_vec());
                }
                if decoder.is_none() && kind == KIND_VIDEO {
                    // Der erste Videoblock sagt, welcher Codec gebraucht wird
                    let s = Arc::new(Stream::viewer(flags & 2 != 0, hw_decode).ok_or("Video-Decoder konnte nicht gestartet werden")?);
                    if let Some(h) = &audio_header {
                        s.view_push(4, h);
                    }
                    state.lock().unwrap().stream = Some(s.clone());
                    decoder = Some(s);
                }
                if let Some(s) = &decoder {
                    s.view_push(kind, data);
                }
            }
            Ok(Message::Text(t)) => {
                let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                match v["t"].as_str() {
                    Some("end") => return Err("Die Übertragung wurde beendet".to_string()),
                    Some("error") => return Err(v["msg"].as_str().unwrap_or("Fehler").to_string()),
                    _ => {}
                }
            }
            Ok(Message::Close(_)) => return Err("Die Übertragung wurde beendet".to_string()),
            Ok(_) => {}
            Err(e) if is_timeout(&e) => {}
            Err(e) => return Err(format!("Verbindung zum Server verloren ({e})")),
        }
    }
    let _ = ws.close(None);
    Ok(())
}

/// Selbsttest ohne Konsole gegen einen lokal laufenden Server (ws://127.0.0.1:8787).
/// Eingabe: H.264-Datei mit Trennzeichen vor jedem Bild (x264: aud=1).
pub fn selftest(file: &str) -> bool {
    let server_env = std::env::var("OL_CAST_SERVER").unwrap_or_else(|_| "ws://127.0.0.1:8787".to_string());
    #[allow(non_snake_case)]
    let SERVER: &str = &server_env;
    let Ok(raw) = std::fs::read(file) else {
        println!("Eingabe fehlt");
        return false;
    };
    // an den Trennzeichen in einzelne Bilder zerlegen
    // H.264: Trennzeichen Art 9, HEVC: Art 35
    let aud: [u8; 5] = if file.ends_with(".h265") { [0, 0, 0, 1, 0x46] } else { [0, 0, 0, 1, 9] };
    let mut cuts: Vec<usize> = raw.windows(5).enumerate().filter(|(_, w)| *w == aud).map(|(i, _)| i).collect();
    cuts.push(raw.len());
    let frames: Vec<&[u8]> = cuts.windows(2).map(|w| &raw[w[0]..w[1]]).collect();
    println!("Testvideo: {} Bilder", frames.len());

    let host_secret = crate::voice::new_secret();
    let view_secret = crate::voice::new_secret();
    let other_secret = crate::voice::new_secret();
    let host_id = crate::voice::id_from_secret(&host_secret);
    let view_id = crate::voice::id_from_secret(&view_secret);

    let Some(source) = Stream::viewer(file.ends_with(".h265"), false).map(Arc::new) else { return false };
    // Ton-Kopf: 2 Kanäle, 16 Bit, 48 kHz, 960 Werte je Paket (Netzwerk-Reihenfolge wie bei der Konsole)
    let mut head = vec![2u8, 16];
    head.extend_from_slice(&48000u32.to_be_bytes());
    head.extend_from_slice(&960u32.to_be_bytes());
    head.extend_from_slice(&0u32.to_be_bytes());
    source.cast_test_feed(4, &head);
    let host = Host::start(source.clone(), SERVER, host_secret, "Gastgeber");
    host.set_allowed(&view_id, true);
    std::thread::sleep(Duration::from_millis(600));

    let stranger = Watch::start(SERVER, other_secret, "Fremder", &host_id, false);
    let watch = Watch::start(SERVER, view_secret, "Zuschauer", &host_id, false);
    let t0 = Instant::now();
    while host.state.lock().unwrap().viewers.is_empty() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(200));

    let mut tone = Vec::new();
    {
        extern "C" {
            fn ol_opus_enc_new() -> *mut std::ffi::c_void;
            fn ol_opus_enc(e: *mut std::ffi::c_void, pcm: *const i16, frame: i32, out: *mut u8, cap: i32) -> i32;
            fn ol_opus_enc_free(e: *mut std::ffi::c_void);
        }
        let pcm: Vec<i16> = (0..960).map(|i| ((i as f32 * 0.0576).sin() * 6000.0) as i16).collect();
        let mut out = vec![0u8; 400];
        unsafe {
            let e = ol_opus_enc_new();
            let n = ol_opus_enc(e, pcm.as_ptr(), 960, out.as_mut_ptr(), 400);
            ol_opus_enc_free(e);
            if n > 0 {
                tone = out[..n as usize].to_vec();
            }
        }
    }
    // Bilder im Takt von etwa 60 je Sekunde einspeisen, dazu Ton
    let mut buf = Vec::new();
    let mut shown = 0usize;
    let mut size = (0, 0);
    for (i, f) in frames.iter().enumerate() {
        source.cast_test_feed(2, f);
        if i % 2 == 0 && !tone.is_empty() {
            source.cast_test_feed(3, &tone);
        }
        let st = watch.state.lock().unwrap().stream.clone();
        if let Some(s) = st {
            if let Some(sz) = s.take_nv12(&mut buf) {
                shown += 1;
                size = sz;
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    std::thread::sleep(Duration::from_millis(800));
    let (decoded, audio) = match watch.state.lock().unwrap().stream.as_ref() {
        Some(s) => (s.status().3, s.audio_total()),
        None => (0, 0),
    };
    let sent = host.sent_bytes.load(Ordering::Relaxed);
    let got = watch.recv_bytes.load(Ordering::Relaxed);
    let stranger_err = stranger.state.lock().unwrap().error.clone();
    let stranger_got = stranger.recv_bytes.load(Ordering::Relaxed);
    println!("gesendet {sent} Byte, empfangen {got} Byte, Bilder decodiert {decoded}, angezeigt {shown} ({}x{}), Ton-Werte {audio}", size.0, size.1);
    println!("Nicht eingeladen: \"{stranger_err}\", empfangen {stranger_got} Byte");
    // Freigabe entziehen: der Zuschauer muss rausfliegen
    host.set_allowed(&view_id, false);
    std::thread::sleep(Duration::from_millis(900));
    let kicked = watch.state.lock().unwrap().ended;
    println!("Nach Entzug beendet: {kicked}");
    let ok = decoded as usize > frames.len() / 2 && audio > 48000 && stranger_got == 0 && stranger_err.contains("nicht eingeladen") && kicked;
    println!("{}", if ok { "BESTANDEN" } else { "NICHT BESTANDEN" });
    drop(watch);
    drop(stranger);
    drop(host);
    ok
}
