#![cfg_attr(windows, windows_subsystem = "windows")]
mod engine;
mod io;
mod lang;
mod model;
mod paths;
mod rec;
mod song;
mod theme;

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, *};
use engine::{Cmd, DeckStatus, LoopBuf, LoopNoteEv, LoopState, Scope};
use song::Song;
use rec::{RecEv, Recorder, Take};
use std::collections::VecDeque;
use std::path::PathBuf;
use io::{Audio, Ev, Midi};
use model::*;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use theme::Theme;
use lang::l;

#[derive(Clone, Copy, PartialEq)]
enum Sel {
    None,
    Pad(usize),
    Keys { lo: u8, hi: u8 },
    Knob(usize),
    Joy,
    Deck(usize),
}

struct App {
    cfg: Config,
    sent: Config,
    tx: Sender<Cmd>,
    rx: Receiver<Ev>,
    scope: Arc<Scope>,
    audio: Result<Audio, String>,
    midi: Midi,
    last_scan: Instant,
    theme: Theme,
    theme_mtime: Option<SystemTime>,
    last_theme_check: Instant,
    edit: bool,
    sel: Sel,
    last_key_sel: f64,
    held: [bool; 128],
    pad_flash: [f64; NUM_PADS],
    knob_flash: [f64; NUM_KNOBS],
    bend: f32,
    modw: f32,
    view_base: u8,
    bank: usize,
    focus: usize,
    mouse_note: Option<u8>,
    audition: Option<usize>,
    learn: Option<usize>,
    learn_single: Option<usize>,
    deck_status: Arc<DeckStatus>,
    songs: Vec<Option<Arc<Song>>>,
    loading: [bool; NUM_DECKS],
    load_err: Vec<Option<String>>,
    load_tx: Sender<(usize, Result<Song, String>)>,
    load_rx: Receiver<(usize, Result<Song, String>)>,
    graveyard: Vec<Arc<Song>>,
    song_list: Vec<PathBuf>,
    last_song_scan: Instant,
    mix_flash: [f64; NUM_DECKS],
    prev_sel: Sel,
    recorder: Arc<Recorder>,
    rec_rx: Receiver<RecEv>,
    rec_events: VecDeque<RecEv>,
    saving: bool,
    save_tx: Sender<Result<Take, String>>,
    save_rx: Receiver<Result<Take, String>>,
    toast: Option<(String, bool, Instant, Option<PathBuf>)>,
    preset_name: String,
    unsaved: bool,
    last_save: Instant,
    rng: u64,
    /// Zeitpunkte der letzten „Tap“-Klicks (Tempo antippen)
    taps: Vec<f64>,
    /// Loop-Puffer je Spur (nur bei Loop-Spuren) und alte, bis die Engine sie losgelassen hat
    loops: Vec<Option<Arc<LoopBuf>>>,
    loop_graveyard: Vec<Arc<LoopBuf>>,
    /// SOLO am MIDImix gedrückt (Zeitpunkt); „Behalten“ erst beim Loslassen,
    /// damit SOLO + MUTE (Loop löschen) nicht auch noch eine Aufnahme speichert
    solo_down: Option<f64>,
    solo_used: bool,
    /// Sendet das Gerät beim Loslassen von SOLO ein Note-Off? (sonst Zeitgrenze)
    solo_up_seen: bool,
    /// Noten-Loops: aufgenommene Noten aus der Engine, Rückgängig-Stapel (Spur, Noten vorher),
    /// laufendes Ziehen im Raster, Probehören (Ende), letzter Zustand je Spur
    loop_rx: Receiver<LoopNoteEv>,
    undo: Vec<(usize, Vec<LoopNote>)>,
    roll_drag: Option<RollDrag>,
    roll_len: f32,
    preview_off: Option<(u8, u8, Instant)>,
    prev_loop_state: [LoopState; NUM_DECKS],
    /// welche Spur der Looper-Bereich zeigt; beim Öffnen dorthin scrollen
    looper_deck: usize,
    looper_scroll: bool,
}

/// Was beim Ziehen im Noten-Raster gerade passiert
#[derive(Clone, Copy)]
struct RollDrag {
    deck: usize,
    idx: usize,
    orig: LoopNote,
    /// true = Länge ziehen (rechter Rand oder neue Note), false = verschieben
    resize: bool,
    /// Sechzehntel unter dem Mauszeiger beim Anfassen
    grab: f32,
}

const BOLD: &str = "bold";
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}
fn reg(size: f32) -> FontId {
    FontId::proportional(size)
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

impl App {
    fn new(
        cc: &eframe::CreationContext,
        cfg: Config,
        tx: Sender<Cmd>,
        rx: Receiver<Ev>,
        tx_ev: Sender<Ev>,
        scope: Arc<Scope>,
        audio: Result<Audio, String>,
        deck_status: Arc<DeckStatus>,
        recorder: Arc<Recorder>,
        rec_rx: Receiver<RecEv>,
        loop_rx: Receiver<LoopNoteEv>,
    ) -> Self {
        lang::set_en(cfg.english);
        let theme = theme::load();
        theme.apply(&cc.egui_ctx);
        let mut midi = Midi::new(tx.clone(), tx_ev, cc.egui_ctx.clone());
        midi.refresh();
        let (load_tx, load_rx) = unbounded();
        let (save_tx, save_rx) = unbounded();
        let mut app = App {
            sent: cfg.clone(),
            cfg,
            tx,
            rx,
            scope,
            audio,
            midi,
            last_scan: Instant::now(),
            theme,
            theme_mtime: theme::mtime(),
            last_theme_check: Instant::now(),
            edit: false,
            sel: Sel::None,
            last_key_sel: -10.0,
            held: [false; 128],
            pad_flash: [-10.0; NUM_PADS],
            knob_flash: [-10.0; NUM_KNOBS],
            bend: 0.0,
            modw: 0.0,
            view_base: 48,
            bank: 0,
            focus: 0,
            mouse_note: None,
            audition: None,
            learn: None,
            learn_single: None,
            deck_status,
            songs: vec![None; NUM_DECKS],
            loading: [false; NUM_DECKS],
            load_err: vec![None; NUM_DECKS],
            load_tx,
            load_rx,
            graveyard: vec![],
            song_list: vec![],
            last_song_scan: Instant::now() - Duration::from_secs(60),
            mix_flash: [-10.0; NUM_DECKS],
            prev_sel: Sel::None,
            recorder,
            rec_rx,
            rec_events: VecDeque::new(),
            saving: false,
            save_tx,
            save_rx,
            toast: None,
            preset_name: String::new(),
            unsaved: false,
            last_save: Instant::now(),
            taps: vec![],
            loops: vec![None; NUM_DECKS],
            loop_graveyard: vec![],
            solo_down: None,
            solo_used: false,
            solo_up_seen: false,
            loop_rx,
            undo: vec![],
            roll_drag: None,
            roll_len: 1.0,
            preview_off: None,
            prev_loop_state: [LoopState::Empty; NUM_DECKS],
            looper_deck: 0,
            looper_scroll: false,
            rng: SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1,
        };
        for i in 0..NUM_DECKS {
            if app.cfg.decks[i].kind == DeckKind::Loop {
                app.cfg.decks[i].kind = DeckKind::Song;
                app.set_deck_kind(i, DeckKind::Loop);
            } else if app.cfg.decks[i].kind == DeckKind::Notes {
                // Noten kommen mit der Config, die Engine hat sie schon
            } else if let Some(path) = app.cfg.decks[i].path.clone() {
                app.load_deck(i, PathBuf::from(path));
            }
        }
        app
    }

    /// Spur zum Lied- oder Loop-Platz machen. Ein Loop bekommt seinen eigenen Speicher
    /// (hier angelegt, nie im Audio-Thread); ein Lied auf der Spur wird dabei entfernt.
    fn set_deck_kind(&mut self, i: usize, kind: DeckKind) {
        if self.cfg.decks[i].kind == kind && (kind != DeckKind::Loop || self.loops[i].is_some()) {
            return;
        }
        if kind == DeckKind::Notes {
            self.clear_deck(i);
            let _ = self.tx.send(Cmd::LoopBuf(i, None));
            if let Some(old) = self.loops[i].take() {
                self.loop_graveyard.push(old);
            }
        } else if kind == DeckKind::Loop {
            self.clear_deck(i);
            let sr = self.recorder.sr.load(std::sync::atomic::Ordering::Relaxed) as f32;
            let b = Arc::new(LoopBuf::new(sr));
            self.loops[i] = Some(b.clone());
            let _ = self.tx.send(Cmd::LoopBuf(i, Some(b)));
        } else {
            let _ = self.tx.send(Cmd::LoopBuf(i, None));
            if let Some(old) = self.loops[i].take() {
                self.loop_graveyard.push(old);
            }
        }
        self.cfg.decks[i].kind = kind;
        // sofort an die Engine, damit REC ARM gleich richtig reagiert
        self.sync();
    }

    fn load_deck(&mut self, i: usize, path: PathBuf) {
        self.set_deck_kind(i, DeckKind::Song);
        self.cfg.decks[i].path = Some(path.to_string_lossy().to_string());
        self.loading[i] = true;
        self.load_err[i] = None;
        let tx = self.load_tx.clone();
        let ctx = self.midi.ctx();
        std::thread::spawn(move || {
            let r = song::load(&path);
            let _ = tx.send((i, r));
            ctx.request_repaint();
        });
    }

    fn clear_deck(&mut self, i: usize) {
        self.cfg.decks[i].path = None;
        let _ = self.tx.send(Cmd::DeckLoad(i, None));
        if let Some(old) = self.songs[i].take() {
            self.graveyard.push(old);
        }
    }

    fn deck_events(&mut self, ctx: &Context) {
        while let Ok((i, r)) = self.load_rx.try_recv() {
            self.loading[i] = false;
            match r {
                Ok(s) => {
                    // nur übernehmen, wenn die Spur noch dieses Lied haben will
                    if self.cfg.decks[i].path.as_deref() == Some(&*s.path.to_string_lossy()) {
                        let a = Arc::new(s);
                        let _ = self.tx.send(Cmd::DeckLoad(i, Some(a.clone())));
                        if let Some(old) = self.songs[i].replace(a) {
                            self.graveyard.push(old);
                        }
                    }
                }
                Err(e) => self.load_err[i] = Some(e),
            }
        }
        // alte Lieder erst freigeben, wenn die Audio-Engine sie losgelassen hat
        self.graveyard.retain(|a| Arc::strong_count(a) > 1);
        self.loop_graveyard.retain(|a| Arc::strong_count(a) > 1);
        // Dateien ins Fenster gezogen
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for path in dropped.into_iter().filter(|p| song::is_audio(p)) {
            let target = match self.sel {
                Sel::Deck(i) => i,
                _ => (0..NUM_DECKS).find(|&i| self.cfg.decks[i].path.is_none()).unwrap_or(0),
            };
            self.load_deck(target, path);
            self.sel = Sel::Deck(target);
        }
        if self.last_song_scan.elapsed() > Duration::from_secs(5) {
            self.last_song_scan = Instant::now();
            self.song_list = song::scan(std::path::Path::new(&self.cfg.song_dir));
        }
        // LEDs am MIDImix. Loop: blinkt = wartet auf die 1, an = nimmt auf
        let blink = (ctx.input(|i| i.time) * 4.0) as i64 % 2 == 0;
        for s in 0..NUM_DECKS {
            let rec_led = if self.cfg.decks[s].kind.is_loop() {
                match self.deck_status.loop_state(s) {
                    LoopState::Armed | LoopState::StartArmed => blink,
                    LoopState::Rec | LoopState::Dub => true,
                    _ => false,
                }
            } else {
                self.deck_status.is_playing(s)
            };
            let muted = self.cfg.decks[s].mute;
            self.midi.led(midimix_rec_led(s), rec_led);
            self.midi.led(midimix_mute_led(s), muted);
        }
    }

    // ------------------------------------------------------------ Noten-Loops

    /// Aufgenommene Noten aus der Engine übernehmen; beim Start einer Aufnahme den
    /// alten Stand fürs Rückgängigmachen merken; Probehören beenden.
    fn note_loop_events(&mut self) {
        while let Ok(ev) = self.loop_rx.try_recv() {
            if self.cfg.decks[ev.deck].kind == DeckKind::Notes {
                self.cfg.decks[ev.deck].notes.push(ev.note);
            }
        }
        for i in 0..NUM_DECKS {
            let st = self.deck_status.loop_state(i);
            if st != self.prev_loop_state[i] && matches!(st, LoopState::Rec | LoopState::Dub) && self.cfg.decks[i].kind == DeckKind::Notes {
                self.push_undo(i);
            }
            self.prev_loop_state[i] = st;
        }
        if let Some((sound, key, t0)) = self.preview_off {
            if t0.elapsed() > Duration::from_millis(250) {
                let _ = self.tx.send(Cmd::Preview { sound, key, on: false });
                self.preview_off = None;
            }
        }
    }

    fn push_undo(&mut self, i: usize) {
        self.undo.push((i, self.cfg.decks[i].notes.clone()));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
    }

    fn undo_notes(&mut self) {
        if let Some((i, notes)) = self.undo.pop() {
            self.cfg.decks[i].notes = notes;
            self.sel = Sel::Deck(i);
        }
    }

    fn clear_notes(&mut self, i: usize) {
        if !self.cfg.decks[i].notes.is_empty() {
            self.push_undo(i);
            self.cfg.decks[i].notes.clear();
        }
        let _ = self.tx.send(Cmd::LoopClear(i));
    }

    /// Note kurz anspielen (ohne Aufnahme)
    fn preview(&mut self, sound: u8, key: u8) {
        if let Some((s, k, _)) = self.preview_off.take() {
            let _ = self.tx.send(Cmd::Preview { sound: s, key: k, on: false });
        }
        let _ = self.tx.send(Cmd::Preview { sound, key, on: true });
        if sound != NOTE_PAD {
            self.preview_off = Some((sound, key, Instant::now()));
        }
    }

    fn start_learn(&mut self) {
        self.learn = Some(0);
        self.learn_single = None;
        self.cfg.pad_notes = vec![255; NUM_PADS]; // alte Zuordnung vergessen
        self.bank = 0;
    }

    /// „Behalten“: die letzten Minuten als WAV + MIDI speichern (im Hintergrund).
    fn keep_take(&mut self) {
        if self.saving {
            return;
        }
        self.saving = true;
        let mut names: [String; 16] = std::array::from_fn(|c| lf!("Kanal {}", "Channel {}", c + 1));
        for s in 0..NUM_SOUNDS {
            names[rec::sound_channel(s) as usize] = self.cfg.sounds[s].name.clone();
        }
        names[9] = "Drums (Pads)".into();
        let evs: Vec<RecEv> = self.rec_events.iter().copied().collect();
        let r = self.recorder.clone();
        let bpm = self.cfg.beat.bpm;
        let tx = self.save_tx.clone();
        let ctx = self.midi.ctx();
        std::thread::spawn(move || {
            let _ = tx.send(rec::save(&r, &evs, &names, bpm));
            ctx.request_repaint();
        });
    }

    fn rec_events_tick(&mut self) {
        while let Ok(e) = self.rec_rx.try_recv() {
            self.rec_events.push_back(e);
        }
        let now = self.recorder.written.load(std::sync::atomic::Ordering::Relaxed);
        let oldest = now.saturating_sub(self.recorder.capacity_frames());
        while self.rec_events.front().is_some_and(|e| e.frame < oldest) {
            self.rec_events.pop_front();
        }
        while let Ok(r) = self.save_rx.try_recv() {
            self.saving = false;
            self.toast = Some(match r {
                Ok(t) => {
                    let name = t.wav.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    let midi = if t.mid.is_some() { lf!(" + MIDI ({} Noten)", " + MIDI ({} notes)", t.notes) } else { String::new() };
                    (lf!("✓ Gespeichert: {}  ·  {} WAV{}", "✓ Saved: {}  ·  {} WAV{}", name, mmss(t.seconds), midi), true, Instant::now(), Some(rec::out_dir()))
                }
                Err(e) => (e, false, Instant::now(), None),
            });
            // neue Aufnahme taucht in der Liederliste auf
            self.last_song_scan = Instant::now() - Duration::from_secs(60);
        }
        if self.toast.as_ref().is_some_and(|t| t.2.elapsed() > Duration::from_secs(12)) {
            self.toast = None;
        }
    }

    fn step_song(&mut self, i: usize, dir: i32) {
        if self.song_list.is_empty() || self.cfg.decks[i].kind.is_loop() {
            return;
        }
        let cur = self.cfg.decks[i].path.clone();
        let idx = cur
            .and_then(|c| self.song_list.iter().position(|p| p.to_string_lossy() == c))
            .map(|x| x as i32 + dir)
            .unwrap_or(0)
            .rem_euclid(self.song_list.len() as i32) as usize;
        let p = self.song_list[idx].clone();
        self.load_deck(i, p);
    }

    /// Zufallszahl 0..n (xorshift, reicht für den Würfel)
    fn rand(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % n.max(1) as u64) as usize
    }
    fn rand_f(&mut self) -> f32 {
        self.rand(10_000) as f32 / 10_000.0
    }

    /// 🎲 für Tasten: zufälliger Werks-Sound, leicht abgewandelt.
    fn dice_sound(&mut self, lo: u8, hi: u8) {
        let cur = self.cfg.keymap[lo as usize];
        let cur_name = if cur >= 0 { self.cfg.sounds[cur as usize].name.trim_end_matches(" 🎲").to_string() } else { String::new() };
        let pool: Vec<Sound> = factory_presets().into_iter().filter(|s| s.name != "Init" && s.name != cur_name).collect();
        let mut snd = pool[self.rand(pool.len())].clone();
        for p in [CUTOFF, DETUNE, REVERB, DELAY, LFO_CUT, F_DECAY, WIDTH] {
            let d = (self.rand_f() - 0.5) * 0.24;
            snd.params[p] = (snd.params[p] + d).clamp(0.0, 1.0);
        }
        snd.name = format!("{} 🎲", snd.name);
        if let Some(slot) = self.cfg.assign_range(lo, hi, Some(&snd)) {
            self.set_focus(slot);
        }
    }

    /// 🎲 für ein Pad: zufälliger anderer Drum-Sound.
    fn dice_pad(&mut self, i: usize) {
        let cur = self.cfg.pads[i].kind;
        let pool: Vec<DrumKind> = DrumKind::ALL.into_iter().filter(|&k| k != DrumKind::Off && k != cur).collect();
        let k = pool[self.rand(pool.len())];
        self.cfg.pads[i] = Pad { kind: k, reverb: k.default_reverb(), ..self.cfg.pads[i] };
        self.audition = Some(i);
    }

    fn set_focus(&mut self, f: usize) {
        if f != self.focus {
            self.focus = f;
            let _ = self.tx.send(Cmd::Focus(f));
        }
    }

    fn select_key(&mut self, note: u8, now: f64, extend: bool) {
        match self.sel {
            Sel::Keys { lo, hi } if extend && lo == hi => {
                self.sel = Sel::Keys { lo: lo.min(note), hi: lo.max(note) };
            }
            Sel::Keys { lo, hi } if extend => {
                self.sel = Sel::Keys { lo: lo.min(note), hi: hi.max(note) };
            }
            _ => self.sel = Sel::Keys { lo: note, hi: note },
        }
        self.last_key_sel = now;
        let k = self.cfg.keymap[note as usize];
        if k >= 0 {
            self.set_focus(k as usize);
        }
    }

    fn on_event(&mut self, e: Ev, now: f64) {
        match e {
            Ev::Note { ch, note, on, .. } => {
                // Pad-Einlernen: jede angeschlagene Note gehört zum aktuellen Pad
                if let Some(i) = self.learn_single {
                    if on {
                        self.cfg.pad_notes[i] = note;
                        self.cfg.pad_channel = ch;
                        self.pad_flash[i] = now;
                        self.learn_single = None;
                    }
                    return;
                }
                if let Some(i) = self.learn {
                    if on {
                        // Note schon einem früheren Pad zugeordnet → Doppel-Trigger, ignorieren
                        let dup = self.cfg.pad_channel == ch && self.cfg.pad_notes[..i].contains(&note);
                        if !dup {
                            self.cfg.pad_notes[i] = note;
                            self.cfg.pad_channel = ch;
                            self.pad_flash[i] = now;
                            let next = i + 1;
                            self.learn = if next < NUM_PADS { Some(next) } else { None };
                            self.bank = next.min(NUM_PADS - 1) / 8;
                        }
                    }
                    return;
                }
                if self.cfg.is_pad(ch, note) || ch == PAD_CHANNEL {
                    if on {
                        let hits: Vec<usize> = self.cfg.pads_for(ch, note).collect();
                        for &i in &hits {
                            self.pad_flash[i] = now;
                        }
                        if let Some(&i) = hits.first() {
                            if !hits.iter().any(|&h| h / 8 == self.bank) {
                                self.bank = i / 8;
                            }
                            let i = hits.iter().copied().find(|&h| h / 8 == self.bank).unwrap_or(i);
                            if self.edit {
                                self.sel = Sel::Pad(i);
                            }
                        }
                    }
                    return;
                }
                self.held[note as usize] = on;
                if on {
                    if let Some(b) = self.cfg.beat_key(note) {
                        let playing = self.deck_status.beat().is_some();
                        self.cfg.apply_beat_key(b, playing); // Start/Stopp macht die Engine
                    }
                    if note < self.view_base || note > self.view_base + 24 {
                        self.view_base = ((note / 12) * 12).min(103);
                    }
                    let k = self.cfg.keymap[note as usize];
                    if k >= 0 {
                        self.focus = k as usize; // Engine macht das selbst auch
                    }
                    if self.edit {
                        let extend = now - self.last_key_sel < 3.0;
                        self.select_key(note, now, extend);
                    }
                }
            }
            Ev::Cc { cc, val, .. } => {
                if (KNOB_BASE_CC..KNOB_BASE_CC + NUM_KNOBS as u8).contains(&cc) {
                    let k = (cc - KNOB_BASE_CC) as usize;
                    self.cfg.apply_knob(self.focus, k, val);
                    self.knob_flash[k] = now;
                    if self.edit {
                        self.sel = Sel::Knob(k);
                    }
                } else if cc == 1 {
                    self.modw = val as f32 / 127.0;
                }
            }
            Ev::Bend(b) => self.bend = b,
            Ev::Mix(m) => {
                let strip = match m {
                    MixEv::Knob { strip, .. } | MixEv::Fader { strip, .. } => Some(strip),
                    MixEv::Mute(s) | MixEv::Rec(s) | MixEv::SoloMute(s) => Some(s),
                    _ => None,
                };
                match m {
                    MixEv::Rec(_) | MixEv::SoloMute(_) => {
                        // Start/Stop/Aufnahme/Löschen macht die Engine; die Noten eines
                        // Noten-Loops gehören aber der Oberfläche
                        if let MixEv::SoloMute(s) = m {
                            if self.cfg.decks[s].kind == DeckKind::Notes {
                                self.clear_notes(s);
                            }
                        }
                        self.solo_used = true;
                    }
                    MixEv::Solo => {
                        self.solo_down = Some(now);
                        self.solo_used = false;
                    }
                    MixEv::SoloUp => {
                        self.solo_up_seen = true;
                        if self.solo_down.take().is_some() && !self.solo_used {
                            self.keep_take();
                        }
                    }
                    MixEv::BankLeft | MixEv::BankRight => {
                        if let Sel::Deck(i) = self.sel {
                            self.step_song(i, if m == MixEv::BankLeft { -1 } else { 1 });
                        }
                    }
                    _ => self.cfg.apply_mix(m),
                }
                if let Some(s) = strip {
                    self.mix_flash[s] = now;
                    if self.edit {
                        self.sel = Sel::Deck(s);
                        self.cfg.show_midimix = true;
                    }
                }
            }
        }
    }

    fn tick(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        while let Ok(e) = self.rx.try_recv() {
            self.on_event(e, now);
        }
        // SOLO ohne Note-Off beim Loslassen: nach kurzer Zeit „Behalten“
        if let Some(t0) = self.solo_down {
            if !self.solo_up_seen && now - t0 > 1.2 {
                self.solo_down = None;
                if !self.solo_used {
                    self.keep_take();
                }
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.deck_events(ctx);
        self.note_loop_events();
        self.rec_events_tick();
        if self.last_scan.elapsed() > Duration::from_secs(2) {
            self.last_scan = Instant::now();
            self.midi.refresh();
        }
        if self.last_theme_check.elapsed() > Duration::from_secs(1) {
            self.last_theme_check = Instant::now();
            let m = theme::mtime();
            if m != self.theme_mtime {
                self.theme_mtime = m;
                self.theme = theme::load();
                self.theme.apply(ctx);
            }
        }
        let typing = ctx.egui_wants_keyboard_input();
        if !typing && ctx.input(|i| i.key_pressed(Key::E)) {
            self.edit = !self.edit;
        }
        if !typing && ctx.input(|i| i.key_pressed(Key::R)) {
            self.keep_take();
        }
        if !typing && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            self.undo_notes();
        }
        // Leertaste = Beat. Vorher „verbrauchen“, damit kein fokussierter Knopf mitklickt.
        if !typing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
            let _ = self.tx.send(Cmd::BeatToggle);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.sel = Sel::None;
            self.learn = None;
            self.learn_single = None;
        }
    }

    fn sync(&mut self) {
        if self.cfg != self.sent {
            let _ = self.tx.send(Cmd::Config(Box::new(self.cfg.clone())));
            self.sent = self.cfg.clone();
            self.unsaved = true;
        }
        if let Some(i) = self.audition.take() {
            let _ = self.tx.send(Cmd::PadHit(i, 0.9));
        }
        if self.unsaved && self.last_save.elapsed() > Duration::from_millis(1500) {
            self.cfg.save();
            self.unsaved = false;
            self.last_save = Instant::now();
        }
    }

    // ------------------------------------------------------------ Kopfzeile

    fn top_bar(&mut self, ui: &mut Ui) {
        let t = self.theme;
        ui.horizontal(|ui| {
            ui.label(RichText::new("◆").color(t.accent).font(bold(18.0)));
            ui.label(RichText::new("cinesynth").font(bold(18.0)));
            ui.add_space(8.0);
            let en = self.cfg.english;
            let lang_btn = ui.add(Button::new(RichText::new(if en { "EN" } else { "DE" }).font(bold(12.0))).corner_radius(6).min_size(vec2(34.0, 24.0)));
            if lang_btn
                .on_hover_text(if en { "Language: English → click for German (Deutsch)" } else { "Sprache: Deutsch → klicken für Englisch (English)" })
                .clicked()
            {
                self.cfg.english = !en;
                lang::set_en(self.cfg.english);
            }
            ui.add_space(8.0);

            // Geräte-Menü
            let connected: Vec<String> = self.midi.conns.iter().map(|(n, _)| short_port(n)).collect();
            let (dot, txt, col) = if connected.is_empty() {
                ("○", l("kein Controller", "no controller").to_string(), t.red)
            } else {
                ("●", connected.join(" · "), t.green)
            };
            ui.menu_button(RichText::new(format!("{dot} {txt}")).color(col), |ui| {
                ui.label(RichText::new(l("MIDI-Eingänge", "MIDI inputs")).color(t.fg_dim));
                for name in Midi::port_names() {
                    if name.contains("cinesynth") {
                        continue;
                    }
                    let mut on = self.midi.is_connected(&name);
                    if ui.checkbox(&mut on, short_port(&name)).changed() {
                        if on { self.midi.connect(&name) } else { self.midi.disconnect(&name) }
                    }
                }
                ui.separator();
                if ui.button(l("⟳ Pads einlernen", "⟳ Learn pads")).clicked() {
                    self.start_learn();
                    ui.close();
                }
                match &self.audio {
                    Ok(a) => ui.label(RichText::new(lf!("Audio läuft · {}", "Audio running · {}", a.info)).color(t.fg_dim)),
                    Err(e) => ui.label(RichText::new(lf!("Audio-Fehler: {}", "Audio error: {}", e)).color(t.red)),
                };
            });
            if self.audio.is_err() {
                ui.label(RichText::new(l("Audio-Fehler", "Audio error")).color(t.red));
            }
            ui.add_space(6.0);
            let mm = self.cfg.show_midimix;
            if chip_small(ui, t, if mm { l("MIDImix  an", "MIDImix  on") } else { l("MIDImix  aus", "MIDImix  off") }, mm, t.accent).on_hover_text(l("MIDImix-Mischpult mit 8 Lied-Spuren ein-/ausblenden", "Show/hide the MIDImix mixer with 8 song tracks")).clicked() {
                self.cfg.show_midimix = !mm;
                if mm && matches!(self.sel, Sel::Deck(_)) {
                    self.sel = Sel::None;
                }
            }
            let lo = self.cfg.show_looper;
            if chip_small(ui, t, if lo { l("♫ Looper  an", "♫ Looper  on") } else { l("♫ Looper  aus", "♫ Looper  off") }, lo, t.accent)
                .on_hover_text(l("Looper ein-/ausblenden: Noten aufnehmen, im Raster sehen und ändern", "Show/hide the looper: record notes, see and change them in a grid"))
                .clicked()
            {
                self.cfg.show_looper = !lo;
                self.looper_scroll = !lo;
            }
            if self.learn.is_some() && ui.button(RichText::new(l("✕ Einlernen abbrechen", "✕ Cancel learning")).color(t.yellow)).clicked() {
                self.learn = None;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new(RichText::new("■").color(t.red)).min_size(vec2(32.0, 30.0)))
                    .on_hover_text(l("Panik: alle Töne sofort aus", "Panic: stop all sounds now"))
                    .clicked()
                {
                    let _ = self.tx.send(Cmd::Panic);
                }
                ui.add_space(4.0);
                let keep_txt = if self.saving { l("… speichert", "… saving") } else { l("●  Behalten", "●  Keep") };
                let keep = ui.add(
                    Button::new(RichText::new(keep_txt).font(bold(15.0)).color(t.bg))
                        .fill(t.red)
                        .corner_radius(8)
                        .min_size(vec2(130.0, 30.0)),
                );
                if keep
                    .on_hover_text(lf!(
                        "Speichert, was du in den letzten {} Minuten gespielt hast:\nWAV (Klang) + MIDI (Noten, für Renoise).\nAuch: Taste R oder SOLO am MIDImix.",
                        "Saves what you played in the last {} minutes:\nWAV (audio) + MIDI (notes, for Renoise).\nAlso: key R or SOLO on the MIDImix.",
                        rec::MINUTES
                    ))
                    .clicked()
                {
                    self.keep_take();
                }
                if ui.available_width() < 330.0 {
                    return;
                }
                ui.add_space(10.0);
                ui.add(Slider::new(&mut self.cfg.master, 0.0..=1.0).show_value(false).trailing_fill(true)).on_hover_text(format!("{} · {}", l("Gesamtlautstärke von allem", "Overall volume of everything"), vol_db_text(self.cfg.master)));
                ui.label(RichText::new("Master").color(t.fg_dim));
                if ui.available_width() > 260.0 {
                    ui.add_space(10.0);
                    self.scope_ui(ui);
                }
            });
        });
        // Meldung nach dem Speichern
        if let Some((msg, ok, _, dir)) = self.toast.clone() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(msg).color(if ok { t.green } else { t.yellow }).font(bold(13.0)));
                if let Some(d) = dir {
                    if ui.small_button(l("Ordner öffnen", "Open folder")).clicked() {
                        paths::open_folder(&d);
                    }
                    ui.label(RichText::new(l("· MIDI-Datei einfach in Renoise ziehen", "· just drag the MIDI file into Renoise")).color(t.fg_dim));
                }
                if ui.small_button("✕").clicked() {
                    self.toast = None;
                }
            });
        }
    }

    fn scope_ui(&self, ui: &mut Ui) {
        let t = self.theme;
        let (rect, resp) = ui.allocate_exact_size(vec2(240.0, 34.0), Sense::hover());
        resp.on_hover_text(l("So sieht dein Klang gerade aus (Oszilloskop)", "What your sound looks like right now (oscilloscope)"));
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 6.0, t.bg_darker);
        let s = self.scope.read(1400);
        let start = (1..700).find(|&i| s[i - 1] <= 0.0 && s[i] > 0.0).unwrap_or(0);
        let n = 600;
        let pts: Vec<Pos2> = (0..n)
            .map(|i| {
                let v = s[start + i].clamp(-1.0, 1.0);
                pos2(rect.left() + rect.width() * i as f32 / n as f32, rect.center().y - v * rect.height() * 0.45)
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new(1.5, t.accent)));
    }

    // ------------------------------------------------------------ Controller-Bild

    fn controller(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let now = ui.input(|i| i.time);
        let w = ui.available_width().min(1200.0);
        let h = w * 0.44;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let o = rect.min;
        let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(o + vec2(x0 * w, y0 * h), o + vec2(x1 * w, y1 * h));
        let p = ui.painter().clone();

        // Gehäuse
        let border = if self.edit { t.yellow } else { t.bg_light };
        p.rect(rect, 16.0, t.bg_darker, Stroke::new(if self.edit { 2.5 } else { 1.5 }, border), StrokeKind::Inside);

        // --- links: EDIT, Oktave, Bank, Joystick
        let edit_r = r(0.025, 0.06, 0.165, 0.18);
        let er = ui.interact(edit_r, ui.scope_id().with("edit"), Sense::click());
        let ef = if self.edit { t.yellow } else if er.hovered() { t.selection } else { t.bg_light };
        p.rect_filled(edit_r, 8.0, ef);
        p.text(edit_r.center(), Align2::CENTER_CENTER, "EDIT", bold(20.0), if self.edit { t.bg } else { t.fg });
        if er.on_hover_text(l("Bearbeiten an/aus (Taste E)", "Edit on/off (key E)")).clicked() {
            self.edit = !self.edit;
        }

        let small_btn = |ui: &mut Ui, rr: Rect, id: &str, txt: &str, on: bool, tip: &str| -> bool {
            let resp = ui.interact(rr, ui.scope_id().with(id), Sense::click()).on_hover_text(tip);
            let f = if on { t.accent } else if resp.hovered() { t.selection } else { t.bg_light };
            p.rect_filled(rr, 6.0, f);
            p.text(rr.center(), Align2::CENTER_CENTER, txt, reg((w * 0.0105).clamp(8.0, 12.0)), if on { t.bg } else { t.fg });
            resp.clicked()
        };
        if small_btn(ui, r(0.025, 0.21, 0.092, 0.28), "octdn", "◀ OCT", false, l("Bild der Tastatur eine Oktave nach links schieben (tiefere Töne sehen)", "Shift the keyboard view one octave left (see lower notes)")) {
            self.view_base = self.view_base.saturating_sub(12);
        }
        if small_btn(ui, r(0.098, 0.21, 0.165, 0.28), "octup", "OCT ▶", false, l("Bild der Tastatur eine Oktave nach rechts schieben (höhere Töne sehen)", "Shift the keyboard view one octave right (see higher notes)")) {
            self.view_base = (self.view_base + 12).min(96);
        }
        if small_btn(ui, r(0.025, 0.30, 0.092, 0.37), "banka", "BANK A", self.bank == 0, l("Pads 1–8 der Bank A zeigen (am MPK: Taste BANK A)", "Show pads 1–8 of bank A (on the MPK: BANK A button)")) {
            self.bank = 0;
        }
        if small_btn(ui, r(0.098, 0.30, 0.165, 0.37), "bankb", "BANK B", self.bank == 1, l("Pads 1–8 der Bank B zeigen – 8 weitere Drum-Sounds (am MPK: Taste BANK B)", "Show pads 1–8 of bank B – 8 more drum sounds (on the MPK: BANK B button)")) {
            self.bank = 1;
        }
        // Joystick
        let jr = Rect::from_center_size(r(0.025, 0.39, 0.165, 0.50).center(), vec2(h * 0.11, h * 0.11));
        let jresp = ui.interact(jr, ui.scope_id().with("joy"), Sense::click())
            .on_hover_text(l("Joystick: links/rechts = Ton nach unten/oben ziehen · nach oben = Ton zittern lassen", "Joystick: left/right = bend the note down/up · up = make the note tremble"));
        let jsel = self.sel == Sel::Joy;
        p.rect(jr, 8.0, t.bg_dark, Stroke::new(if jsel { 2.0 } else { 1.0 }, if jsel { t.yellow } else { t.bg_light }), StrokeKind::Inside);
        let jp = jr.center() + vec2(self.bend * jr.width() * 0.4, -self.modw * jr.height() * 0.4);
        p.circle_filled(jp, h * 0.018, if self.bend.abs() > 0.02 || self.modw > 0.02 { t.accent } else { t.fg_dim });
        if jresp.clicked() {
            self.sel = Sel::Joy;
        }

        // --- Mitte: Pads (unten PAD 1–4, oben PAD 5–8 wie am MPK Mini MK3)
        let (px0, px1, py0, py1) = (0.19, 0.585, 0.06, 0.50);
        let gap = 0.012;
        let pw = (px1 - px0 - gap * 3.0) / 4.0;
        let ph = (py1 - py0 - gap) / 2.0;
        for j in 0..8 {
            let i = self.bank * 8 + j;
            let col = (j % 4) as f32;
            let row = if j < 4 { 1.0 } else { 0.0 };
            let x0 = px0 + col * (pw + gap);
            let y0 = py0 + row * (ph + gap * 1.6);
            let pr = r(x0, y0, x0 + pw, y0 + ph);
            let resp = ui.interact(pr, ui.scope_id().with(("pad", i)), Sense::click());
            let resp = if resp.hovered() {
                let k = self.cfg.pads[i].kind;
                resp.on_hover_text(lf!("{} – {}\nKlick = anhören und auswählen\nAnderen Sound: unten aussuchen oder 🎲 würfeln", "{} – {}\nClick = listen and select\nOther sound: pick one below or roll 🎲", k.name(), k.hint()))
            } else {
                resp
            };
            let flash = (1.0 - (now - self.pad_flash[i]) as f32 / 0.25).clamp(0.0, 1.0);
            let pad = self.cfg.pads[i];
            let base = if pad.kind == DrumKind::Off { t.bg_dark } else { t.bg_light };
            let fill = mix(if resp.hovered() { t.selection } else { base }, t.accent, flash);
            let target = self.learn == Some(i) || self.learn_single == Some(i);
            let sel = self.sel == Sel::Pad(i) || target;
            let fill = if target { mix(t.bg_light, t.yellow, 0.35 + 0.25 * (now * 6.0).sin().abs() as f32) } else { fill };
            p.rect(pr, 8.0, fill, Stroke::new(if sel { 3.0 } else { 1.0 }, if sel { t.yellow } else { t.bg_light }), StrokeKind::Inside);
            p.text(pr.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, format!("PAD {}", j + 1), reg(11.0), t.fg_dim);
            let label_col = if flash > 0.5 { t.bg } else if pad.kind == DrumKind::Off { t.fg_dim } else { t.fg };
            if target {
                p.text(pr.center(), Align2::CENTER_CENTER, l("HIER", "HERE"), bold(16.0), t.fg);
            } else {
                p.text(pr.center(), Align2::CENTER_CENTER, pad.kind.name(), bold(15.0), label_col);
            }
            if self.learn.is_some() || self.edit {
                p.text(pr.right_top() + vec2(-8.0, 6.0), Align2::RIGHT_TOP, if self.cfg.pad_notes[i] > 127 { "♪?".to_string() } else { format!("♪{}", self.cfg.pad_notes[i]) }, reg(10.0), t.fg_dim);
            }
            if pad.tune.abs() > 0.1 {
                p.text(pr.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_BOTTOM, format!("{:+.0}", pad.tune), reg(11.0), t.fg_dim);
            }
            if resp.clicked() {
                self.sel = Sel::Pad(i);
                self.pad_flash[i] = now;
                let _ = self.tx.send(Cmd::PadHit(i, 0.9));
            }
        }

        // --- rechts: 8 Knobs (oben K1–K4, unten K5–K8)
        let focus_sound = self.focus;
        for k in 0..NUM_KNOBS {
            let col = (k % 4) as f32;
            let row = (k / 4) as f32;
            let cx = 0.645 + col * 0.0975;
            let cy = 0.16 + row * 0.22;
            let c = o + vec2(cx * w, cy * h);
            let rad = h * 0.07;
            let hit = Rect::from_center_size(c + vec2(0.0, rad * 0.4), vec2(rad * 2.6, rad * 3.0));
            let resp = ui.interact(hit, ui.scope_id().with(("knob", k)), Sense::click_and_drag());
            let pidx = self.cfg.knobs[k];
            let resp = if resp.hovered() && !resp.dragged() {
                let info = &PARAMS[pidx];
                resp.on_hover_text(lf!("K{} → {} von „{}“\n{}\nZiehen = drehen · Klick = anderen Regler auf diesen Knob legen", "K{} → {} of \"{}\"\n{}\nDrag = turn · Click = put a different control on this knob", k + 1, info.name(), self.cfg.sounds[focus_sound].name, info.help()))
            } else {
                resp
            };
            let val = &mut self.cfg.sounds[focus_sound].params[pidx];
            if resp.dragged() {
                let d = resp.drag_delta();
                *val = (*val + (d.x - d.y) * 0.005).clamp(0.0, 1.0);
            }
            if resp.clicked() || resp.drag_started() {
                self.sel = Sel::Knob(k);
            }
            let flash = (1.0 - (now - self.knob_flash[k]) as f32 / 0.4).clamp(0.0, 1.0);
            let sel = self.sel == Sel::Knob(k);
            let color = t.sound_color(focus_sound);
            draw_knob(&p, c, rad, *val, color, t, sel, flash);
            let name = PARAMS[pidx].name();
            let fit = (0.0975 * w * 0.92 / (name.chars().count() as f32 * 0.62)).clamp(8.0, 12.0);
            p.text(c + vec2(0.0, rad + 14.0), Align2::CENTER_CENTER, name, reg(fit), t.fg);
            p.text(c - vec2(rad + 2.0, rad + 2.0), Align2::LEFT_TOP, format!("K{}", k + 1), reg(10.0), t.fg_dim);
            if resp.hovered() || resp.dragged() {
                p.text(c, Align2::CENTER_CENTER, display(pidx, *val), reg(10.0), t.fg);
            }
        }

        // --- Tastatur
        let (kx0, kx1, ky0, ky1) = (0.02, 0.98, 0.62, 0.965);
        let kr = r(kx0, ky0, kx1, ky1);
        let base = self.view_base;
        let whites: Vec<u8> = (base..=base + 24).filter(|&n| !is_black(n)).collect();
        let ww = kr.width() / whites.len() as f32;
        let key_rect = |n: u8| -> Rect {
            if !is_black(n) {
                let idx = whites.iter().position(|&x| x == n).unwrap_or(0) as f32;
                Rect::from_min_size(pos2(kr.left() + idx * ww, kr.top()), vec2(ww, kr.height()))
            } else {
                let idx = whites.iter().position(|&x| x == n - 1).unwrap_or(0) as f32 + 1.0;
                let bw = ww * 0.6;
                Rect::from_min_size(pos2(kr.left() + idx * ww - bw / 2.0, kr.top()), vec2(bw, kr.height() * 0.62))
            }
        };
        let notes: Vec<u8> = (base..=base + 24).collect();

        // Zonen-Leiste über den Tasten
        let zy0 = o.y + 0.545 * h;
        let zy1 = o.y + 0.60 * h;
        // Zone = Sound-Index, oder 100+Beat bzw. 99 = Beat-Stopp
        let zone = |n: u8| -> i16 {
            match self.cfg.beat_key(n) {
                Some(b) if b >= 0 => 100 + b as i16,
                Some(_) => 99,
                None => self.cfg.keymap[n as usize] as i16,
            }
        };
        let playing_beat = self.deck_status.beat().map(|_| self.cfg.beat.style);
        let mut i = 0;
        while i < notes.len() {
            let z = zone(notes[i]);
            let s = self.cfg.keymap[notes[i] as usize];
            let mut j = i;
            while j + 1 < notes.len() && zone(notes[j + 1]) == z {
                j += 1;
            }
            let x0 = key_rect(notes[i]).left().max(kr.left());
            let x1 = key_rect(notes[j]).right().min(kr.right());
            let zr = Rect::from_min_max(pos2(x0 + 1.5, zy0), pos2(x1 - 1.5, zy1));
            if z >= 99 {
                // Beat-Tasten: grün, pro Taste ein Kästchen mit Kurzname
                for n in notes[i]..=notes[j] {
                    let kr3 = key_rect(n);
                    let br = Rect::from_min_max(pos2(kr3.left() + 1.5, zy0), pos2(kr3.right() - 1.5, zy1));
                    let b = self.cfg.beat_key(n).unwrap_or(-1);
                    let live = b >= 0 && playing_beat == Some(b as usize);
                    p.rect_filled(br, 6.0, if live { t.green } else { mix(t.bg_darker, t.green, 0.3) });
                    let label = if b >= 0 { BEAT_STYLES[b as usize].name() } else { l("■ Stopp", "■ Stop") };
                    let short: String = label.chars().take(((br.width() / 6.5) as usize).max(2)).collect();
                    p.text(br.center(), Align2::CENTER_CENTER, short, reg(10.0), if live { t.bg } else { t.fg });
                }
            } else if s >= 0 {
                let c = t.sound_color(s as usize);
                p.rect_filled(zr, 6.0, mix(t.bg_darker, c, 0.35));
                p.rect_stroke(zr, 6.0, Stroke::new(1.0, c), StrokeKind::Inside);
                let name = &self.cfg.sounds[s as usize].name;
                p.text(zr.center(), Align2::CENTER_CENTER, name, reg(12.0), t.fg);
            } else {
                p.rect_stroke(zr, 6.0, Stroke::new(1.0, t.bg_light), StrokeKind::Inside);
                p.text(zr.center(), Align2::CENTER_CENTER, l("stumm", "muted"), reg(11.0), t.fg_dim);
            }
            i = j + 1;
        }

        let in_sel = |n: u8| matches!(self.sel, Sel::Keys { lo, hi } if n >= lo && n <= hi);
        for &n in notes.iter().filter(|&&n| !is_black(n)) {
            let kr2 = key_rect(n).shrink2(vec2(1.0, 0.0));
            let s = self.cfg.keymap[n as usize];
            let beat = self.cfg.beat_key(n).is_some();
            let c = if beat { t.green } else if s >= 0 { t.sound_color(s as usize) } else { t.fg_dim };
            let pressed = self.held[n as usize] || self.mouse_note == Some(n);
            let fill = if pressed { c } else if beat || s >= 0 { mix(t.fg_light, c, 0.28) } else { mix(t.fg_light, t.bg, 0.55) };
            p.rect_filled(kr2, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, fill);
            if in_sel(n) {
                p.rect_stroke(kr2, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, Stroke::new(3.0, t.yellow), StrokeKind::Inside);
            }
            if n % 12 == 0 {
                p.text(kr2.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_BOTTOM, note_name(n), reg(11.0), t.bg_dark);
            }
        }
        for &n in notes.iter().filter(|&&n| is_black(n)) {
            let kr2 = key_rect(n);
            let s = self.cfg.keymap[n as usize];
            let c = if self.cfg.beat_key(n).is_some() { t.green } else if s >= 0 { t.sound_color(s as usize) } else { t.fg_dim };
            let pressed = self.held[n as usize] || self.mouse_note == Some(n);
            let fill = if pressed { c } else { mix(t.bg_darker, c, 0.30) };
            p.rect_filled(kr2, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, fill);
            if in_sel(n) {
                p.rect_stroke(kr2, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, Stroke::new(3.0, t.yellow), StrokeKind::Inside);
            }
        }

        // Maus auf der Tastatur
        let kresp = ui.interact(kr, ui.scope_id().with("keys"), Sense::click_and_drag());
        let kresp = if kresp.hovered() && !kresp.is_pointer_button_down_on() {
            kresp.on_hover_text(l("Klick = Ton spielen und Tasten auswählen · Shift+Klick = Bereich\nDie farbige Leiste zeigt, welcher Sound wo liegt", "Click = play a note and select keys · Shift+click = range\nThe coloured bar shows which sound is where"))
        } else {
            kresp
        };
        let note_at = |pos: Pos2| -> Option<u8> {
            notes.iter().copied().filter(|&n| is_black(n)).find(|&n| key_rect(n).contains(pos))
                .or_else(|| notes.iter().copied().filter(|&n| !is_black(n)).find(|&n| key_rect(n).contains(pos)))
        };
        let down = ui.input(|i| i.pointer.primary_down());
        let pos = ui.input(|i| i.pointer.interact_pos());
        if kresp.is_pointer_button_down_on() {
            if let Some(n) = pos.and_then(note_at) {
                if self.mouse_note != Some(n) {
                    if let Some(old) = self.mouse_note.take() {
                        let _ = self.tx.send(Cmd::Note { ch: 0, note: old, vel: 0, on: false });
                    }
                    let _ = self.tx.send(Cmd::Note { ch: 0, note: n, vel: 100, on: true });
                    if let Some(b) = self.cfg.beat_key(n) {
                        let playing = self.deck_status.beat().is_some();
                        self.cfg.apply_beat_key(b, playing);
                    }
                    let k = self.cfg.keymap[n as usize];
                    if k >= 0 {
                        self.focus = k as usize;
                    }
                    if kresp.drag_started() || kresp.is_pointer_button_down_on() && self.mouse_note.is_none() {
                        let shift = ui.input(|i| i.modifiers.shift);
                        self.select_key(n, now, shift);
                    }
                    self.mouse_note = Some(n);
                }
            }
        }
        if !down {
            if let Some(old) = self.mouse_note.take() {
                let _ = self.tx.send(Cmd::Note { ch: 0, note: old, vel: 0, on: false });
            }
        }
    }

    // ------------------------------------------------------------ Beat-Leiste

    fn beat_bar(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let step = self.deck_status.beat();
        let on = step.is_some();
        let w = ui.available_width().min(1200.0);
        Frame::new()
            .fill(t.bg_darker)
            .stroke(Stroke::new(if on { 2.0 } else { 1.5 }, if on { t.green } else { t.bg_light }))
            .corner_radius(16)
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(w - 32.0);
                ui.horizontal_wrapped(|ui| {
                    let (txt, fill, fg) = if on { (l("■  Beat stoppen", "■  Stop beat"), t.green, t.bg) } else { (l("▶  Beat starten", "▶  Start beat"), t.bg_light, t.fg) };
                    let b = ui.add(Button::new(RichText::new(txt).font(bold(16.0)).color(fg)).fill(fill).corner_radius(8).min_size(vec2(170.0, 38.0)));
                    if b.on_hover_text(l("Startet einen fertigen Rhythmus – du spielst einfach dazu.\nAuch mit der Leertaste.", "Starts a ready-made rhythm – you just play along.\nAlso with the space bar.")).clicked() {
                        let _ = self.tx.send(Cmd::BeatToggle);
                    }
                    ui.add_space(8.0);
                    let mut pick = None;
                    for (i, st) in BEAT_STYLES.iter().enumerate() {
                        if chip_small(ui, t, st.name(), self.cfg.beat.style == i, t.green).on_hover_text(st.hint()).clicked() {
                            pick = Some(i);
                        }
                    }
                    if chip_small(ui, t, "🎲", false, t.green).on_hover_text(l("Zufälligen Rhythmus wählen", "Pick a random rhythm")).clicked() {
                        let cur = self.cfg.beat.style;
                        let r = self.rand(BEAT_STYLES.len() - 1);
                        pick = Some(if r >= cur { r + 1 } else { r });
                    }
                    if let Some(i) = pick {
                        self.cfg.beat.style = i;
                        if !on {
                            let _ = self.tx.send(Cmd::BeatToggle);
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("Tempo").color(t.fg_dim)).on_hover_text(l("Wie schnell alles läuft (Schläge pro Minute). Gilt für Beat, Echo und die MIDI-Aufnahme.", "How fast everything runs (beats per minute). Applies to the beat, echo and the MIDI recording."));
                    let bpm = &mut self.cfg.beat.bpm;
                    if ui.add(Button::new("−").min_size(vec2(26.0, 26.0))).on_hover_text(l("langsamer", "slower")).clicked() {
                        *bpm = (*bpm - 1.0).max(BPM_MIN);
                    }
                    ui.add(DragValue::new(bpm).range(BPM_MIN..=BPM_MAX).speed(0.3).fixed_decimals(0).suffix(" BPM"))
                        .on_hover_text(l("Ziehen oder anklicken und eine Zahl eintippen.\n90 = gemütlich · 122 = Techno · 140 = schnell", "Drag, or click and type a number.\n90 = relaxed · 122 = techno · 140 = fast"));
                    if ui.add(Button::new("+").min_size(vec2(26.0, 26.0))).on_hover_text(l("schneller", "faster")).clicked() {
                        *bpm = (*bpm + 1.0).min(BPM_MAX);
                    }
                    let tap = ui.add(Button::new("Tap").min_size(vec2(40.0, 26.0)))
                        .on_hover_text(l("Im Takt mehrmals klicken – das Tempo passt sich an (z. B. an ein Lied)", "Click several times in time – the tempo follows (e.g. to match a song)"));
                    if tap.clicked() {
                        let now = ui.input(|i| i.time);
                        if self.taps.last().is_some_and(|&l| now - l > 2.0) {
                            self.taps.clear();
                        }
                        self.taps.push(now);
                        if self.taps.len() > 5 {
                            self.taps.remove(0);
                        }
                        if self.taps.len() >= 2 {
                            let avg = (self.taps[self.taps.len() - 1] - self.taps[0]) / (self.taps.len() - 1) as f64;
                            self.cfg.beat.bpm = ((60.0 / avg) as f32).clamp(BPM_MIN, BPM_MAX).round();
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(l("Lautstärke", "Volume")).color(t.fg_dim));
                    ui.add(Slider::new(&mut self.cfg.beat.vol, 0.0..=1.0).show_value(false).trailing_fill(true)).on_hover_text(format!("{} · {}", l("Wie laut der Beat ist", "How loud the beat is"), vol_db_text(self.cfg.beat.vol)));
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    // Klang des Beats: gilt für alle Schläge des Beats, nicht für die Pads
                    ui.label(RichText::new(l("KLANG", "SOUND")).color(t.fg_dim).font(reg(12.0)))
                        .on_hover_text(l("Klang des Beats. Doppelklick auf einen Regler = Grundstellung. Die Pads bleiben, wie sie sind.", "Sound of the beat. Double-click a knob = default. The pads stay as they are."));
                    let b = &mut self.cfg.beat;
                    let bright_txt = if (b.bright - 0.5).abs() < 0.02 { l("normal", "normal").to_string() } else if b.bright < 0.5 { lf!("dunkler {:.0}%", "darker {:.0}%", (0.5 - b.bright) * 200.0) } else { lf!("heller {:.0}%", "brighter {:.0}%", (b.bright - 0.5) * 200.0) };
                    knob(ui, t, &mut b.bright, 0.5, l("Helligkeit", "Brightness"), bright_txt, t.green)
                        .on_hover_text(l("Links = dumpf und weich · Mitte = normal · rechts = mehr Höhen, mehr Zisch", "Left = muffled and soft · centre = normal · right = more highs, more sizzle"));
                    let drive_txt = if b.drive < 0.01 { l("sauber", "clean").to_string() } else { format!("{:.0}%", b.drive * 100.0) };
                    knob(ui, t, &mut b.drive, 0.0, l("Härte", "Hardness"), drive_txt, t.green)
                        .on_hover_text(l("Verzerrung: links = sauber · rechts = hart und dreckig (für Tekk ganz aufdrehen)", "Distortion: left = clean · right = hard and dirty (crank it for tekk)"));
                    let semis = b.tune_semis();
                    knob(ui, t, &mut b.tune, 0.5, l("Tonhöhe", "Pitch"), format!("{:+.0} {}", semis, l("HT", "st")), t.green)
                        .on_hover_text(l("Alle Drums höher oder tiefer, in Halbtönen (±12). Tiefer = mehr Bass in der Kick", "All drums higher or lower, in semitones (±12). Lower = more bass in the kick"));
                    let len_txt = if (b.length - 0.5).abs() < 0.02 { l("normal", "normal").to_string() } else { format!("{:+.0}%", (b.length - 0.5) * 200.0) };
                    knob(ui, t, &mut b.length, 0.5, l("Länge", "Length"), len_txt, t.green)
                        .on_hover_text(l("Wie lang jeder Schlag ausklingt: links = kurz und knackig · rechts = lang und dröhnend", "How long each hit rings: left = short and tight · right = long and booming"));
                    let rev_txt = if (b.reverb - 0.5).abs() < 0.02 { l("normal", "normal").to_string() } else { format!("{:.0}%", b.reverb * 100.0) };
                    knob(ui, t, &mut b.reverb, 0.5, l("Hall", "Reverb"), rev_txt, t.green)
                        .on_hover_text(l("Links = trocken · Mitte = wie der Stil gebaut ist · rechts = großer Raum", "Left = dry · centre = as the style is built · right = big room"));
                    if ui.button(l("Zurücksetzen", "Reset")).on_hover_text(l("Alle Klang-Regler des Beats zurück", "Reset all beat sound knobs")).clicked() {
                        self.cfg.beat.reset_sound();
                    }
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    // 16 Lichter: jeder Kreis = eine Sechzehntel, 4 Gruppen = 4 Schläge
                    let (rect, _) = ui.allocate_exact_size(vec2(16.0 * 22.0 + 3.0 * 8.0, 18.0), Sense::hover());
                    let p = ui.painter_at(rect);
                    let st = &BEAT_STYLES[self.cfg.beat.style];
                    let nbars = st.bars();
                    let bar = step.map(|s| s / BEAT_STEPS % nbars).unwrap_or(0);
                    for i in 0..BEAT_STEPS {
                        let x = rect.left() + 11.0 + i as f32 * 22.0 + (i / 4) as f32 * 8.0;
                        let c = pos2(x, rect.center().y);
                        let at = bar * BEAT_STEPS + i;
                        let on_step = |tr: &BeatTrack| tr.pat.as_bytes()[at % tr.pat.len()] != b'.';
                        let kick = st.tracks.iter().any(|tr| matches!(tr.kind, DrumKind::Kick | DrumKind::TekkKick) && on_step(tr));
                        let hit = st.tracks.iter().any(on_step);
                        let base = if kick { mix(t.bg_light, t.green, 0.45) } else if hit { t.bg_light } else { t.bg_dark };
                        let col = if step.map(|s| s % BEAT_STEPS) == Some(i) { t.green } else { base };
                        p.circle_filled(c, if i % 4 == 0 { 7.0 } else { 5.5 }, col);
                    }
                    ui.add_space(12.0);
                    if nbars > 1 {
                        ui.label(RichText::new(lf!("Takt {}/{}", "Bar {}/{}", bar + 1, nbars)).color(if step.is_some() { t.green } else { t.fg_dim }).font(bold(13.0)))
                            .on_hover_text(l("Dieser Beat ist mehrere Takte lang – z. B. kommt der Film-Schlag nur am Anfang", "This beat is several bars long – e.g. the film hit only comes at the start"));
                    }
                    ui.label(RichText::new(st.hint()).color(t.fg_dim));
                });
            });
    }

    // ------------------------------------------------------------ MIDImix-Bild

    fn midimix(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let now = ui.input(|i| i.time);
        let w = ui.available_width().min(1200.0);
        let h = w * 0.46;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let o = rect.min;
        let p = ui.painter().clone();
        let connected = self.midi.has_midimix();
        let border = if self.edit { t.yellow } else { t.bg_light };
        p.rect(rect, 16.0, t.bg_darker, Stroke::new(if self.edit { 2.5 } else { 1.5 }, border), StrokeKind::Inside);
        p.text(o + vec2(w * 0.985, h * 0.05), Align2::RIGHT_TOP, "MIDIMIX", bold(20.0), t.fg);
        if !connected {
            p.text(o + vec2(w * 0.985, h * 0.12), Align2::RIGHT_TOP, l("nicht verbunden", "not connected"), reg(11.0), t.red);
        }
        let (x0, x1) = (0.025, 0.80);
        let sw = (x1 - x0) / NUM_DECKS as f32;
        let rows = [0.12f32, 0.245, 0.37];
        let rad = h * 0.045;
        for s in 0..NUM_DECKS {
            let cx = o.x + (x0 + sw * (s as f32 + 0.5)) * w;
            let col = t.sound_color(s);
            let sel = self.sel == Sel::Deck(s);
            let flash = (1.0 - (now - self.mix_flash[s]) as f32 / 0.3).clamp(0.0, 1.0);
            let strip_r = Rect::from_min_max(pos2(o.x + (x0 + sw * s as f32) * w + 2.0, o.y + h * 0.035), pos2(o.x + (x0 + sw * (s as f32 + 1.0)) * w - 2.0, o.y + h * 0.975));
            if sel {
                p.rect(strip_r, 10.0, mix(t.bg_darker, t.yellow, 0.06), Stroke::new(2.0, t.yellow), StrokeKind::Inside);
            } else if flash > 0.0 {
                p.rect_filled(strip_r, 10.0, mix(t.bg_darker, col, flash * 0.12));
            }
            // 3 Knobs
            for r in 0..3 {
                let c = pos2(cx, o.y + rows[r] * h);
                let hit = Rect::from_center_size(c, vec2(rad * 2.4, rad * 2.4));
                let resp = ui.interact(hit, ui.scope_id().with(("mmk", s, r)), Sense::click_and_drag());
                let d = &mut self.cfg.decks[s];
                if resp.dragged() {
                    let dd = resp.drag_delta();
                    d.knob[r] = (d.knob[r] + (dd.x - dd.y) * 0.005).clamp(0.0, 1.0);
                }
                if resp.double_clicked() {
                    d.knob[r] = d.fx[r].neutral();
                }
                if resp.clicked() || resp.drag_started() {
                    self.sel = Sel::Deck(s);
                }
                let d = &self.cfg.decks[s];
                draw_knob(&p, c, rad, d.knob[r], col, t, false, 0.0);
                p.text(c + vec2(0.0, rad + 7.0), Align2::CENTER_CENTER, d.fx[r].name(), reg(10.0), t.fg_dim);
                if resp.hovered() || resp.dragged() {
                    resp.on_hover_text(format!("{}: {}", d.fx[r].name(), d.fx[r].display(d.knob[r])));
                }
            }
            // MUTE + REC ARM
            let bw = sw * w * 0.62;
            let mute_r = Rect::from_center_size(pos2(cx, o.y + 0.465 * h), vec2(bw, h * 0.045));
            let rec_r = Rect::from_center_size(pos2(cx, o.y + 0.53 * h), vec2(bw, h * 0.045));
            let muted = self.cfg.decks[s].mute;
            let playing = self.deck_status.is_playing(s);
            let mresp = ui.interact(mute_r, ui.scope_id().with(("mute", s)), Sense::click());
            p.rect_filled(mute_r, 5.0, if muted { t.orange } else { mix(t.bg_light, t.orange, if mresp.hovered() { 0.35 } else { 0.15 }) });
            p.text(mute_r.center(), Align2::CENTER_CENTER, "MUTE", reg(10.0), if muted { t.bg } else { t.fg_dim });
            let rresp = ui.interact(rec_r, ui.scope_id().with(("rec", s)), Sense::click());
            let is_loop = self.cfg.decks[s].kind.is_loop();
            if is_loop {
                let (txt, fill) = self.loop_button(s, now);
                let bg = fill.unwrap_or(mix(t.bg_light, t.red, if rresp.hovered() { 0.35 } else { 0.15 }));
                p.rect_filled(rec_r, 5.0, bg);
                p.text(rec_r.center(), Align2::CENTER_CENTER, txt, reg(10.0), if fill.is_some() { t.bg } else { t.fg_dim });
            } else {
                p.rect_filled(rec_r, 5.0, if playing { t.red } else { mix(t.bg_light, t.red, if rresp.hovered() { 0.35 } else { 0.15 }) });
                p.text(rec_r.center(), Align2::CENTER_CENTER, if playing { "■ STOP" } else { "▶ START" }, reg(10.0), if playing { t.bg } else { t.fg_dim });
            }
            if mresp.clicked() {
                self.cfg.decks[s].mute = !muted;
                self.sel = Sel::Deck(s);
            }
            if rresp.clicked() {
                self.sel = Sel::Deck(s);
                let _ = self.tx.send(if is_loop { Cmd::LoopPress(s) } else { Cmd::DeckToggle(s) });
            }
            // Fader
            let ft = o.y + 0.59 * h;
            let fb = o.y + 0.84 * h;
            let track = Rect::from_min_max(pos2(cx - 3.0, ft), pos2(cx + 3.0, fb));
            p.rect_filled(track, 3.0, t.bg_dark);
            let vol = self.cfg.decks[s].vol;
            let fill_r = Rect::from_min_max(pos2(cx - 3.0, fb - (fb - ft) * vol), pos2(cx + 3.0, fb));
            p.rect_filled(fill_r, 3.0, mix(t.bg_dark, col, 0.7));
            let cap = Rect::from_center_size(pos2(cx, fb - (fb - ft) * vol), vec2(bw * 0.9, h * 0.03));
            p.rect(cap, 4.0, t.bg_light, Stroke::new(1.0, col), StrokeKind::Inside);
            p.line_segment([cap.left_center() + vec2(4.0, 0.0), cap.right_center() - vec2(4.0, 0.0)], Stroke::new(1.5, t.fg));
            let fresp = ui.interact(Rect::from_min_max(pos2(cx - bw / 2.0, ft - 8.0), pos2(cx + bw / 2.0, fb + 8.0)), ui.scope_id().with(("fader", s)), Sense::click_and_drag());
            if fresp.is_pointer_button_down_on() {
                if let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
                    self.cfg.decks[s].vol = (1.0 - (pp.y - ft) / (fb - ft)).clamp(0.0, 1.0);
                }
                self.sel = Sel::Deck(s);
            }
            // Name + Fortschritt
            let name_r = Rect::from_min_max(pos2(cx - sw * w * 0.47, o.y + 0.865 * h), pos2(cx + sw * w * 0.47, o.y + 0.955 * h));
            let nresp = ui.interact(name_r, ui.scope_id().with(("name", s)), Sense::click());
            p.rect_filled(name_r, 6.0, if nresp.hovered() { t.selection } else { t.bg_dark });
            let label = if self.cfg.decks[s].kind == DeckKind::Notes {
                let n = self.cfg.decks[s].notes.len();
                if n > 0 { lf!("♫ {} Noten", "♫ {} notes", n) } else { l("♫ Loop leer", "♫ Loop empty").to_string() }
            } else if is_loop {
                let bars = self.cfg.decks[s].loop_bars;
                if self.deck_status.loop_len[s].load(std::sync::atomic::Ordering::Relaxed) > 0 {
                    lf!("∞ Loop · {} T.", "∞ Loop · {} bars", bars)
                } else {
                    l("∞ Loop leer", "∞ Loop empty").to_string()
                }
            } else if self.loading[s] {
                l("lädt …", "loading …").to_string()
            } else if let Some(sg) = &self.songs[s] {
                sg.name.clone()
            } else if self.load_err[s].is_some() {
                l("Fehler", "Error").to_string()
            } else {
                lf!("Spur {} leer", "Track {} empty", s + 1)
            };
            let max_chars = ((sw * w) / 7.5) as usize;
            let short: String = if label.chars().count() > max_chars { label.chars().take(max_chars.saturating_sub(1)).collect::<String>() + "…" } else { label };
            let has = self.songs[s].is_some() || self.loop_has(s);
            p.text(name_r.center() - vec2(0.0, 3.0), Align2::CENTER_CENTER, short, reg(11.0), if has { t.fg } else { t.fg_dim });
            if let Some(frac) = is_loop.then(|| self.loop_frac(s)).flatten() {
                let bar = Rect::from_min_max(name_r.left_bottom() + vec2(6.0, -6.0), name_r.right_bottom() + vec2(-6.0, -3.0));
                p.rect_filled(bar, 1.5, t.bg_light);
                p.rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * frac, bar.bottom())), 1.5, col);
            } else if let Some(sg) = self.songs[s].as_ref().filter(|_| !is_loop) {
                let frac = (self.deck_status.frame(s) as f32 / sg.frames().max(1) as f32).clamp(0.0, 1.0);
                let bar = Rect::from_min_max(name_r.left_bottom() + vec2(6.0, -6.0), name_r.right_bottom() + vec2(-6.0, -3.0));
                p.rect_filled(bar, 1.5, t.bg_light);
                p.rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * frac, bar.bottom())), 1.5, col);
            }
            p.text(pos2(cx, o.y + 0.997 * h - 2.0), Align2::CENTER_BOTTOM, format!("{}", s + 1), reg(10.0), t.fg_dim);
            if nresp.clicked() {
                self.sel = Sel::Deck(s);
            }
        }
        // rechte Spalte: BANK, SOLO, MASTER
        let rx = o.x + 0.895 * w;
        let small = |txt: &str, y: f32, c: Color32| {
            let r = Rect::from_center_size(pos2(rx, o.y + y * h), vec2(w * 0.09, h * 0.05));
            p.rect_filled(r, 5.0, mix(t.bg_light, c, 0.2));
            p.text(r.center(), Align2::CENTER_CENTER, txt, reg(10.0), t.fg_dim);
        };
        small(l("BANK ◀ Lied", "BANK ◀ Song"), 0.25, t.orange);
        small(l("BANK ▶ Lied", "BANK ▶ Song"), 0.33, t.orange);
        small("SOLO", 0.41, t.fg_dim);
        let ft = o.y + 0.50 * h;
        let fb = o.y + 0.90 * h;
        let track = Rect::from_min_max(pos2(rx - 4.0, ft), pos2(rx + 4.0, fb));
        p.rect_filled(track, 3.0, t.bg_dark);
        let m = self.cfg.master;
        p.rect_filled(Rect::from_min_max(pos2(rx - 4.0, fb - (fb - ft) * m), pos2(rx + 4.0, fb)), 3.0, mix(t.bg_dark, t.accent, 0.7));
        let cap = Rect::from_center_size(pos2(rx, fb - (fb - ft) * m), vec2(w * 0.06, h * 0.035));
        p.rect(cap, 4.0, t.bg_light, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        p.text(pos2(rx, fb + 6.0), Align2::CENTER_TOP, "MASTER", reg(10.0), t.fg_dim);
        let mresp = ui.interact(Rect::from_min_max(pos2(rx - w * 0.04, ft - 8.0), pos2(rx + w * 0.04, fb + 8.0)), ui.scope_id().with("master"), Sense::click_and_drag());
        if mresp.is_pointer_button_down_on() {
            if let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
                self.cfg.master = (1.0 - (pp.y - ft) / (fb - ft)).clamp(0.0, 1.0);
            }
        }
    }

    /// Wie viele Schläge noch bis zur nächsten „1“ (für „wartet …“)
    fn beats_to_one(&self) -> u64 {
        let six = self.deck_status.sixteenth.load(std::sync::atomic::Ordering::Relaxed);
        (16 - six % 16) % 16 / 4 + 1
    }

    /// Text und Füllfarbe (None = nicht leuchtend) des REC-ARM-Knopfs einer Loop-Spur
    fn loop_button(&self, s: usize, now: f64) -> (String, Option<Color32>) {
        let t = self.theme;
        let blink = (now * 4.0) as i64 % 2 == 0;
        match self.deck_status.loop_state(s) {
            LoopState::Empty => ("● REC".into(), None),
            LoopState::Armed => (format!("● … {}", self.beats_to_one()), blink.then_some(t.red)),
            LoopState::Rec => ("● REC".into(), Some(t.red)),
            LoopState::Play => ("∞ PLAY".into(), Some(t.green)),
            LoopState::Dub => ("⊕ DUB".into(), Some(t.orange)),
            LoopState::Stopped => ("▶ START".into(), None),
            LoopState::StartArmed => (format!("▶ … {}", self.beats_to_one()), blink.then_some(t.green)),
        }
    }

    /// Hat die Loop-Spur Inhalt?
    fn loop_has(&self, s: usize) -> bool {
        match self.cfg.decks[s].kind {
            DeckKind::Notes => !self.cfg.decks[s].notes.is_empty(),
            DeckKind::Loop => self.deck_status.loop_len[s].load(std::sync::atomic::Ordering::Relaxed) > 0,
            DeckKind::Song => false,
        }
    }

    /// Position im Loop 0..1 (None = leer)
    fn loop_frac(&self, s: usize) -> Option<f32> {
        use std::sync::atomic::Ordering::Relaxed;
        if self.cfg.decks[s].kind == DeckKind::Notes
            && !matches!(self.deck_status.loop_state(s), LoopState::Rec | LoopState::Play | LoopState::Dub)
        {
            return None;
        }
        let len = self.deck_status.loop_len[s].load(Relaxed);
        if len == 0 && self.deck_status.loop_state(s) != LoopState::Rec {
            return None;
        }
        Some((self.deck_status.pos[s].load(Relaxed) as f32 / len.max(1) as f32).clamp(0.0, 1.0))
    }

    fn ed_loop(&mut self, ui: &mut Ui, i: usize) {
        let t = self.theme;
        let col = t.sound_color(i);
        let now = ui.input(|x| x.time);
        let st = self.deck_status.loop_state(i);
        let beats = self.beats_to_one();
        let notes = self.cfg.decks[i].kind == DeckKind::Notes;
        ui.add_space(6.0);
        let (txt, colr) = match st {
            LoopState::Empty if notes => (l("Leer. ● Aufnehmen drücken und am MPK spielen, oder einfach unten ins Raster klicken.", "Empty. Press ● Record and play on the MPK, or just click into the grid below.").to_string(), t.fg_light),
            LoopState::Empty => (l("Leer. ● Aufnehmen drücken (oder REC ARM am MIDImix), dann am MPK spielen.", "Empty. Press ● Record (or REC ARM on the MIDImix), then play on the MPK.").to_string(), t.fg_light),
            LoopState::Armed => (lf!("Gleich geht's los … noch {} Schläge bis zur 1", "Get ready … {} beats to the one", beats), t.yellow),
            LoopState::Rec => (l("● Nimmt auf: spiel jetzt! Hört nach der eingestellten Länge von selbst auf.", "● Recording: play now! Stops by itself after the set length.").to_string(), t.red),
            LoopState::Play => (l("∞ Läuft. Nochmal drücken = etwas dazu aufnehmen (Overdub).", "∞ Playing. Press again = record more on top (overdub).").to_string(), t.green),
            LoopState::Dub => (l("⊕ Overdub: was du jetzt spielst, kommt dazu. Nochmal drücken = fertig.", "⊕ Overdub: what you play now gets added. Press again = done.").to_string(), t.orange),
            LoopState::Stopped => (l("Gestoppt. ▶ startet ihn wieder auf der nächsten 1.", "Stopped. ▶ starts it again on the next one.").to_string(), t.fg_light),
            LoopState::StartArmed => (lf!("Startet in {} Schlägen …", "Starts in {} beats …", beats), t.yellow),
        };
        ui.horizontal(|ui| {
            let (btxt, fill) = self.loop_button(i, now);
            let main_txt = match st {
                LoopState::Empty => l("● Aufnehmen", "● Record").to_string(),
                LoopState::Play => l("⊕ Overdub", "⊕ Overdub").to_string(),
                LoopState::Dub => l("✓ Overdub fertig", "✓ Overdub done").to_string(),
                LoopState::Armed | LoopState::StartArmed => l("✕ Doch nicht", "✕ Cancel").to_string(),
                _ => btxt,
            };
            let mut b = Button::new(RichText::new(main_txt).font(bold(14.0)).color(if fill.is_some() { t.bg } else { t.fg })).min_size(vec2(150.0, 32.0));
            if let Some(f) = fill {
                b = b.fill(f);
            }
            if ui.add_enabled(st != LoopState::Rec, b).clicked() {
                let _ = self.tx.send(Cmd::LoopPress(i));
            }
            let stop_hint = if notes {
                l("Anhalten. Schon aufgenommene Noten bleiben.", "Stop. Notes already recorded stay.")
            } else {
                l("Anhalten. Bei laufender Aufnahme wird sie verworfen.", "Stop. A recording in progress is thrown away.")
            };
            if matches!(st, LoopState::Play | LoopState::Dub | LoopState::Rec | LoopState::StartArmed)
                && ui.add(Button::new(RichText::new("■ Stop").font(bold(14.0))).min_size(vec2(80.0, 32.0))).on_hover_text(stop_hint).clicked()
            {
                let _ = self.tx.send(Cmd::LoopStop(i));
            }
            ui.checkbox(&mut self.cfg.decks[i].mute, l("Stumm", "Mute"));
            if self.loop_has(i)
                && ui.button(RichText::new(l("Löschen", "Clear")).color(t.red)).on_hover_text(l("Loop wegwerfen (am MIDImix: SOLO halten + MUTE)", "Throw the loop away (on the MIDImix: hold SOLO + MUTE)")).clicked()
            {
                if notes {
                    self.clear_notes(i);
                } else {
                    let _ = self.tx.send(Cmd::LoopClear(i));
                }
            }
        });
        ui.label(RichText::new(txt).color(colr).font(reg(14.0)));
        if notes {
            self.ed_note_loop(ui, i);
            return;
        }
        // Fortschritt mit Taktstrichen
        let bars = self.cfg.decks[i].loop_bars as usize;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(700.0), 18.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 4.0, t.bg_light);
        if let Some(frac) = self.loop_frac(i) {
            let c = if st == LoopState::Rec { t.red } else if st == LoopState::Dub { t.orange } else { col };
            p.rect_filled(Rect::from_min_max(r.min, pos2(r.left() + r.width() * frac, r.bottom())), 4.0, c);
        }
        let shown_bars = if self.deck_status.loop_len[i].load(std::sync::atomic::Ordering::Relaxed) > 0 {
            // Länge des aufgenommenen Loops (kann von der Einstellung abweichen)
            let len = self.deck_status.loop_len[i].load(std::sync::atomic::Ordering::Relaxed) as f32;
            let bar = self.recorder.sr.load(std::sync::atomic::Ordering::Relaxed) as f32 * 240.0 / self.cfg.beat.bpm;
            (len / bar).round().max(1.0) as usize
        } else {
            bars
        };
        for b in 1..shown_bars {
            let x = r.left() + r.width() * b as f32 / shown_bars as f32;
            p.line_segment([pos2(x, r.top() + 2.0), pos2(x, r.bottom() - 2.0)], Stroke::new(1.5, t.bg));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(l("LÄNGE (für die nächste Aufnahme)", "LENGTH (for the next recording)")).color(t.fg_dim).font(reg(12.0)));
            for b in LOOP_BARS {
                let txt = if b == 1 { l("1 Takt", "1 bar").to_string() } else { lf!("{} Takte", "{} bars", b) };
                if chip_small(ui, t, &txt, self.cfg.decks[i].loop_bars == b, col).clicked() {
                    self.cfg.decks[i].loop_bars = b;
                }
            }
            let secs = self.cfg.decks[i].loop_bars as f32 * 240.0 / self.cfg.beat.bpm;
            ui.label(RichText::new(lf!("= {:.1} s bei {:.0} BPM", "= {:.1} s at {:.0} BPM", secs, self.cfg.beat.bpm)).color(t.fg_dim).font(reg(12.0)));
        });
        ui.label(RichText::new(l(
            "Aufgenommen wird nur, was du am MPK spielst (Tasten + Pads), nicht der Beat und keine Lieder. Hall und Echo der Sounds bleiben dran. Loops werden nicht gespeichert: ● Behalten nimmt alles auf, was du hörst.",
            "Only what you play on the MPK is recorded (keys + pads), not the beat or songs. The sounds keep their reverb and echo. Loops are not saved: ● Keep records everything you hear.",
        )).color(t.fg_dim).font(reg(11.0)));
    }

    /// Eigener Looper-Bereich: unabhängig vom MIDImix-Bild. Jeder Loop liegt auf einer der
    /// 8 Spuren (damit Fader, MUTE und REC ARM am MIDImix weiter gehen), muss man aber nicht wissen.
    fn looper(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let loops: Vec<usize> = (0..NUM_DECKS).filter(|&i| self.cfg.decks[i].kind.is_loop()).collect();
        // freie Spur für einen neuen Loop: kein Loop, kein Lied
        let free = (0..NUM_DECKS).find(|&i| self.cfg.decks[i].kind == DeckKind::Song && self.cfg.decks[i].path.is_none() && self.songs[i].is_none());
        if !loops.contains(&self.looper_deck) {
            if let Some(&f) = loops.first() {
                self.looper_deck = f;
            }
        }
        card(ui, t, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("♫ LOOPER").font(bold(16.0)).color(t.accent));
                ui.add_space(8.0);
                let now = ui.input(|x| x.time);
                for &i in &loops {
                    let st = self.deck_status.loop_state(i);
                    let dot = match st {
                        LoopState::Rec | LoopState::Dub => "●",
                        LoopState::Play => "▶",
                        LoopState::Armed | LoopState::StartArmed if (now * 4.0) as i64 % 2 == 0 => "●",
                        _ => " ",
                    };
                    let txt = format!("{dot} Loop {}", i + 1);
                    let hint = if self.cfg.decks[i].kind == DeckKind::Notes { l("Noten-Loop", "Note loop") } else { l("Klang-Loop", "Audio loop") };
                    if chip_small(ui, t, &txt, self.looper_deck == i, t.sound_color(i))
                        .on_hover_text(lf!("{} · am MIDImix: Spur {}", "{} · on the MIDImix: track {}", hint, i + 1))
                        .clicked()
                    {
                        self.looper_deck = i;
                    }
                }
                let add = ui
                    .add_enabled(free.is_some(), Button::new(RichText::new(l("+ Neuer Loop", "+ New loop")).color(t.accent)))
                    .on_hover_text(l("Einen weiteren Loop anlegen (bis zu 8, zusammen mit den Liedern)", "Add another loop (up to 8, shared with songs)"))
                    .on_disabled_hover_text(l("Alle 8 Spuren sind belegt (Lieder oder Loops)", "All 8 tracks are in use (songs or loops)"));
                if add.clicked() {
                    if let Some(f) = free {
                        self.set_deck_kind(f, DeckKind::Notes);
                        self.looper_deck = f;
                    }
                }
            });
            if loops.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(l(
                    "Ein Loop wiederholt, was du spielst, immer im Takt. Leg einen an, drück ● Aufnehmen und spiel am MPK, oder klick die Noten einfach ins Raster.",
                    "A loop repeats what you play, always in time. Add one, press ● Record and play on the MPK, or just click notes into the grid.",
                )).color(t.fg_light).font(reg(14.0)));
                ui.add_space(6.0);
                if let Some(f) = free {
                    if ui.add(Button::new(RichText::new(l("+ Ersten Loop anlegen", "+ Add the first loop")).font(bold(14.0))).min_size(vec2(200.0, 32.0))).clicked() {
                        self.set_deck_kind(f, DeckKind::Notes);
                        self.looper_deck = f;
                    }
                }
                return;
            }
            self.ed_loop(ui, self.looper_deck);
        });
    }

    /// Noten-Loop: Raster, Länge, Gerade rücken, Rückgängig
    fn ed_note_loop(&mut self, ui: &mut Ui, i: usize) {
        let t = self.theme;
        let col = t.sound_color(i);
        ui.add_space(4.0);
        self.note_roll(ui, i);
        ui.label(RichText::new(l(
            "Klick ins Raster = Note setzen · Klick auf eine Note = weg · Note ziehen = verschieben · am rechten Rand ziehen = länger · Klick auf den Namen links = anhören",
            "Click the grid = add a note · click a note = remove it · drag a note = move it · drag its right edge = longer · click a name on the left = listen",
        )).color(t.fg_dim).font(reg(11.0)));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let steps = self.cfg.decks[i].loop_bars as f32 * 16.0;
            let has = !self.cfg.decks[i].notes.is_empty();
            if ui
                .add_enabled(has, Button::new(l("⊞ Gerade rücken", "⊞ Snap to grid")))
                .on_hover_text(l("Schief gespielte Noten genau auf das Raster schieben (1/16)", "Move notes that were played a bit off exactly onto the grid (1/16)"))
                .clicked()
            {
                self.push_undo(i);
                quantize_notes(&mut self.cfg.decks[i].notes, steps);
            }
            let can_undo = self.undo.iter().any(|u| u.0 == i);
            if ui.add_enabled(can_undo, Button::new(l("↶ Rückgängig", "↶ Undo"))).on_hover_text(l("Letzte Änderung zurück (Strg+Z)", "Take back the last change (Ctrl+Z)")).clicked() {
                if let Some(k) = self.undo.iter().rposition(|u| u.0 == i) {
                    let (_, n) = self.undo.remove(k);
                    self.cfg.decks[i].notes = n;
                }
            }
            ui.add_space(12.0);
            ui.label(RichText::new(l("LÄNGE", "LENGTH")).color(t.fg_dim).font(reg(12.0)));
            for b in LOOP_BARS {
                let txt = if b == 1 { l("1 Takt", "1 bar").to_string() } else { lf!("{} Takte", "{} bars", b) };
                if chip_small(ui, t, &txt, self.cfg.decks[i].loop_bars == b, col).clicked() {
                    self.cfg.decks[i].loop_bars = b;
                }
            }
            let secs = self.cfg.decks[i].loop_bars as f32 * 240.0 / self.cfg.beat.bpm;
            ui.label(RichText::new(lf!("= {:.1} s bei {:.0} BPM", "= {:.1} s at {:.0} BPM", secs, self.cfg.beat.bpm)).color(t.fg_dim).font(reg(12.0)));
        });
        ui.label(RichText::new(l(
            "Gemerkt werden Tasten und Pads, nicht der Beat und keine Knob-Drehungen. Wechselst du den Sound, spielt der Loop gleich mit dem neuen Sound. Noten-Loops folgen dem Tempo und werden gespeichert.",
            "Keys and pads are remembered, not the beat and no knob turns. Change the sound and the loop plays with the new sound right away. Note loops follow the tempo and are saved.",
        )).color(t.fg_dim).font(reg(11.0)));
    }

    /// Das Noten-Raster („Piano Roll“): Zeilen = Tasten (hoch → tief), darunter die Pads;
    /// Spalten = Sechzehntel. Klicken, Ziehen, Länge ziehen.
    fn note_roll(&mut self, ui: &mut Ui, i: usize) {
        #[derive(Clone, Copy, PartialEq)]
        enum Row {
            Key(u8),
            Pad(usize),
        }
        let t = self.theme;
        let steps = self.cfg.decks[i].loop_bars.max(1) as usize * 16;
        let stepsf = steps as f32;
        // welche Zeilen: sichtbarer MPK-Bereich + alles, was im Loop vorkommt
        let (mut lo, mut hi) = (self.view_base, self.view_base.saturating_add(24).min(127));
        let mut pads: Vec<usize> = (0..8).filter(|&p| self.cfg.pads[p].kind != DrumKind::Off).collect();
        for n in &self.cfg.decks[i].notes {
            if n.is_pad() {
                if (n.key as usize) < NUM_PADS && !pads.contains(&(n.key as usize)) {
                    pads.push(n.key as usize);
                }
            } else {
                lo = lo.min(n.key);
                hi = hi.max(n.key);
            }
        }
        pads.sort();
        let mut rows: Vec<Row> = (lo..=hi).rev().map(Row::Key).collect();
        let n_keys = rows.len();
        rows.extend(pads.iter().map(|&p| Row::Pad(p)));
        let (label_w, row_h, gap, hdr) = (70.0, 13.0, 6.0, 13.0);
        let w = ui.available_width().min(1200.0).max(300.0);
        let h = hdr + rows.len() as f32 * row_h + if pads.is_empty() { 0.0 } else { gap };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let top = rect.top() + hdr;
        let grid = Rect::from_min_max(pos2(rect.left() + label_w, top), rect.max);
        let cw = grid.width() / stepsf;
        let row_top = |r: usize| top + r as f32 * row_h + if r >= n_keys { gap } else { 0.0 };
        let row_at = |y: f32| -> Option<usize> {
            let y = y - top;
            if y < 0.0 {
                return None;
            }
            let keys_h = n_keys as f32 * row_h;
            let r = if y < keys_h { (y / row_h) as usize } else if y >= keys_h + gap { n_keys + ((y - keys_h - gap) / row_h) as usize } else { return None };
            (r < rows.len()).then_some(r)
        };
        let step_at = |x: f32| ((x - grid.left()) / cw).clamp(0.0, stepsf - 0.001);
        let row_of = |n: &LoopNote| -> Option<usize> {
            let want = if n.is_pad() { Row::Pad(n.key as usize) } else { Row::Key(n.key) };
            rows.iter().position(|&r| r == want)
        };
        let note_rect = |n: &LoopNote, r: usize| {
            let x0 = grid.left() + n.start * cw;
            let x1 = grid.left() + (n.start + n.len.max(0.35)).min(stepsf) * cw;
            Rect::from_min_max(pos2(x0, row_top(r) + 1.0), pos2(x1.max(x0 + 3.0), row_top(r) + row_h - 1.0))
        };
        // Note unter einem Punkt (die zuletzt gezeichnete gewinnt)
        let hit = |notes: &[LoopNote], p: Pos2| -> Option<(usize, bool)> {
            let r = row_at(p.y)?;
            notes.iter().enumerate().rev().find_map(|(k, n)| {
                let nr = note_rect(n, row_of(n)?);
                (row_of(n) == Some(r) && nr.left() <= p.x && p.x <= nr.right()).then(|| (k, p.x > nr.right() - (nr.width() * 0.3).clamp(3.0, 8.0)))
            })
        };
        let sound_of_key = |k: u8, focus: usize, keymap: &[i8]| -> u8 { keymap.get(k as usize).copied().filter(|&s| s >= 0).map(|s| s as u8).unwrap_or(focus as u8) };

        // ---- Bedienung
        let mut preview: Option<(u8, u8)> = None;
        if resp.clicked() || resp.secondary_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if p.x < grid.left() {
                    // Name links: nur anhören
                    if let Some(r) = row_at(p.y) {
                        preview = Some(match rows[r] {
                            Row::Key(k) => (sound_of_key(k, self.focus, &self.cfg.keymap), k),
                            Row::Pad(pd) => (NOTE_PAD, pd as u8),
                        });
                    }
                } else if let Some((k, _)) = hit(&self.cfg.decks[i].notes, p) {
                    self.push_undo(i);
                    self.cfg.decks[i].notes.remove(k);
                } else if resp.clicked() {
                    if let Some(r) = row_at(p.y) {
                        let start = step_at(p.x).floor();
                        let len = self.roll_len.min(stepsf - start).max(1.0);
                        let (sound, key) = match rows[r] {
                            Row::Key(k) => (sound_of_key(k, self.focus, &self.cfg.keymap), k),
                            Row::Pad(pd) => (NOTE_PAD, pd as u8),
                        };
                        self.push_undo(i);
                        self.cfg.decks[i].notes.push(LoopNote { start, len, key, sound, vel: 100 });
                        preview = Some((sound, key));
                    }
                }
            }
        }
        if resp.drag_started() {
            let origin = ui.input(|x| x.pointer.press_origin()).filter(|p| p.x >= grid.left());
            if let Some(p) = origin {
                if let Some((k, edge)) = hit(&self.cfg.decks[i].notes, p) {
                    self.push_undo(i);
                    let n = self.cfg.decks[i].notes[k];
                    self.roll_drag = Some(RollDrag { deck: i, idx: k, orig: n, resize: edge, grab: step_at(p.x) });
                } else if let Some(r) = row_at(p.y) {
                    // neue Note aufziehen
                    let start = step_at(p.x).floor();
                    let (sound, key) = match rows[r] {
                        Row::Key(k) => (sound_of_key(k, self.focus, &self.cfg.keymap), k),
                        Row::Pad(pd) => (NOTE_PAD, pd as u8),
                    };
                    self.push_undo(i);
                    let n = LoopNote { start, len: 1.0, key, sound, vel: 100 };
                    self.cfg.decks[i].notes.push(n);
                    self.roll_drag = Some(RollDrag { deck: i, idx: self.cfg.decks[i].notes.len() - 1, orig: n, resize: true, grab: start });
                    preview = Some((sound, key));
                }
            }
        }
        if let (Some(d), Some(p)) = (self.roll_drag.filter(|d| d.deck == i), resp.interact_pointer_pos()) {
            if resp.dragged() && d.idx < self.cfg.decks[i].notes.len() {
                let cur = step_at(p.x);
                let mut n = d.orig;
                if d.resize {
                    // Ende an die nächste Rasterlinie rechts vom Mauszeiger
                    n.len = (cur.ceil() - n.start).max(if d.orig.len < 1.0 { d.orig.len } else { 1.0 }).min(stepsf - n.start);
                } else {
                    let delta = (cur - d.grab).round();
                    n.start = (d.orig.start + delta).clamp(0.0, stepsf - 1.0_f32.min(n.len));
                    if let Some(r) = row_at(p.y) {
                        match rows[r] {
                            Row::Key(k) if !n.is_pad() => n.key = k,
                            Row::Pad(pd) if n.is_pad() => n.key = pd as u8,
                            _ => {}
                        }
                    }
                    let old = self.cfg.decks[i].notes[d.idx];
                    if old.key != n.key {
                        preview = Some((n.sound, n.key));
                    }
                }
                self.cfg.decks[i].notes[d.idx] = n;
            }
        }
        if resp.drag_stopped() {
            if let Some(d) = self.roll_drag.take() {
                if d.resize {
                    if let Some(n) = self.cfg.decks[i].notes.get(d.idx) {
                        self.roll_len = n.len.round().max(1.0);
                    }
                }
            }
        }
        if let Some((s, k)) = preview {
            self.preview(s, k);
        }

        // ---- Zeichnen
        let p = ui.painter_at(rect);
        p.rect_filled(grid, 3.0, t.bg_darker);
        for (r, row) in rows.iter().enumerate() {
            let y = row_top(r);
            let rr = Rect::from_min_max(pos2(grid.left(), y), pos2(grid.right(), y + row_h));
            let (label, lcol) = match *row {
                Row::Key(k) => {
                    if is_black(k) {
                        p.rect_filled(rr, 0.0, mix(t.bg_darker, Color32::BLACK, 0.35));
                    }
                    if k % 12 == 0 {
                        p.line_segment([rr.left_bottom(), rr.right_bottom()], Stroke::new(1.0, t.bg_light));
                    }
                    let s = self.cfg.keymap.get(k as usize).copied().unwrap_or(-1);
                    let c = if s >= 0 { t.sound_color(s as usize) } else { t.fg_dim };
                    (note_name(k), mix(t.fg_dim, c, if k % 12 == 0 { 0.9 } else { 0.5 }))
                }
                Row::Pad(pd) => {
                    p.rect_filled(rr, 0.0, mix(t.bg_darker, t.bg_light, if r % 2 == 0 { 0.25 } else { 0.1 }));
                    (format!("{} {}", pd + 1, self.cfg.pads[pd].kind.name()), t.fg_light)
                }
            };
            let short: String = label.chars().take(11).collect();
            p.text(pos2(rect.left() + 2.0, y + row_h / 2.0), Align2::LEFT_CENTER, short, reg(9.5), lcol);
        }
        // Taktstriche: jedes 1/16 fein, jeder Schlag deutlicher, jeder Takt kräftig
        for c in 0..=steps {
            let x = grid.left() + c as f32 * cw;
            let (wdt, colr) = if c % 16 == 0 { (1.5, t.fg_dim) } else if c % 4 == 0 { (1.0, t.bg_light) } else { (0.5, mix(t.bg_darker, t.bg_light, 0.45)) };
            if c % 16 != 0 && c % 4 != 0 && cw < 5.0 {
                continue;
            }
            p.line_segment([pos2(x, top), pos2(x, rect.bottom())], Stroke::new(wdt, colr));
        }
        for c in (0..steps).step_by(4) {
            if c % 16 == 0 || cw * 4.0 > 18.0 {
                let txt = if c % 16 == 0 { format!("{}", c / 16 + 1) } else { format!("{}.{}", c / 16 + 1, c % 16 / 4 + 1) };
                let big = c % 16 == 0;
                p.text(pos2(grid.left() + c as f32 * cw + 2.0, rect.top() + 1.0), Align2::LEFT_TOP, txt, if big { bold(10.0) } else { reg(9.0) }, if big { t.fg_light } else { t.fg_dim });
            }
        }
        // Mauszeiger: Zelle andeuten
        if let Some(hp) = resp.hover_pos().filter(|hp| hp.x >= grid.left() && self.roll_drag.is_none()) {
            if let Some(r) = row_at(hp.y) {
                let c = step_at(hp.x).floor();
                let cell = Rect::from_min_size(pos2(grid.left() + c * cw, row_top(r)), vec2(cw * self.roll_len.min(stepsf - c), row_h));
                p.rect_stroke(cell, 2.0, Stroke::new(1.0, t.fg_dim), StrokeKind::Inside);
            }
        }
        // Noten
        for n in &self.cfg.decks[i].notes {
            let Some(r) = row_of(n) else { continue };
            if n.start >= stepsf {
                continue;
            }
            let base = if n.is_pad() { t.yellow } else { t.sound_color(n.sound as usize) };
            let c = mix(t.bg_darker, base, 0.45 + 0.55 * n.vel as f32 / 127.0);
            let nr = note_rect(n, r);
            p.rect_filled(nr, 2.5, c);
            p.rect_stroke(nr, 2.5, Stroke::new(1.0, base), StrokeKind::Inside);
        }
        // Abspielposition
        if let Some(frac) = self.loop_frac(i) {
            let st = self.deck_status.loop_state(i);
            let c = match st {
                LoopState::Rec => t.red,
                LoopState::Dub => t.orange,
                _ => t.fg,
            };
            let x = grid.left() + grid.width() * frac;
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, c));
            p.circle_filled(pos2(x, rect.top() + 4.0), 4.0, c);
        }
        if resp.hovered() {
            let edge = resp.hover_pos().and_then(|hp| hit(&self.cfg.decks[i].notes, hp)).map(|h| h.1);
            ui.ctx().set_cursor_icon(match (self.roll_drag.map(|d| d.resize), edge) {
                (Some(true), _) | (None, Some(true)) => CursorIcon::ResizeHorizontal,
                (Some(false), _) => CursorIcon::Grabbing,
                (None, Some(false)) => CursorIcon::Grab,
                _ => CursorIcon::Default,
            });
        }
    }

    fn ed_deck(&mut self, ui: &mut Ui, i: usize) {
        let t = self.theme;
        let col = t.sound_color(i);
        let playing = self.deck_status.is_playing(i);
        ui.horizontal(|ui| {
            ui.label(RichText::new(lf!("SPUR {}", "TRACK {}", i + 1)).font(bold(16.0)).color(t.accent));
            let name = self.songs[i].as_ref().map(|s| s.name.clone());
            match (&name, self.loading[i], &self.load_err[i]) {
                (_, true, _) => ui.label(RichText::new(l("lädt …", "loading …")).color(t.yellow)),
                (_, _, Some(e)) => ui.label(RichText::new(lf!("Fehler: {}", "Error: {}", e)).color(t.red)),
                (Some(n), _, _) => ui.label(RichText::new(n).font(bold(16.0)).color(col)),
                _ if self.cfg.decks[i].kind.is_loop() => ui.label(RichText::new(l("Looper", "Looper")).font(bold(16.0)).color(col)),
                _ => ui.label(RichText::new(l("noch kein Lied: unten eins antippen oder eine Datei ins Fenster ziehen", "no song yet: tap one below or drag a file into the window")).color(t.fg_dim)),
            };
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(l("AUF DIESER SPUR:", "ON THIS TRACK:")).color(t.fg_dim).font(reg(12.0)));
            let kind = self.cfg.decks[i].kind;
            if chip_small(ui, t, l("♪ Lied", "♪ Song"), kind == DeckKind::Song, col)
                .on_hover_text(l("Ein Lied von der Platte abspielen", "Play a song file"))
                .clicked()
            {
                self.set_deck_kind(i, DeckKind::Song);
            }
            if chip_small(ui, t, l("♫ Noten-Loop", "♫ Note loop"), kind == DeckKind::Notes, col)
                .on_hover_text(l(
                    "Merkt sich, welche Tasten und Pads du spielst, und wiederholt sie im Takt. Du siehst die Noten im Raster und kannst sie ändern oder ganz ohne Spielen hineinklicken.",
                    "Remembers which keys and pads you play and repeats them in time. You see the notes in a grid and can change them, or click them in without playing.",
                ))
                .clicked()
            {
                self.set_deck_kind(i, DeckKind::Notes);
            }
            if chip_small(ui, t, l("∞ Klang-Loop", "∞ Audio loop"), kind == DeckKind::Loop, col)
                .on_hover_text(l(
                    "Nimmt den Klang auf wie ein Tonband, auch Knob-Drehungen. Die Noten kann man danach nicht mehr ändern.",
                    "Records the sound like a tape, knob turns included. The notes can't be changed afterwards.",
                ))
                .clicked()
            {
                self.set_deck_kind(i, DeckKind::Loop);
            }
        });
        let is_loop = self.cfg.decks[i].kind.is_loop();
        if is_loop && self.cfg.show_looper {
            // steht schon oben im Looper-Bereich, nicht doppelt zeigen
            ui.add_space(6.0);
            if ui.button(l("↑ Diesen Loop oben im ♫ Looper bearbeiten", "↑ Edit this loop up in the ♫ Looper")).clicked() || self.looper_deck != i {
                self.looper_deck = i;
                self.looper_scroll = true;
            }
        } else if is_loop {
            self.ed_loop(ui, i);
        }
        if let Some(sg) = self.songs[i].clone().filter(|_| !is_loop) {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let txt = if playing { "■ Stop" } else { "▶ Start" }; // gleich in beiden Sprachen
                if ui.add(Button::new(RichText::new(txt).font(bold(14.0))).min_size(vec2(90.0, 32.0))).clicked() {
                    let _ = self.tx.send(Cmd::DeckToggle(i));
                }
                ui.checkbox(&mut self.cfg.decks[i].looped, l("Endlos wiederholen", "Loop forever"));
                ui.checkbox(&mut self.cfg.decks[i].mute, l("Stumm", "Mute"));
                // Fortschritt + Springen
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 110.0, 20.0), Sense::click_and_drag());
                let frac = (self.deck_status.frame(i) as f32 / sg.frames().max(1) as f32).clamp(0.0, 1.0);
                ui.painter().rect_filled(r, 4.0, t.bg_light);
                ui.painter().rect_filled(Rect::from_min_max(r.min, pos2(r.left() + r.width() * frac, r.bottom())), 4.0, col);
                if resp.is_pointer_button_down_on() {
                    if let Some(pp) = ui.input(|x| x.pointer.interact_pos()) {
                        let _ = self.tx.send(Cmd::DeckSeek(i, (pp.x - r.left()) / r.width()));
                    }
                }
                let cur = frac * sg.seconds();
                ui.label(RichText::new(format!("{} / {}", mmss(cur), mmss(sg.seconds()))).color(t.fg_dim));
            });
        }
        ui.add_space(10.0);
        ui.label(RichText::new(l("KNOBS DIESER SPUR (oben → unten)", "KNOBS OF THIS TRACK (top → bottom)")).color(t.fg_dim).font(reg(12.0)));
        for r in 0..3 {
            ui.horizontal(|ui| {
                let d = &mut self.cfg.decks[i];
                let fx = d.fx[r];
                let disp = fx.display(d.knob[r]);
                knob(ui, t, &mut d.knob[r], fx.neutral(), [l("oben", "top"), l("Mitte", "middle"), l("unten", "bottom")][r], disp, col);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        for f in Fx::ALL {
                            if chip_small(ui, t, f.name(), self.cfg.decks[i].fx[r] == f, col).clicked() && self.cfg.decks[i].fx[r] != f {
                                self.cfg.decks[i].fx[r] = f;
                                self.cfg.decks[i].knob[r] = f.neutral();
                            }
                        }
                    });
                    ui.label(RichText::new(self.cfg.decks[i].fx[r].hint()).color(t.fg_dim).font(reg(11.0)));
                });
            });
        }
        if is_loop {
            return;
        }
        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(l("LIED WÄHLEN aus", "CHOOSE A SONG from")).color(t.fg_dim).font(reg(12.0)));
            let r = ui.add(TextEdit::singleline(&mut self.cfg.song_dir).desired_width(320.0));
            if r.lost_focus() || ui.button(l("⟳ neu einlesen", "⟳ rescan")).clicked() {
                self.last_song_scan = Instant::now() - Duration::from_secs(60);
            }
            if self.songs[i].is_some() && ui.button(RichText::new(l("Spur leeren", "Clear track")).color(t.red)).clicked() {
                self.clear_deck(i);
            }
        });
        if self.song_list.is_empty() {
            ui.label(RichText::new(l("Keine Lieder gefunden. Leg MP3/WAV/FLAC/OGG-Dateien in diesen Ordner oder zieh eine Datei direkt ins Fenster.", "No songs found. Put MP3/WAV/FLAC/OGG files in this folder or drag a file straight into the window.")).color(t.yellow));
        }
        let cur = self.cfg.decks[i].path.clone();
        let mut pick = None;
        ScrollArea::vertical().id_salt("songlist").max_height(240.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for pth in &self.song_list {
                    let on = cur.as_deref() == Some(&*pth.to_string_lossy());
                    if chip(ui, t, &song::song_name(pth), on, col).clicked() {
                        pick = Some(pth.clone());
                    }
                }
            });
        });
        if let Some(pth) = pick {
            self.load_deck(i, pth);
        }
        ui.label(RichText::new(l("Tipp: BANK ◀ / ▶ am MIDImix wechselt das Lied der ausgewählten Spur.", "Tip: BANK ◀ / ▶ on the MIDImix changes the song of the selected track.")).color(t.fg_dim).font(reg(11.0)));
    }

    // ------------------------------------------------------------ Editor

    fn editor(&mut self, ui: &mut Ui) {
        let t = self.theme;
        if let Some(i) = self.learn {
            let msg = if i == 8 {
                l("Bank A fertig! Jetzt am MPK die Taste BANK B drücken, dann Pad 1 anschlagen.", "Bank A done! Now press BANK B on the MPK, then hit pad 1.").to_string()
            } else {
                lf!("PADS EINLERNEN: Schlag am MPK jetzt Bank {} · Pad {} an (das gelb blinkende).  Esc = abbrechen", "LEARNING PADS: now hit bank {} · pad {} on the MPK (the one blinking yellow).  Esc = cancel", if i < 8 { "A" } else { "B" }, i % 8 + 1)
            };
            card(ui, t, |ui| {
                ui.label(RichText::new(msg).font(bold(16.0)).color(t.yellow));
            });
            return;
        }
        if self.edit {
            ui.label(RichText::new(l("EDIT an: am Controller anfassen, was du ändern willst  ·  E = aus  ·  Esc = Auswahl weg", "EDIT on: touch what you want to change on the controller  ·  E = off  ·  Esc = clear selection")).color(t.yellow));
            ui.add_space(6.0);
        }
        card(ui, t, |ui| match self.sel {
            Sel::None => self.ed_none(ui),
            Sel::Pad(i) => self.ed_pad(ui, i),
            Sel::Keys { lo, hi } => self.ed_keys(ui, lo, hi),
            Sel::Knob(k) => self.ed_knob(ui, k),
            Sel::Deck(i) => self.ed_deck(ui, i),
            Sel::Joy => {
                ui.label(RichText::new("JOYSTICK").font(bold(16.0)).color(t.accent));
                ui.label(l("← / →  Pitch Bend (±2 Halbtöne)", "← / →  Pitch bend (±2 semitones)"));
                ui.label(l("↑      Modulation: Vibrato + Filter-Bewegung (über den LFO des Sounds)", "↑      Modulation: vibrato + filter movement (via the sound's LFO)"));
            }
        });
    }

    fn ed_none(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let steps: [(&str, &str); 4] = [
            ("1", l("▶ Beat starten (oder Leertaste) – ein Rhythmus läuft, du spielst einfach dazu.", "▶ Start beat (or space bar) – a rhythm runs, you just play along.")),
            ("2", l("Links die tiefen Tasten = Bass, rechts = Fläche. Halte einen Ton und dreh an K1 „Helligkeit“.", "Low keys on the left = bass, right = pad. Hold a note and turn K1 \"Brightness\".")),
            ("3", l("Pads anschlagen für Extra-Schläge. Impact und Riser sind große Film-Effekte.", "Hit the pads for extra hits. Impact and Riser are big film effects.")),
            ("4", l("Klingt gut? ● Behalten (oder R) speichert die letzten 3 Minuten – nichts vorher starten nötig.", "Sounds good? ● Keep (or R) saves the last 3 minutes – no need to start anything first.")),
        ];
        ui.label(RichText::new(l("LOS GEHT'S – IN 4 SCHRITTEN", "LET'S GO – IN 4 STEPS")).font(bold(15.0)).color(t.accent));
        ui.add_space(4.0);
        for (k, s) in steps {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized(vec2(28.0, 22.0), Label::new(RichText::new(k).color(t.yellow).font(bold(16.0))));
                ui.label(RichText::new(s).color(t.fg_light).font(reg(14.0)));
            });
        }
        ui.add_space(10.0);
        ui.label(RichText::new(l("ANDERE SOUNDS", "OTHER SOUNDS")).font(bold(13.0)).color(t.accent));
        ui.label(RichText::new(l("EDIT drücken (oder E) → am MPK eine Taste, ein Pad oder einen Knob anfassen → unten Sound aussuchen oder 🎲 würfeln.", "Press EDIT (or E) → touch a key, pad or knob on the MPK → pick a sound below or roll 🎲.")).color(t.fg_light));
        ui.add_space(6.0);
        ui.label(RichText::new(l("Tipp: Fahr mit der Maus über etwas – dann steht da, was es macht.", "Tip: hover the mouse over anything – it tells you what it does.")).color(t.fg_dim));
        ui.label(RichText::new(l("Mehr: MIDImix oben einschalten = eigene Lieder oder Loops dazu · Pads falsch? Geräte-Menü oben → „Pads einlernen“", "More: switch on MIDImix at the top = play your own songs or loops along · Pads wrong? Device menu at the top → \"Learn pads\"")).color(t.fg_dim).font(reg(12.0)));
    }

    fn ed_pad(&mut self, ui: &mut Ui, i: usize) {
        let t = self.theme;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("PAD {} · BANK {}", i % 8 + 1, if i < 8 { "A" } else { "B" })).font(bold(16.0)).color(t.accent));
            ui.label(RichText::new(format!("→ {}", self.cfg.pads[i].kind.name())).font(bold(16.0)));
        });
        ui.add_space(6.0);
        ui.label(RichText::new(self.cfg.pads[i].kind.hint()).color(t.fg_dim));
        ui.add_space(6.0);
        let mut dice = false;
        ui.horizontal_wrapped(|ui| {
            dice = chip(ui, t, l("🎲 Zufall", "🎲 Random"), false, t.accent).on_hover_text(l("Zufälligen anderen Sound auf dieses Pad legen", "Put a random different sound on this pad")).clicked();
            for k in DrumKind::ALL {
                let on = self.cfg.pads[i].kind == k;
                if chip(ui, t, k.name(), on, t.accent).on_hover_text(k.hint()).clicked() {
                    let old = self.cfg.pads[i];
                    self.cfg.pads[i] = Pad { kind: k, reverb: k.default_reverb(), ..old };
                    self.audition = Some(i);
                }
            }
        });
        if dice {
            self.dice_pad(i);
        }
        ui.add_space(10.0);
        let pad = &mut self.cfg.pads[i];
        let mut changed = false;
        ui.horizontal(|ui| {
            let mut tune = (pad.tune + 24.0) / 48.0;
            if knob(ui, t, &mut tune, 0.5, l("Tonhöhe", "Pitch"), format!("{:+.0}", pad.tune), t.accent).on_hover_text(l("Höher oder tiefer stimmen (in Halbtönen)", "Tune higher or lower (in semitones)")).changed() {
                pad.tune = (tune * 48.0 - 24.0).round();
                changed = true;
            }
            let x = pct(pad.decay, 200.0);
            changed |= knob(ui, t, &mut pad.decay, 0.5, l("Länge", "Length"), x, t.accent).on_hover_text(l("Wie lange der Schlag klingt", "How long the hit rings")).changed();
            let x = vol_db_text(pad.level);
            changed |= knob(ui, t, &mut pad.level, 0.8, l("Lautstärke", "Volume"), x, t.accent).on_hover_text(l("Wie laut das Pad ist", "How loud the pad is")).changed();
            let x = pct(pad.reverb, 100.0);
            changed |= knob(ui, t, &mut pad.reverb, 0.2, l("Hall", "Reverb"), x, t.accent).on_hover_text(PARAMS[REVERB].help()).changed();
            let x = pct(pad.delay, 100.0);
            changed |= knob(ui, t, &mut pad.delay, 0.0, "Echo", x, t.accent).on_hover_text(PARAMS[DELAY].help()).changed();
            let x = if pad.drive < 0.01 { l("sauber", "clean").to_string() } else { pct(pad.drive, 100.0) };
            changed |= knob(ui, t, &mut pad.drive, 0.0, l("Härte", "Hardness"), x, t.accent)
                .on_hover_text(l("Verzerrung: links = sauber · rechts = hart und dreckig (wie die Härte beim Beat)", "Distortion: left = clean · right = hard and dirty (like the beat's hardness)"))
                .changed();
            ui.add_space(16.0);
            if ui.add(Button::new(l("▶ Anhören", "▶ Listen")).min_size(vec2(100.0, 32.0))).clicked() {
                self.audition = Some(i);
            }
            let learning = self.learn_single == Some(i);
            let txt = if learning { RichText::new(l("… jetzt das Pad am MPK anschlagen", "… now hit the pad on the MPK")).color(t.yellow) } else { RichText::new(lf!("Note neu einlernen (♪{})", "Re-learn note (♪{})", self.cfg.pad_notes[i])) };
            if ui.add(Button::new(txt).min_size(vec2(160.0, 32.0))).clicked() {
                self.learn_single = if learning { None } else { Some(i) };
            }
        });
        if changed && ui.input(|i| !i.pointer.primary_down()) {
            self.audition = Some(i);
        }
    }

    fn ed_keys(&mut self, ui: &mut Ui, lo: u8, hi: u8) {
        let t = self.theme;
        let range = if lo == hi { note_name(lo) } else { format!("{} – {}", note_name(lo), note_name(hi)) };
        ui.horizontal(|ui| {
            ui.label(RichText::new(lf!("TASTEN {}", "KEYS {}", range)).font(bold(16.0)).color(t.accent));
            if lo == hi {
                ui.label(RichText::new(l("(zweite Taste drücken oder Shift+Klick für einen Bereich)", "(press a second key or Shift+click for a range)")).color(t.fg_dim));
            }
        });
        ui.add_space(6.0);
        // --- Beat auf Taste(n)
        let cur_beat = self.cfg.beat_key(lo);
        ui.label(RichText::new(l("BEAT AUF DIESE TASTE LEGEN  –  Taste drücken = Beat starten/wechseln, nochmal = stoppen", "PUT A BEAT ON THIS KEY  –  press key = start/switch beat, again = stop")).color(t.fg_dim).font(reg(12.0)));
        let mut set_beat: Option<i8> = None;
        ui.horizontal_wrapped(|ui| {
            for (i, st) in BEAT_STYLES.iter().enumerate() {
                if chip_small(ui, t, st.name(), cur_beat == Some(i as i8), t.green).on_hover_text(st.hint()).clicked() {
                    set_beat = Some(i as i8);
                }
            }
            if chip_small(ui, t, l("■ Stopp", "■ Stop"), cur_beat == Some(BEAT_KEY_STOP), t.green).on_hover_text(l("Diese Taste stoppt den Beat", "This key stops the beat")).clicked() {
                set_beat = Some(BEAT_KEY_STOP);
            }
            if cur_beat.is_some() && chip_small(ui, t, l("✕ kein Beat", "✕ no beat"), false, t.fg_dim).on_hover_text(l("Taste spielt wieder ihren Sound", "Key plays its sound again")).clicked() {
                set_beat = Some(-1);
            }
        });
        let from = lo;
        if ui.button(lf!("Alle {} Beats + Stopp ab {} auf die weißen Tasten verteilen", "Spread all {} beats + stop onto the white keys from {}", BEAT_STYLES.len(), note_name(from)))
            .on_hover_text(l("Legt jeden Beat auf eine eigene weiße Taste, ganz rechts eine Stopp-Taste.\nSo kannst du beim Spielen zwischen den Beats umschalten.", "Puts every beat on its own white key, with a stop key at the far right.\nThat way you can switch between beats while playing."))
            .clicked()
        {
            let whites = (from..128).filter(|&n| !is_black(n));
            let mut items = (0..BEAT_STYLES.len() as i8).chain([BEAT_KEY_STOP]);
            for n in whites {
                match items.next() {
                    Some(b) => self.cfg.beat_keys[n as usize] = b,
                    None => break,
                }
            }
        }
        if let Some(b) = set_beat {
            for n in lo..=hi {
                self.cfg.beat_keys[n as usize] = b;
            }
            if b >= 0 {
                self.cfg.beat.style = b as usize;
            }
        }
        if self.cfg.beat_key(lo).is_some() {
            ui.add_space(4.0);
            ui.label(RichText::new(l("Diese Taste steuert jetzt den Beat und spielt keinen Sound.", "This key now controls the beat and plays no sound.")).color(t.green));
            return;
        }
        ui.add_space(10.0);
        ui.label(RichText::new(l("SOUND FÜR DIESE TASTEN", "SOUND FOR THESE KEYS")).color(t.fg_dim).font(reg(12.0)));
        let cur = self.cfg.keymap[lo as usize];
        let cur_name = if cur >= 0 { Some(self.cfg.sounds[cur as usize].name.clone()) } else { None };
        let mut pick: Option<Option<Sound>> = None;
        let mut dice = false;
        ui.horizontal_wrapped(|ui| {
            dice = chip(ui, t, l("🎲 Zufall", "🎲 Random"), false, t.accent).on_hover_text(l("Zufälligen Sound würfeln – jedes Mal ein bisschen anders", "Roll a random sound – a little different every time")).clicked();
            for s in factory_presets().into_iter().chain(self.cfg.user_presets.iter().cloned()) {
                let on = cur_name.as_deref() == Some(s.name.as_str());
                let col = if cur >= 0 { t.sound_color(cur as usize) } else { t.accent };
                if chip(ui, t, &s.name, on, col).on_hover_text(preset_hint(&s.name)).clicked() {
                    pick = Some(Some(s));
                }
            }
            if chip(ui, t, l("— stumm —", "— muted —"), cur < 0, t.fg_dim).on_hover_text(l("Diese Tasten spielen nichts", "These keys play nothing")).clicked() {
                pick = Some(None);
            }
        });
        if let Some(p) = pick {
            for n in lo..=hi {
                self.cfg.beat_keys[n as usize] = -1;
            }
            if let Some(slot) = self.cfg.assign_range(lo, hi, p.as_ref()) {
                self.set_focus(slot);
            }
        }
        if dice {
            self.dice_sound(lo, hi);
        }
        let cur = self.cfg.keymap[lo as usize];
        if cur < 0 {
            return;
        }
        ui.add_space(4.0);
        let name = self.cfg.sounds[cur as usize].name.clone();
        ui.label(RichText::new(preset_hint(name.trim_end_matches(" 🎲"))).color(t.fg_light));
        let si = cur as usize;
        self.set_focus(si);
        let col = t.sound_color(si);
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(l("SOUND BEARBEITEN", "EDIT SOUND")).color(t.fg_dim).font(reg(12.0)));
            let snd = &mut self.cfg.sounds[si];
            ui.add(TextEdit::singleline(&mut snd.name).desired_width(160.0).font(bold(15.0)));
            ui.add_space(10.0);
            ui.label(l("Oktave", "Octave")).on_hover_text(l("Den ganzen Sound tiefer (−) oder höher (+) spielen", "Play the whole sound lower (−) or higher (+)"));
            if ui.small_button("−").clicked() {
                snd.octave = (snd.octave - 1).max(-3);
            }
            ui.label(RichText::new(format!("{:+}", snd.octave)).font(bold(14.0)));
            if ui.small_button("+").clicked() {
                snd.octave = (snd.octave + 1).min(3);
            }
            ui.add_space(10.0);
            ui.checkbox(&mut snd.mono, l("Einzelton (Mono)", "Single note (mono)")).on_hover_text(l("Immer nur ein Ton gleichzeitig – gut für Bässe und Melodien. Mit „Gleiten“ rutscht der Ton.", "Only one note at a time – good for basses and melodies. With \"Glide\" the note slides."));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let snd = &mut self.cfg.sounds[si];
            ui.label(RichText::new(l("Grundklang", "Base tone")).color(t.fg_dim)).on_hover_text(l("Die Form der Schwingung – bestimmt den Grundcharakter", "The shape of the waveform – sets the basic character"));
            for w in Wave::ALL {
                if chip_small(ui, t, w.name(), snd.wave1 == w, col).on_hover_text(w.hint()).clicked() {
                    snd.wave1 = w;
                }
            }
            ui.add_space(14.0);
            ui.label(RichText::new(l("2. Stimme", "2nd voice")).color(t.fg_dim)).on_hover_text(l("Grundklang der 2. Stimme (Lautstärke: Regler „2. Stimme“)", "Base tone of the 2nd voice (volume: \"2nd Voice\" knob)"));
            for w in Wave::ALL {
                if chip_small(ui, t, w.name(), snd.wave2 == w, col).on_hover_text(w.hint()).clicked() {
                    snd.wave2 = w;
                }
            }
        });
        ui.add_space(8.0);
        let knobs = self.cfg.knobs.clone();
        ui.horizontal_wrapped(|ui| {
            for g in Group::ALL {
                Frame::new().fill(t.bg_dark).corner_radius(8).inner_margin(Margin::same(8)).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(g.name()).font(reg(11.0)).color(t.fg_dim));
                        ui.horizontal(|ui| {
                            for (pi, info) in PARAMS.iter().enumerate().filter(|(_, p)| p.group == g) {
                                let badge = knobs.iter().position(|&k| k == pi).map(|k| format!("K{}", k + 1));
                                let v = &mut self.cfg.sounds[si].params[pi];
                                let text = display(pi, *v);
                                let resp = knob(ui, t, v, info.default, info.name(), text, col);
                                if let Some(b) = &badge {
                                    ui.painter().text(resp.rect.right_top() + vec2(-4.0, 2.0), Align2::RIGHT_TOP, b, reg(10.0), t.yellow);
                                }
                                let on_knob = badge.map(|b| lf!("\nLiegt am MPK auf {}.", "\nMapped to {} on the MPK.", b)).unwrap_or_default();
                                resp.on_hover_text(lf!("{}  ({})\n{}{}\nZiehen = drehen · Doppelklick = zurück", "{}  ({})\n{}{}\nDrag = turn · Double-click = reset", info.name(), info.tech, info.help(), on_knob));
                            }
                        });
                    });
                });
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if self.preset_name.is_empty() {
                self.preset_name = self.cfg.sounds[si].name.clone();
            }
            ui.label(RichText::new(l("Gefällt dir? Als eigenen Sound speichern:", "Like it? Save as your own sound:")).color(t.fg_dim));
            ui.add(TextEdit::singleline(&mut self.preset_name).desired_width(160.0));
            if ui.button(l("Speichern", "Save")).clicked() && !self.preset_name.trim().is_empty() {
                let mut s = self.cfg.sounds[si].clone();
                s.name = self.preset_name.trim().to_string();
                self.cfg.sounds[si].name = s.name.clone();
                self.cfg.user_presets.retain(|p| p.name != s.name);
                self.cfg.user_presets.push(s);
            }
            if self.cfg.user_presets.iter().any(|p| p.name == self.preset_name.trim())
                && ui.button(RichText::new(l("Preset löschen", "Delete preset")).color(t.red)).clicked()
            {
                let n = self.preset_name.trim().to_string();
                self.cfg.user_presets.retain(|p| p.name != n);
            }
        });
    }

    fn ed_knob(&mut self, ui: &mut Ui, k: usize) {
        let t = self.theme;
        let fname = self.cfg.sounds[self.focus].name.clone();
        let col = t.sound_color(self.focus);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("KNOB K{}", k + 1)).font(bold(16.0)).color(t.accent));
            ui.label(RichText::new(lf!("steuert „{}“ von", "controls \"{}\" of", PARAMS[self.cfg.knobs[k]].name())).font(bold(15.0)));
            ui.label(RichText::new(&fname).font(bold(15.0)).color(col));
        });
        ui.label(RichText::new(PARAMS[self.cfg.knobs[k]].help()).color(t.fg_light));
        ui.label(RichText::new(l("Der Knob wirkt immer auf den Sound, den du zuletzt gespielt hast. Unten wählen, was er steuern soll:", "The knob always affects the sound you played last. Choose below what it should control:")).color(t.fg_dim));
        ui.add_space(8.0);
        for g in Group::ALL {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized(vec2(110.0, 28.0), Label::new(RichText::new(g.name()).font(reg(11.0)).color(t.fg_dim)));
                for (pi, info) in PARAMS.iter().enumerate().filter(|(_, p)| p.group == g) {
                    if chip(ui, t, info.name(), self.cfg.knobs[k] == pi, t.accent).on_hover_text(format!("{}  ({})\n{}", info.name(), info.tech, info.help())).clicked() {
                        self.cfg.knobs[k] = pi;
                    }
                }
            });
        }
    }
}

fn pct(v: f32, m: f32) -> String {
    format!("{:.0}%", v * m)
}

fn mmss(s: f32) -> String {
    let s = s.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn short_port(n: &str) -> String {
    n.split(':').next().unwrap_or(n).trim().to_string()
}

fn card(ui: &mut Ui, t: Theme, f: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(t.bg_dark)
        .stroke(Stroke::new(1.0, t.bg_light))
        .corner_radius(12)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui)
        });
}

fn chip(ui: &mut Ui, t: Theme, text: &str, on: bool, color: Color32) -> Response {
    ui.add(
        Button::new(RichText::new(text).color(if on { t.bg } else { t.fg }).font(if on { bold(14.0) } else { reg(14.0) }))
            .fill(if on { color } else { t.bg_light })
            .stroke(Stroke::new(1.0, if on { color } else { t.bg_light }))
            .corner_radius(8)
            .min_size(vec2(104.0, 34.0)),
    )
}

fn chip_small(ui: &mut Ui, t: Theme, text: &str, on: bool, color: Color32) -> Response {
    ui.add(
        Button::new(RichText::new(text).color(if on { t.bg } else { t.fg }).font(reg(12.0)))
            .fill(if on { color } else { t.bg_light })
            .corner_radius(6)
            .min_size(vec2(70.0, 24.0)),
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_knob(p: &Painter, c: Pos2, rad: f32, v: f32, color: Color32, t: Theme, sel: bool, flash: f32) {
    let a0 = 0.75 * std::f32::consts::PI;
    let span = 1.5 * std::f32::consts::PI;
    let arc = |from: f32, to: f32, r: f32| -> Vec<Pos2> {
        let n = 40;
        (0..=n).map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        }).collect()
    };
    p.circle_filled(c, rad * 0.78, mix(t.bg_dark, color, flash * 0.5));
    if sel {
        p.circle_stroke(c, rad + 5.0, Stroke::new(2.5, t.yellow));
    }
    p.add(Shape::line(arc(a0, a0 + span, rad), Stroke::new(4.0, t.bg_light)));
    if v > 0.001 {
        p.add(Shape::line(arc(a0, a0 + span * v, rad), Stroke::new(4.0, color)));
    }
    let a = a0 + span * v;
    p.line_segment([c + vec2(a.cos(), a.sin()) * rad * 0.25, c + vec2(a.cos(), a.sin()) * rad * 0.72], Stroke::new(2.5, t.fg));
}

/// Dreh-Regler: ziehen (hoch/rechts = mehr), Mausrad, Doppelklick = Standard.
fn knob(ui: &mut Ui, t: Theme, v: &mut f32, default: f32, label: &str, text: String, color: Color32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(62.0, 78.0), Sense::click_and_drag());
    let old = *v;
    if resp.dragged() {
        let d = resp.drag_delta();
        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        *v += (d.x - d.y) * 0.005 * fine;
    }
    if resp.hovered() {
        let s = ui.input(|i| i.smooth_scroll_delta.y);
        if s != 0.0 {
            *v += s * 0.0015;
        }
    }
    if resp.double_clicked() {
        *v = default;
    }
    *v = v.clamp(0.0, 1.0);
    if *v != old {
        resp.mark_changed();
    }
    let p = ui.painter_at(rect.expand(4.0));
    let c = rect.center_top() + vec2(0.0, 27.0);
    draw_knob(&p, c, 20.0, *v, color, t, false, if resp.hovered() || resp.dragged() { 0.4 } else { 0.0 });
    p.text(c + vec2(0.0, 32.0), Align2::CENTER_CENTER, label, reg(11.0), t.fg);
    p.text(c + vec2(0.0, 45.0), Align2::CENTER_CENTER, text, reg(10.0), t.fg_dim);
    resp
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        let t = self.theme;
        egui::Panel::top("top")
            .frame(Frame::new().fill(t.bg_dark).inner_margin(Margin::symmetric(14, 8)))
            .show(ui, |ui| self.top_bar(ui));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg).inner_margin(Margin::same(18)))
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let deck_sel = matches!(self.sel, Sel::Deck(_));
                    let changed = self.sel != self.prev_sel;
                    self.prev_sel = self.sel;
                    ui.vertical_centered(|ui| self.controller(ui));
                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| self.beat_bar(ui));
                    ui.add_space(14.0);
                    if self.cfg.show_looper {
                        let r = ui
                            .vertical_centered(|ui| {
                                let w = ui.available_width().min(1200.0);
                                ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| self.looper(ui));
                            })
                            .response;
                        if std::mem::take(&mut self.looper_scroll) {
                            ui.scroll_to_rect(r.rect, Some(Align::Min));
                        }
                        ui.add_space(14.0);
                    }
                    if !deck_sel || !self.cfg.show_midimix {
                        let r = ui.scope(|ui| self.editor(ui)).response;
                        if changed && self.sel != Sel::None {
                            ui.scroll_to_rect(r.rect, Some(Align::Center));
                        }
                        ui.add_space(14.0);
                    }
                    if self.cfg.show_midimix {
                        ui.vertical_centered(|ui| self.midimix(ui));
                    }
                    if deck_sel && self.cfg.show_midimix {
                        ui.add_space(14.0);
                        let r = ui.scope(|ui| self.editor(ui)).response;
                        if changed {
                            ui.scroll_to_rect(r.rect, Some(Align::Center));
                        }
                    }
                    ui.add_space(20.0);
                });
            });
        self.sync();
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.cfg.save();
    }
}

fn main() -> eframe::Result {
    let cfg = Config::load();
    let (tx, rx_cmd) = unbounded();
    let (tx_ev, rx_ev) = unbounded();
    let scope = Arc::new(Scope::new());
    let deck_status = Arc::new(DeckStatus::new());
    let recorder = Arc::new(Recorder::new());
    let (rec_tx, rec_rx) = crossbeam_channel::bounded(200_000);
    let (loop_tx, loop_rx) = crossbeam_channel::bounded(4096);
    let audio = io::start_audio(cfg.clone(), rx_cmd, scope.clone(), deck_status.clone(), (recorder.clone(), rec_tx), loop_tx);
    if let Err(e) = &audio {
        eprintln!("Audio: {e}");
    }
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("cinesynth")
            .with_app_id("cinesynth")
            .with_inner_size([1240.0, 920.0])
            .with_min_inner_size([900.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "cinesynth",
        opts,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(App::new(cc, cfg, tx, rx_ev, tx_ev, scope, audio, deck_status, recorder, rec_rx, loop_rx)))
        }),
    )
}
