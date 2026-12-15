//! Oberfläche für „Zuschauen“: Freunde im Pause-Menü zulassen und die Übertragung eines Freundes ansehen.

use super::*;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use std::sync::atomic::Ordering;

/// Laufende Wiedergabe beim Zuschauer.
pub struct Viewing {
    pub watch: cast::Watch,
    pub host_name: String,
    gpu: std::sync::Arc<video::VideoGpu>,
    nv12: Vec<u8>,
    audio: Option<audio::Audio>,
    audio_tried: bool,
    has_video: bool,
    vsize: (usize, usize),
}

impl App {
    fn voice_secret_bytes(&self) -> Option<[u8; 32]> {
        B64.decode(&self.settings.voice_secret).ok().and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())
    }

    /// Abschnitt im Pause-Menü: wer darf zuschauen?
    pub fn cast_menu(&mut self, ui: &mut egui::Ui) {
        let demo = std::env::args().any(|a| a == "--demo-cast");
        let ready = demo || (self.settings.module_on("friends") && self.settings.voice_online && self.voice.as_ref().map(|v| v.connected()).unwrap_or(false));
        if !ready {
            return;
        }
        ui.add_space(6.0);
        ui.label(RichText::new(format!("{}  Zuschauen lassen", ic::MONITOR_PLAY)).size(14.0).strong());
        let (viewers, error, ended, control) = match &self.cast_host {
            Some(h) => {
                let s = h.state.lock().unwrap();
                (s.viewers.clone(), s.error.clone(), s.ended, s.control.clone())
            }
            None => (Vec::new(), String::new(), false, None),
        };
        if !error.is_empty() {
            ui.label(RichText::new(&error).color(RED).size(12.0));
        }
        if ended {
            self.cast_host = None;
        }
        let allowed = self.cast_host.as_ref().map(|h| h.allowed()).unwrap_or_default();
        let blocked: Vec<String> = self.settings.voice_blocked.split(',').map(|s| s.to_string()).collect();
        let online: Vec<voice::Friend> = self.v_presence.iter().filter(|f| !blocked.contains(&f.id)).take(4).cloned().collect();
        if online.is_empty() {
            ui.label(RichText::new("Kein Freund online.").color(TEXT_DIM).size(12.5));
        }
        for f in online {
            let on = allowed.contains(&f.id);
            let watching = viewers.iter().any(|(i, _)| *i == f.id);
            ui.horizontal(|ui| {
                ui.label(RichText::new(if f.name.is_empty() { f.id.clone() } else { f.name.clone() }).size(13.5));
                if control.as_deref() == Some(f.id.as_str()) {
                    ui.label(RichText::new("steuert").color(th_blue_light()).size(12.0));
                } else if watching {
                    ui.label(RichText::new("schaut zu").color(GREEN).size(12.0));
                } else if on {
                    ui.label(RichText::new("eingeladen").color(TEXT_DIM).size(12.0));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (text, fill) = if on { ("Beenden", RED.gamma_multiply(0.8)) } else { ("Einladen", th_blue()) };
                    if ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(fill).rounding(8.0)).clicked() {
                        self.cast_set(&f.id, !on);
                    }
                    if watching {
                        let has = control.as_deref() == Some(f.id.as_str());
                        let (t2, fill2) = if has { ("Steuerung nehmen", RED.gamma_multiply(0.8)) } else { ("Steuerung geben", th_card_hover()) };
                        if ui.add(egui::Button::new(RichText::new(t2).color(Color32::WHITE)).fill(fill2).rounding(8.0)).clicked() {
                            if let Some(h) = &self.cast_host {
                                h.set_control(if has { None } else { Some(f.id.clone()) });
                            }
                        }
                    }
                });
            });
        }
        if self.cast_host.is_some() {
            let mb = self.cast_host.as_ref().map(|h| h.sent_bytes.load(Ordering::Relaxed) / 1_000_000).unwrap_or(0);
            ui.label(RichText::new(format!("Gesendet: {mb} MB. Eingeladene sehen und hören dein Spiel. Steuern dürfen sie nur, wenn du es erlaubst (ohne PS-Taste).")).color(TEXT_DIM).size(11.5));
        }
    }

    fn cast_set(&mut self, id: &str, on: bool) {
        if self.cast_host.is_none() {
            let (Some(secret), Some(s)) = (self.voice_secret_bytes(), self.session.as_ref()) else { return };
            self.cast_host = Some(cast::Host::start(s.stream.clone(), &self.settings.voice_server, secret, &self.settings.voice_name));
        }
        if let Some(h) = &self.cast_host {
            h.set_allowed(id, on);
            if h.allowed().is_empty() {
                // niemand mehr eingeladen: Übertragung ganz beenden
                self.cast_host = None;
            }
        }
    }

    /// Einladung angenommen.
    pub fn watch_begin(&mut self, host_id: &str, host_name: &str) {
        if self.session.is_some() || self.starting.is_some() {
            self.toasts.push(("Beende zuerst deinen eigenen Stream, um zuzuschauen.".to_string(), 1, self.now));
            return;
        }
        let Some(secret) = self.voice_secret_bytes() else { return };
        self.viewing = Some(Viewing {
            watch: cast::Watch::start(&self.settings.voice_server, secret, &self.settings.voice_name, host_id, self.gl_ok),
            host_name: host_name.to_string(),
            gpu: video::VideoGpu::new(),
            nv12: Vec::new(),
            audio: None,
            audio_tried: false,
            has_video: false,
            vsize: (1280, 720),
        });
    }

    /// Vollbild-Ansicht des Zuschauers.
    pub fn watch_ui(&mut self, ctx: &egui::Context) {
        let demo = std::env::args().any(|a| a == "--demo-watch");
        let Some(w) = self.viewing.as_mut() else { return };
        let (stream, error, ended) = {
            let s = w.watch.state.lock().unwrap();
            (s.stream.clone(), s.error.clone(), s.ended)
        };
        if let Some(stream) = &stream {
            if !w.audio_tried {
                w.audio_tried = true;
                w.audio = audio::start(stream.clone(), &self.settings.audio_device, self.settings.volume).ok();
            }
            if let Some((fw, fh)) = stream.take_nv12(&mut w.nv12) {
                let mut f = w.gpu.frame.lock().unwrap();
                std::mem::swap(&mut f.nv12, &mut w.nv12);
                f.w = fw;
                f.h = fh;
                f.dirty = true;
                f.interp = false;
                w.has_video = true;
                w.vsize = (fw, fh);
            }
        }
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        // Eigener Controller: wird nur gesendet, wenn der Gastgeber die Steuerung gegeben hat
        let my_pad = self.pad.poll();
        w.watch.set_input(&my_pad);
        let steering = w.watch.controlled.load(Ordering::Relaxed);
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::BLACK)).show(ctx, |ui| {
            let full = ui.max_rect();
            if w.has_video {
                let scale = (full.width() / w.vsize.0 as f32).min(full.height() / w.vsize.1 as f32);
                let r = Rect::from_center_size(full.center(), Vec2::new(w.vsize.0 as f32 * scale, w.vsize.1 as f32 * scale));
                w.gpu.paint(ui.painter(), r);
            } else {
                let text = if !error.is_empty() { lang::tr(&error) } else { lang::tr("Warte auf das Bild …") };
                ui.painter().text(full.center(), Align2::CENTER_CENTER, text, FontId::proportional(18.0), Color32::WHITE);
            }
        });
        egui::Area::new(egui::Id::new("watch_bar")).order(egui::Order::Foreground).anchor(Align2::LEFT_TOP, [14.0, 12.0]).show(ctx, |ui| {
            egui::Frame::none().fill(Color32::from_black_alpha(190)).rounding(12.0).inner_margin(egui::Margin::symmetric(14.0, 8.0)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if steering { format!("{}  Du steuerst bei {}", ic::GAME_CONTROLLER, w.host_name) } else { format!("{}  Du schaust bei {} zu", ic::MONITOR_PLAY, w.host_name) }).size(14.0));
                    let mb = w.watch.recv_bytes.load(Ordering::Relaxed) / 1_000_000;
                    ui.label(RichText::new(format!("{mb} MB")).color(TEXT_DIM).size(12.0));
                    if steering {
                        ui.label(RichText::new("Dein Controller steuert die Konsole (ohne PS-Taste)").color(GREEN).size(12.0));
                    }
                    if ui.add(egui::Button::new("Verlassen (Esc)").fill(RED.gamma_multiply(0.8)).rounding(8.0)).clicked() {
                        close = true;
                    }
                });
            });
        });
        if ended && !demo && !close {
            let msg = if error.is_empty() { "Die Übertragung wurde beendet".to_string() } else { error };
            self.toasts.push((msg, 1, self.now));
            close = true;
        }
        if close {
            self.viewing = None;
        }
        ctx.request_repaint();
    }
}
