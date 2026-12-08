//! MIDI-Eingang (midir/ALSA) und Audio-Ausgang (cpal).
use crate::engine::{Cmd, Engine, Scope};
#[allow(unused_imports)]
use crate::model::MixEv;
use crate::model::Config;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui;
use midir::{MidiInput, MidiInputConnection};
use std::sync::Arc;

/// Rohes MIDI-Ereignis für die Oberfläche.
#[derive(Clone, Copy, Debug)]
pub enum Ev {
    Note { ch: u8, note: u8, vel: u8, on: bool },
    Cc { cc: u8, val: u8 },
    Bend(f32),
    Mix(crate::model::MixEv),
}

pub fn parse(msg: &[u8]) -> Option<Ev> {
    let st = *msg.first()?;
    let ch = st & 0x0F;
    let d1 = *msg.get(1).unwrap_or(&0);
    let d2 = *msg.get(2).unwrap_or(&0);
    match st & 0xF0 {
        0x90 if d2 > 0 => Some(Ev::Note { ch, note: d1, vel: d2, on: true }),
        0x90 | 0x80 => Some(Ev::Note { ch, note: d1, vel: 0, on: false }),
        0xB0 => Some(Ev::Cc { cc: d1, val: d2 }),
        0xE0 => Some(Ev::Bend((((d2 as i32) << 7 | d1 as i32) - 8192) as f32 / 8192.0)),
        _ => None,
    }
}

pub fn to_cmd(e: Ev) -> Cmd {
    match e {
        Ev::Note { ch, note, vel, on } => Cmd::Note { ch, note, vel, on },
        Ev::Cc { cc, val, .. } => Cmd::Cc { cc, val },
        Ev::Bend(b) => Cmd::Bend(b),
        Ev::Mix(m) => Cmd::Mix(m),
    }
}

pub fn is_midimix(name: &str) -> bool {
    name.contains("MIDI Mix") || name.contains("MIDImix")
}

/// MIDImix-Nachricht → Mixer-Ereignis
fn parse_mix(msg: &[u8]) -> Option<Ev> {
    use crate::model::{midimix_cc, midimix_note};
    let st = *msg.first()?;
    let d1 = *msg.get(1)?;
    let d2 = *msg.get(2).unwrap_or(&0);
    match st & 0xF0 {
        0xB0 => midimix_cc(d1, d2).map(Ev::Mix),
        0x90 if d2 > 0 => midimix_note(d1).map(Ev::Mix),
        0x80 | 0x90 if d1 == 27 => Some(Ev::Mix(crate::model::MixEv::SoloUp)),
        _ => None,
    }
}

pub struct Midi {
    pub conns: Vec<(String, MidiInputConnection<()>)>,
    led_out: Option<midir::MidiOutputConnection>,
    led_state: [Option<bool>; 128],
    tx_audio: Sender<Cmd>,
    tx_gui: Sender<Ev>,
    ctx: egui::Context,
}

impl Midi {
    pub fn new(tx_audio: Sender<Cmd>, tx_gui: Sender<Ev>, ctx: egui::Context) -> Self {
        Midi { conns: vec![], led_out: None, led_state: [None; 128], tx_audio, tx_gui, ctx }
    }

    pub fn ctx(&self) -> egui::Context {
        self.ctx.clone()
    }

    pub fn port_names() -> Vec<String> {
        let Ok(mi) = MidiInput::new("cinesynth-scan") else { return vec![] };
        mi.ports().iter().filter_map(|p| mi.port_name(p).ok()).collect()
    }

    pub fn is_connected(&self, name: &str) -> bool {
        self.conns.iter().any(|(n, _)| n == name)
    }

    pub fn connect(&mut self, name: &str) {
        if self.is_connected(name) {
            return;
        }
        let Ok(mut mi) = MidiInput::new("cinesynth") else { return };
        mi.ignore(midir::Ignore::All);
        let Some(port) = mi.ports().into_iter().find(|p| mi.port_name(p).ok().as_deref() == Some(name)) else {
            return;
        };
        let (ta, tg, ctx) = (self.tx_audio.clone(), self.tx_gui.clone(), self.ctx.clone());
        let mix = is_midimix(name);
        if mix {
            self.connect_leds(name);
        }
        let conn = mi.connect(
            &port,
            "cinesynth-in",
            move |_, msg, _| {
                let ev = if mix { parse_mix(msg) } else { parse(msg) };
                if let Some(e) = ev {
                    let _ = ta.send(to_cmd(e));
                    let _ = tg.send(e);
                    ctx.request_repaint();
                }
            },
            (),
        );
        if let Ok(c) = conn {
            self.conns.push((name.to_string(), c));
        }
    }

    fn connect_leds(&mut self, name: &str) {
        let Ok(mo) = midir::MidiOutput::new("cinesynth-led") else { return };
        let port = mo.ports().into_iter().find(|p| mo.port_name(p).ok().as_deref() == Some(name));
        if let Some(port) = port {
            self.led_out = mo.connect(&port, "cinesynth-led").ok();
            self.led_state = [None; 128];
        }
    }

    /// LED am MIDImix setzen (nur wenn sich etwas ändert).
    pub fn led(&mut self, note: u8, on: bool) {
        let n = note as usize & 127;
        if self.led_state[n] == Some(on) {
            return;
        }
        if let Some(o) = &mut self.led_out {
            if o.send(&[0x90, note, if on { 127 } else { 0 }]).is_ok() {
                self.led_state[n] = Some(on);
            }
        }
    }

    pub fn has_midimix(&self) -> bool {
        self.conns.iter().any(|(n, _)| is_midimix(n))
    }

    pub fn disconnect(&mut self, name: &str) {
        if is_midimix(name) {
            self.led_out = None;
        }
        self.conns.retain(|(n, _)| n != name);
    }

    /// Neu angesteckte Controller automatisch verbinden, abgezogene entfernen.
    pub fn refresh(&mut self) {
        let names = Self::port_names();
        self.conns.retain(|(n, _)| names.contains(n));
        for n in names {
            let auto = n.contains("MPK") || is_midimix(&n);
            if auto && !n.contains("Through") && !n.contains("Renoise") && !n.contains("cinesynth") {
                self.connect(&n);
            }
        }
    }
}

pub struct Audio {
    pub _stream: cpal::Stream,
    pub info: String,
}

pub fn start_audio(
    cfg: Config,
    rx: Receiver<Cmd>,
    scope: Arc<Scope>,
    status: Arc<crate::engine::DeckStatus>,
    rec: (Arc<crate::rec::Recorder>, Sender<crate::rec::RecEv>),
    loop_tx: Sender<crate::engine::LoopNoteEv>,
) -> Result<Audio, String> {
    let host = cpal::default_host();
    let dev = host.default_output_device().ok_or(crate::lang::l("kein Audio-Ausgang gefunden", "no audio output found"))?;
    let def = dev.default_output_config().map_err(|e| e.to_string())?;
    let sr = def.sample_rate() as f32;
    let channels = def.channels() as usize;
    let mut sc: cpal::StreamConfig = def.config();
    sc.buffer_size = cpal::BufferSize::Fixed(256);
    let mut engine = Engine::with_status(sr, cfg.clone(), scope.clone(), status.clone());
    engine.attach_recorder(rec.0.clone(), rec.1.clone());
    engine.attach_loop_tx(loop_tx.clone());

    let make = |sc: cpal::StreamConfig, mut engine: Engine, rx: Receiver<Cmd>| {
        dev.build_output_stream(
            sc,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                while let Ok(c) = rx.try_recv() {
                    engine.handle(c);
                }
                engine.render(data, channels);
            },
            |e| eprintln!("audio: {e}"),
            None,
        )
    };
    let stream = match make(sc.clone(), engine, rx.clone()) {
        Ok(s) => s,
        Err(_) => {
            // Fallback ohne feste Puffergröße
            sc.buffer_size = cpal::BufferSize::Default;
            engine = Engine::with_status(sr, cfg, scope, status);
            engine.attach_recorder(rec.0, rec.1);
            engine.attach_loop_tx(loop_tx);
            make(sc, engine, rx).map_err(|e| e.to_string())?
        }
    };
    stream.play().map_err(|e| e.to_string())?;
    Ok(Audio { _stream: stream, info: format!("{:.0} kHz", sr / 1000.0) })
}
