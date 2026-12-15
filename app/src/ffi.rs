//! Rohe Anbindung an overlime_core (C) + sichere Hüllen.
use std::ffi::{c_char, c_int, CStr, CString};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OlRegistered {
    pub target: c_int,
    pub ps5: c_int,
    pub nickname: [c_char; 0x20],
    pub rp_regist_key: [u8; 16],
    pub rp_key: [u8; 16],
    pub rp_key_type: u32,
}

#[repr(C)]
pub struct OlStreamParams {
    pub host: [c_char; 128],
    pub ps5: c_int,
    pub rp_regist_key: [u8; 16],
    pub rp_key: [u8; 16],
    pub width: c_int,
    pub height: c_int,
    pub fps: c_int,
    pub bitrate_kbps: c_int,
    pub codec: c_int,
    pub hw_decode: c_int,
    pub enable_dualsense: c_int,
    /// Nur für Verbindungen über PSN, sonst Null
    pub psn_token: *const c_char,
    pub psn_uid: [u8; 32],
    pub psn_account_id: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OlPsnDevice {
    pub ps5: c_int,
    pub name: [c_char; 32],
    pub uid: [u8; 32],
}

/// Daten für eine Verbindung von unterwegs.
pub struct PsnLink {
    pub token: String,
    pub uid: [u8; 32],
    pub account_id: [u8; 8],
}

#[repr(C)]
pub struct OlStatus {
    pub state: c_int,
    pub quit_error: c_int,
    pub message: [c_char; 256],
    pub frames_decoded: u64,
    pub width: c_int,
    pub height: c_int,
    pub audio_rate: u32,
    pub audio_channels: u32,
    pub frames_lost: i32,
    pub audio_total: u64,
    pub rtt_us: u64,
    pub decode_ms: f32,
    pub bitrate_kbps: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct OlInputEx {
    pub buttons: u32,
    pub l2: u8,
    pub r2: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
    pub touch_down: [c_int; 2],
    pub touch_x: [f32; 2],
    pub touch_y: [f32; 2],
    pub has_motion: c_int,
    pub gyro: [f32; 3],
    pub accel: [f32; 3],
    pub ts_us: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct OlCtrlEvents {
    pub trigger_new: c_int,
    pub type_left: u8,
    pub type_right: u8,
    pub left: [u8; 10],
    pub right: [u8; 10],
    pub led_new: c_int,
    pub led: [u8; 3],
    pub player_new: c_int,
    pub player: u8,
    pub intensity_new: c_int,
    pub intensity: u8,
}

#[repr(C)]
pub struct OlStream {
    _private: [u8; 0],
}

extern "C" {
    fn ol_psn_duid(out: *mut c_char, out_size: usize) -> c_int;
    fn ol_psn_wstest(host: *const c_char);
    fn ol_stream_cant_display(s: *mut OlStream) -> c_int;
    fn ol_stream_pin_take(s: *mut OlStream) -> c_int;
    fn ol_stream_set_pin(s: *mut OlStream, digits: *const c_char) -> c_int;
    fn ol_cast_enable(s: *mut OlStream, on: c_int);
    fn ol_cast_pop(s: *mut OlStream, out: *mut u8, cap: usize) -> usize;
    fn ol_cast_request_key(s: *mut OlStream);
    fn ol_view_start(hevc: c_int, hw_decode: c_int) -> *mut OlStream;
    fn ol_view_push(s: *mut OlStream, kind: c_int, data: *const u8, len: usize);
    fn ol_view_stop(s: *mut OlStream);
    fn ol_cast_test_feed(s: *mut OlStream, kind: c_int, data: *mut u8, len: usize);
    fn ol_psn_list(token: *const c_char, out: *mut OlPsnDevice, max: c_int, err: *mut c_char, err_size: usize) -> c_int;
    pub fn chiaki_lib_init() -> c_int;
    pub fn ol_init();
    pub fn ol_log_take(buf: *mut c_char, size: usize) -> usize;
    pub fn ol_register(
        host: *const c_char,
        system_version: *const c_char,
        ps5: c_int,
        account_id: *const u8,
        pin: u32,
        out: *mut OlRegistered,
        err: *mut c_char,
        err_size: usize,
        timeout_ms: c_int,
    ) -> c_int;
    pub fn ol_stream_start(p: *const OlStreamParams, err: *mut c_char, err_size: usize) -> *mut OlStream;
    pub fn ol_stream_status(s: *mut OlStream, out: *mut OlStatus);
    pub fn ol_stream_take_frame(s: *mut OlStream, buf: *mut u8, size: usize, w: *mut c_int, h: *mut c_int) -> c_int;
    pub fn ol_stream_take_nv12(s: *mut OlStream, buf: *mut u8, size: usize, w: *mut c_int, h: *mut c_int) -> c_int;
    pub fn ol_stream_set_rgba(s: *mut OlStream, on: c_int);
    pub fn ol_stream_take_audio(s: *mut OlStream, buf: *mut i16, max: usize) -> usize;
    pub fn ol_stream_set_input(s: *mut OlStream, buttons: u32, l2: u8, r2: u8, lx: i16, ly: i16, rx: i16, ry: i16);
    pub fn ol_stream_take_rumble(s: *mut OlStream, left: *mut u8, right: *mut u8) -> c_int;
    pub fn ol_stream_set_input_ex(s: *mut OlStream, inp: *const OlInputEx);
    pub fn ol_stream_take_ctrl_events(s: *mut OlStream, out: *mut OlCtrlEvents) -> c_int;
    pub fn ol_stream_stop(s: *mut OlStream);
    pub fn ol_record_start(s: *mut OlStream, path: *const c_char, err: *mut c_char, err_size: usize) -> c_int;
    pub fn ol_record_stop(s: *mut OlStream);
    pub fn ol_record_state(s: *mut OlStream) -> c_int;
    pub fn ol_record_bytes(s: *mut OlStream) -> u64;
    pub fn ol_stream_standby(s: *mut OlStream) -> c_int;
    pub fn ol_replay_enable(s: *mut OlStream, secs: c_int) -> c_int;
    pub fn ol_replay_buffered_ms(s: *mut OlStream) -> c_int;
    pub fn ol_replay_save(s: *mut OlStream, path: *const c_char, err: *mut c_char, err_size: usize) -> c_int;
    pub fn ol_replay_selftest(inp: *const c_char, out: *const c_char, hevc: c_int, w: c_int, h: c_int, secs: c_int, err: *mut c_char, err_size: usize) -> c_int;
    pub fn ol_mic_enable(s: *mut OlStream, on: c_int) -> c_int;
    pub fn ol_mic_push(s: *mut OlStream, pcm: *const i16);
    pub fn ol_record_selftest(inp: *const c_char, out: *const c_char, hevc: c_int, w: c_int, h: c_int, err: *mut c_char, err_size: usize) -> c_int;
}

pub fn cstr(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&bytes).to_string()
}

/// Holt gesammelte chiaki-Logzeilen (für Fehlersuche).
pub fn take_log() -> String {
    let mut buf = vec![0 as c_char; 8192];
    let n = unsafe { ol_log_take(buf.as_mut_ptr(), buf.len()) };
    if n == 0 {
        return String::new();
    }
    cstr(&buf)
}

pub fn init() {
    unsafe {
        chiaki_lib_init();
        ol_init()
    }
}

/// Eine registrierte (gekoppelte) Konsole.
#[derive(Clone, Debug)]
pub struct Paired {
    pub console_id: String,
    pub ps5: bool,
    pub nickname: String,
    pub rp_regist_key: [u8; 16],
    pub rp_key: [u8; 16],
}

/// Blockierend! In einem Thread aufrufen.
pub fn register(
    host: &str,
    system_version: &str,
    ps5: bool,
    account_id: [u8; 8],
    pin: u32,
    console_id: &str,
) -> Result<Paired, String> {
    let host_c = CString::new(host).map_err(|e| e.to_string())?;
    let ver_c = CString::new(system_version).map_err(|e| e.to_string())?;
    let mut out: OlRegistered = unsafe { std::mem::zeroed() };
    let mut err = vec![0 as c_char; 256];
    let rc = unsafe {
        ol_register(host_c.as_ptr(), ver_c.as_ptr(), ps5 as c_int, account_id.as_ptr(), pin, &mut out, err.as_mut_ptr(), err.len(), 15000)
    };
    if rc != 0 {
        return Err(cstr(&err));
    }
    Ok(Paired {
        console_id: console_id.to_string(),
        ps5,
        nickname: cstr(&out.nickname),
        rp_regist_key: out.rp_regist_key,
        rp_key: out.rp_key,
    })
}

impl Paired {
    /// Aufwecken-Credential: Hex-Zahl aus dem Regist-Key.
    pub fn wake_credential(&self) -> Option<u64> {
        let end = self.rp_regist_key.iter().position(|&b| b == 0).unwrap_or(16);
        let s = std::str::from_utf8(&self.rp_regist_key[..end]).ok()?;
        if s.is_empty() || s.len() > 16 {
            return None;
        }
        u64::from_str_radix(s, 16).ok()
    }
}

pub struct Stream {
    ptr: *mut OlStream,
    /// true: nur Decoder beim Zuschauen, keine Sitzung mit einer Konsole
    viewer: bool,
}
unsafe impl Send for Stream {}
unsafe impl Sync for Stream {}

pub struct StreamParams {
    pub host: String,
    pub paired: Paired,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
    pub bitrate_kbps: i32,
    pub hevc: bool,
    pub hw_decode: bool,
    pub dualsense: bool,
    pub psn: Option<PsnLink>,
}

/// Nur für den Selbsttest: öffnet den PSN-Benachrichtigungskanal mit ungültiger Anmeldung.
pub fn psn_wstest(host: &str) {
    if let Ok(h) = std::ffi::CString::new(host) {
        unsafe { ol_psn_wstest(h.as_ptr()) };
    }
}

/// Geräte-Kennung für die PSN-Anmeldung.
pub fn psn_duid() -> Option<String> {
    let mut buf = [0 as c_char; 64];
    (unsafe { ol_psn_duid(buf.as_mut_ptr(), buf.len()) } == 0).then(|| cstr(&buf))
}

/// PS5-Konsolen des PSN-Kontos. Blockierend.
pub fn psn_list(token: &str) -> Result<Vec<crate::remote::Device>, String> {
    let token = std::ffi::CString::new(token).map_err(|_| "Ungültige Anmeldung".to_string())?;
    let mut out = [OlPsnDevice { ps5: 0, name: [0; 32], uid: [0; 32] }; 16];
    let mut err = [0 as c_char; 200];
    let n = unsafe { ol_psn_list(token.as_ptr(), out.as_mut_ptr(), out.len() as c_int, err.as_mut_ptr(), err.len()) };
    if n < 0 {
        return Err(cstr(&err));
    }
    Ok(out[..(n as usize).min(out.len())].iter().map(|d| crate::remote::Device { name: cstr(&d.name), ps5: d.ps5 != 0, uid: d.uid }).collect())
}

impl Stream {
    pub fn start(p: &StreamParams) -> Result<Stream, String> {
        let mut params: OlStreamParams = unsafe { std::mem::zeroed() };
        for (i, b) in p.host.bytes().take(127).enumerate() {
            params.host[i] = b as c_char;
        }
        params.ps5 = p.paired.ps5 as c_int;
        params.rp_regist_key = p.paired.rp_regist_key;
        params.rp_key = p.paired.rp_key;
        params.width = p.width;
        params.height = p.height;
        params.fps = p.fps;
        params.bitrate_kbps = p.bitrate_kbps;
        params.codec = p.hevc as c_int;
        params.hw_decode = p.hw_decode as c_int;
        params.enable_dualsense = p.dualsense as c_int;
        // muss bis nach dem Aufruf von ol_stream_start leben
        let token = p.psn.as_ref().and_then(|l| std::ffi::CString::new(l.token.as_str()).ok());
        if let (Some(t), Some(l)) = (token.as_ref(), p.psn.as_ref()) {
            params.psn_token = t.as_ptr();
            params.psn_uid = l.uid;
            params.psn_account_id = l.account_id;
        }
        let mut err = vec![0 as c_char; 256];
        let ptr = unsafe { ol_stream_start(&params, err.as_mut_ptr(), err.len()) };
        if ptr.is_null() {
            return Err(cstr(&err));
        }
        Ok(Stream { ptr, viewer: false })
    }

    // ---- Zuschauen ----

    /// Decoder für die Übertragung eines Freundes. Darauf nur Bild und Ton abfragen.
    pub fn viewer(hevc: bool, hw_decode: bool) -> Option<Stream> {
        let ptr = unsafe { ol_view_start(hevc as c_int, hw_decode as c_int) };
        (!ptr.is_null()).then_some(Stream { ptr, viewer: true })
    }

    /// Nur auf einem Zuschauer-Decoder, immer aus demselben Thread.
    pub fn view_push(&self, kind: u8, data: &[u8]) {
        if self.viewer {
            unsafe { ol_view_push(self.ptr, kind as c_int, data.as_ptr(), data.len()) };
        }
    }

    /// Nur für den Selbsttest: Daten wie von der Konsole in die Weiterleitung geben.
    pub fn cast_test_feed(&self, kind: u8, data: &[u8]) {
        let mut d = data.to_vec();
        d.resize(data.len() + 128, 0);
        unsafe { ol_cast_test_feed(self.ptr, kind as c_int, d.as_mut_ptr(), data.len()) };
    }

    pub fn cast_enable(&self, on: bool) {
        unsafe { ol_cast_enable(self.ptr, on as c_int) };
    }

    /// Nächstes Paket für die Weiterleitung, Rückgabe: Länge (0 = nichts da).
    pub fn cast_pop(&self, out: &mut [u8]) -> usize {
        unsafe { ol_cast_pop(self.ptr, out.as_mut_ptr(), out.len()) }
    }

    pub fn cast_request_key(&self) {
        unsafe { ol_cast_request_key(self.ptr) };
    }

    /// Hat die Konsole einen Anmeldecode verlangt? 0 = nein, 1 = ja, 2 = ja, der vorige war falsch.
    pub fn pin_take(&self) -> u8 {
        if self.viewer {
            return 0;
        }
        unsafe { ol_stream_pin_take(self.ptr) as u8 }
    }

    /// Anmeldecode (nur Ziffern) an die Konsole geben. Wird nirgends gespeichert.
    pub fn set_pin(&self, digits: &str) -> bool {
        match std::ffi::CString::new(digits) {
            Ok(c) => unsafe { ol_stream_set_pin(self.ptr, c.as_ptr()) == 0 },
            Err(_) => false,
        }
    }

    /// Die Konsole zeigt gerade etwas, das nicht übertragen werden darf.
    pub fn cant_display(&self) -> bool {
        unsafe { ol_stream_cant_display(self.ptr) != 0 }
    }

    pub fn status(&self) -> (i32, bool, String, u64, i32, i32, u32, u32, i32) {
        let mut st: OlStatus = unsafe { std::mem::zeroed() };
        unsafe { ol_stream_status(self.ptr, &mut st) };
        (
            st.state,
            st.quit_error != 0,
            cstr(&st.message),
            st.frames_decoded,
            st.width,
            st.height,
            st.audio_rate,
            st.audio_channels,
            st.frames_lost,
        )
    }

    /// Neues Bild als RGBA, falls verfügbar.
    /// Anzahl der bisher empfangenen Ton-Samples (pro Kanal).
    pub fn audio_total(&self) -> u64 {
        let mut st: OlStatus = unsafe { std::mem::zeroed() };
        unsafe { ol_stream_status(self.ptr, &mut st) };
        st.audio_total
    }

    pub fn take_frame(&self, buf: &mut Vec<u8>) -> Option<(usize, usize)> {
        if buf.len() < 3840 * 2160 * 4 {
            buf.resize(3840 * 2160 * 4, 0);
        }
        let (mut w, mut h) = (0 as c_int, 0 as c_int);
        let got = unsafe { ol_stream_take_frame(self.ptr, buf.as_mut_ptr(), buf.len(), &mut w, &mut h) };
        if got != 0 {
            Some((w as usize, h as usize))
        } else {
            None
        }
    }

    /// Neues Bild als NV12 (Y-Ebene, dann UV-Ebene), falls verfügbar.
    pub fn take_nv12(&self, buf: &mut Vec<u8>) -> Option<(usize, usize)> {
        if buf.len() < 3840 * 2160 * 3 / 2 {
            buf.resize(3840 * 2160 * 3 / 2, 0);
        }
        let (mut w, mut h) = (0 as c_int, 0 as c_int);
        let got = unsafe { ol_stream_take_nv12(self.ptr, buf.as_mut_ptr(), buf.len(), &mut w, &mut h) };
        if got != 0 {
            Some((w as usize, h as usize))
        } else {
            None
        }
    }

    pub fn set_rgba(&self, on: bool) {
        unsafe { ol_stream_set_rgba(self.ptr, on as c_int) }
    }

    pub fn take_audio(&self, buf: &mut [i16]) -> usize {
        unsafe { ol_stream_take_audio(self.ptr, buf.as_mut_ptr(), buf.len()) }
    }

    pub fn take_rumble(&self) -> Option<(u8, u8)> {
        let (mut l, mut r) = (0u8, 0u8);
        if unsafe { ol_stream_take_rumble(self.ptr, &mut l, &mut r) } != 0 {
            Some((l, r))
        } else {
            None
        }
    }

    pub fn set_input_ex(&self, i: &OlInputEx) {
        unsafe { ol_stream_set_input_ex(self.ptr, i) }
    }

    pub fn take_ctrl_events(&self) -> Option<OlCtrlEvents> {
        let mut e = OlCtrlEvents::default();
        if unsafe { ol_stream_take_ctrl_events(self.ptr, &mut e) } != 0 {
            Some(e)
        } else {
            None
        }
    }

    /// Messwerte: (Ping in ms, Dekodierzeit in ms, Datenrate in kbit/s)
    pub fn net_stats(&self) -> (f32, f32, u32) {
        let mut st: OlStatus = unsafe { std::mem::zeroed() };
        unsafe { ol_stream_status(self.ptr, &mut st) };
        (st.rtt_us as f32 / 1000.0, st.decode_ms, st.bitrate_kbps)
    }

    pub fn set_input(&self, buttons: u32, l2: u8, r2: u8, lx: i16, ly: i16, rx: i16, ry: i16) {
        unsafe { ol_stream_set_input(self.ptr, buttons, l2, r2, lx, ly, rx, ry) }
    }
}

impl Stream {
    /// Schickt die Konsole in den Ruhemodus.
    pub fn standby(&self) -> bool {
        unsafe { ol_stream_standby(self.ptr) == 0 }
    }
}

impl Stream {
    /// Schaltet den Replay-Puffer ein (Sekunden) oder aus (0).
    pub fn replay_enable(&self, secs: i32) -> bool {
        unsafe { ol_replay_enable(self.ptr, secs) == 0 }
    }

    pub fn replay_buffered_ms(&self) -> i32 {
        unsafe { ol_replay_buffered_ms(self.ptr) }
    }

    /// Speichert die letzten Sekunden als MP4 (blockiert kurz, darum in einem eigenen Thread aufrufen).
    pub fn replay_save(&self, path: &str) -> Result<(), String> {
        let c = CString::new(path).map_err(|e| e.to_string())?;
        let mut err = [0 as c_char; 160];
        let r = unsafe { ol_replay_save(self.ptr, c.as_ptr(), err.as_mut_ptr(), err.len()) };
        if r == 0 { Ok(()) } else { Err(cstr(&err)) }
    }
}

impl Stream {
    /// Schaltet das Mikrofon zur Konsole ein oder aus. false, wenn die Konsole es (noch) nicht annimmt.
    pub fn mic_enable(&self, on: bool) -> bool {
        unsafe { ol_mic_enable(self.ptr, on as c_int) == 0 }
    }

    /// Ein 10-ms-Block (480 Stereo-Abtastwerte, 960 Werte) zur Konsole.
    pub fn mic_push(&self, pcm: &[i16]) {
        if pcm.len() >= 960 {
            unsafe { ol_mic_push(self.ptr, pcm.as_ptr()) }
        }
    }
}

impl Stream {
    /// Startet die Aufnahme als MP4. Beginnt beim nächsten Schlüsselbild.
    pub fn record_start(&self, path: &str) -> Result<(), String> {
        let c = CString::new(path).map_err(|e| e.to_string())?;
        let mut err = [0 as c_char; 160];
        let r = unsafe { ol_record_start(self.ptr, c.as_ptr(), err.as_mut_ptr(), err.len()) };
        if r == 0 { Ok(()) } else { Err(cstr(&err)) }
    }
    pub fn record_stop(&self) {
        unsafe { ol_record_stop(self.ptr) }
    }
    /// 0 aus, 1 wartet auf Schlüsselbild, 2 läuft
    pub fn record_state(&self) -> i32 {
        unsafe { ol_record_state(self.ptr) }
    }
    pub fn record_bytes(&self) -> u64 {
        unsafe { ol_record_bytes(self.ptr) }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if self.viewer {
            unsafe { ol_view_stop(self.ptr) }
        } else {
            unsafe { ol_stream_stop(self.ptr) }
        }
    }
}

#[allow(dead_code)]
pub fn _unused(_: &CStr) {}
