mod engine;
mod io;
mod model;
mod rec;
mod song;
mod theme;

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, *};
use engine::{Cmd, DeckStatus, Scope};
use song::Song;
use rec::{RecEv, Recorder, Take};
use std::collections::VecDeque;
use std::path::PathBuf;
use io::{Audio, Ev, Midi};
use model::*;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use theme::Theme;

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
    ) -> Self {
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
        };
        for i in 0..NUM_DECKS {
            if let Some(path) = app.cfg.decks[i].path.clone() {
                app.load_deck(i, PathBuf::from(path));
            }
        }
        app
    }

    fn load_deck(&mut self, i: usize, path: PathBuf) {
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
        // LEDs am MIDImix
        for s in 0..NUM_DECKS {
            let playing = self.deck_status.is_playing(s);
            let muted = self.cfg.decks[s].mute;
            self.midi.led(midimix_rec_led(s), playing);
            self.midi.led(midimix_mute_led(s), muted);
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
        let mut names: [String; 16] = std::array::from_fn(|c| format!("Kanal {}", c + 1));
        for s in 0..NUM_SOUNDS {
            names[rec::sound_channel(s) as usize] = self.cfg.sounds[s].name.clone();
        }
        names[9] = "Drums (Pads)".into();
        let evs: Vec<RecEv> = self.rec_events.iter().copied().collect();
        let r = self.recorder.clone();
        let tx = self.save_tx.clone();
        let ctx = self.midi.ctx();
        std::thread::spawn(move || {
            let _ = tx.send(rec::save(&r, &evs, &names));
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
                    let midi = if t.mid.is_some() { format!(" + MIDI ({} Noten)", t.notes) } else { String::new() };
                    (format!("✓ Gespeichert: {name}  ·  {} WAV{midi}", mmss(t.seconds)), true, Instant::now(), Some(rec::out_dir()))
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
        if self.song_list.is_empty() {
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
                    MixEv::Mute(s) | MixEv::Rec(s) => Some(s),
                    _ => None,
                };
                match m {
                    MixEv::Rec(_) => {} // Start/Stop macht die Engine
                    MixEv::Solo => self.keep_take(),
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
        self.deck_events(ctx);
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
            ui.add_space(14.0);

            // Geräte-Menü
            let connected: Vec<String> = self.midi.conns.iter().map(|(n, _)| short_port(n)).collect();
            let (dot, txt, col) = if connected.is_empty() {
                ("○", "kein Controller".to_string(), t.red)
            } else {
                ("●", connected.join(" · "), t.green)
            };
            ui.menu_button(RichText::new(format!("{dot} {txt}")).color(col), |ui| {
                ui.label(RichText::new("MIDI-Eingänge").color(t.fg_dim));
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
                if ui.button("⟳ Pads einlernen").clicked() {
                    self.start_learn();
                    ui.close();
                }
                match &self.audio {
                    Ok(a) => ui.label(RichText::new(format!("Audio läuft · {}", a.info)).color(t.fg_dim)),
                    Err(e) => ui.label(RichText::new(format!("Audio-Fehler: {e}")).color(t.red)),
                };
            });
            if self.audio.is_err() {
                ui.label(RichText::new("Audio-Fehler").color(t.red));
            }
            ui.add_space(6.0);
            let mm = self.cfg.show_midimix;
            if chip_small(ui, t, if mm { "MIDImix  an" } else { "MIDImix  aus" }, mm, t.accent).on_hover_text("MIDImix-Mischpult mit 8 Lied-Spuren ein-/ausblenden").clicked() {
                self.cfg.show_midimix = !mm;
                if mm && matches!(self.sel, Sel::Deck(_)) {
                    self.sel = Sel::None;
                }
            }
            if self.learn.is_some() && ui.button(RichText::new("✕ Einlernen abbrechen").color(t.yellow)).clicked() {
                self.learn = None;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new(RichText::new("■").color(t.red)).min_size(vec2(32.0, 30.0)))
                    .on_hover_text("Panik: alle Töne sofort aus")
                    .clicked()
                {
                    let _ = self.tx.send(Cmd::Panic);
                }
                ui.add_space(4.0);
                let keep_txt = if self.saving { "… speichert" } else { "●  Behalten" };
                let keep = ui.add(
                    Button::new(RichText::new(keep_txt).font(bold(15.0)).color(t.bg))
                        .fill(t.red)
                        .corner_radius(8)
                        .min_size(vec2(130.0, 30.0)),
                );
                if keep
                    .on_hover_text(format!(
                        "Speichert, was du in den letzten {} Minuten gespielt hast:\nWAV (Klang) + MIDI (Noten, für Renoise).\nAuch: Taste R oder SOLO am MIDImix.",
                        rec::MINUTES
                    ))
                    .clicked()
                {
                    self.keep_take();
                }
                ui.add_space(10.0);
                ui.add(Slider::new(&mut self.cfg.master, 0.0..=1.0).show_value(false).trailing_fill(true));
                ui.label(RichText::new("Master").color(t.fg_dim));
                ui.add_space(10.0);
                self.scope_ui(ui);
            });
        });
        // Meldung nach dem Speichern
        if let Some((msg, ok, _, dir)) = self.toast.clone() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(msg).color(if ok { t.green } else { t.yellow }).font(bold(13.0)));
                if let Some(d) = dir {
                    if ui.small_button("Ordner öffnen").clicked() {
                        let _ = std::process::Command::new("xdg-open").arg(d).spawn();
                    }
                    ui.label(RichText::new("· MIDI-Datei einfach in Renoise ziehen").color(t.fg_dim));
                }
                if ui.small_button("✕").clicked() {
                    self.toast = None;
                }
            });
        }
    }

    fn scope_ui(&self, ui: &mut Ui) {
        let t = self.theme;
        let (rect, _) = ui.allocate_exact_size(vec2(240.0, 34.0), Sense::hover());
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
        if er.on_hover_text("Bearbeiten an/aus (Taste E)").clicked() {
            self.edit = !self.edit;
        }

        let small_btn = |ui: &mut Ui, rr: Rect, id: &str, txt: &str, on: bool| -> bool {
            let resp = ui.interact(rr, ui.scope_id().with(id), Sense::click());
            let f = if on { t.accent } else if resp.hovered() { t.selection } else { t.bg_light };
            p.rect_filled(rr, 6.0, f);
            p.text(rr.center(), Align2::CENTER_CENTER, txt, reg(12.0), if on { t.bg } else { t.fg });
            resp.clicked()
        };
        if small_btn(ui, r(0.025, 0.21, 0.092, 0.28), "octdn", "◀ OKT", false) {
            self.view_base = self.view_base.saturating_sub(12);
        }
        if small_btn(ui, r(0.098, 0.21, 0.165, 0.28), "octup", "OKT ▶", false) {
            self.view_base = (self.view_base + 12).min(96);
        }
        if small_btn(ui, r(0.025, 0.30, 0.092, 0.37), "banka", "BANK A", self.bank == 0) {
            self.bank = 0;
        }
        if small_btn(ui, r(0.098, 0.30, 0.165, 0.37), "bankb", "BANK B", self.bank == 1) {
            self.bank = 1;
        }
        // Joystick
        let jr = Rect::from_center_size(r(0.025, 0.39, 0.165, 0.50).center(), vec2(h * 0.11, h * 0.11));
        let jresp = ui.interact(jr, ui.scope_id().with("joy"), Sense::click());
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
                p.text(pr.center(), Align2::CENTER_CENTER, "HIER", bold(16.0), t.fg);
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
            p.text(c + vec2(0.0, rad + 14.0), Align2::CENTER_CENTER, PARAMS[pidx].name, reg(12.0), t.fg);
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
        let mut i = 0;
        while i < notes.len() {
            let s = self.cfg.keymap[notes[i] as usize];
            let mut j = i;
            while j + 1 < notes.len() && self.cfg.keymap[notes[j + 1] as usize] == s {
                j += 1;
            }
            let x0 = key_rect(notes[i]).left().max(kr.left());
            let x1 = key_rect(notes[j]).right().min(kr.right());
            let zr = Rect::from_min_max(pos2(x0 + 1.5, zy0), pos2(x1 - 1.5, zy1));
            if s >= 0 {
                let c = t.sound_color(s as usize);
                p.rect_filled(zr, 6.0, mix(t.bg_darker, c, 0.35));
                p.rect_stroke(zr, 6.0, Stroke::new(1.0, c), StrokeKind::Inside);
                let name = &self.cfg.sounds[s as usize].name;
                p.text(zr.center(), Align2::CENTER_CENTER, name, reg(12.0), t.fg);
            } else {
                p.rect_stroke(zr, 6.0, Stroke::new(1.0, t.bg_light), StrokeKind::Inside);
                p.text(zr.center(), Align2::CENTER_CENTER, "stumm", reg(11.0), t.fg_dim);
            }
            i = j + 1;
        }

        let in_sel = |n: u8| matches!(self.sel, Sel::Keys { lo, hi } if n >= lo && n <= hi);
        for &n in notes.iter().filter(|&&n| !is_black(n)) {
            let kr2 = key_rect(n).shrink2(vec2(1.0, 0.0));
            let s = self.cfg.keymap[n as usize];
            let c = if s >= 0 { t.sound_color(s as usize) } else { t.fg_dim };
            let pressed = self.held[n as usize] || self.mouse_note == Some(n);
            let fill = if pressed { c } else if s >= 0 { mix(t.fg_light, c, 0.28) } else { mix(t.fg_light, t.bg, 0.55) };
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
            let c = if s >= 0 { t.sound_color(s as usize) } else { t.fg_dim };
            let pressed = self.held[n as usize] || self.mouse_note == Some(n);
            let fill = if pressed { c } else { mix(t.bg_darker, c, 0.30) };
            p.rect_filled(kr2, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, fill);
            if in_sel(n) {
                p.rect_stroke(kr2, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, Stroke::new(3.0, t.yellow), StrokeKind::Inside);
            }
        }

        // Maus auf der Tastatur
        let kresp = ui.interact(kr, ui.scope_id().with("keys"), Sense::click_and_drag());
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
            p.text(o + vec2(w * 0.985, h * 0.12), Align2::RIGHT_TOP, "nicht verbunden", reg(11.0), t.red);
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
            p.rect_filled(rec_r, 5.0, if playing { t.red } else { mix(t.bg_light, t.red, if rresp.hovered() { 0.35 } else { 0.15 }) });
            p.text(rec_r.center(), Align2::CENTER_CENTER, if playing { "■ STOP" } else { "▶ START" }, reg(10.0), if playing { t.bg } else { t.fg_dim });
            if mresp.clicked() {
                self.cfg.decks[s].mute = !muted;
                self.sel = Sel::Deck(s);
            }
            if rresp.clicked() {
                self.sel = Sel::Deck(s);
                let _ = self.tx.send(Cmd::DeckToggle(s));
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
            let label = if self.loading[s] {
                "lädt …".to_string()
            } else if let Some(sg) = &self.songs[s] {
                sg.name.clone()
            } else if self.load_err[s].is_some() {
                "Fehler".to_string()
            } else {
                format!("Spur {} leer", s + 1)
            };
            let max_chars = ((sw * w) / 7.5) as usize;
            let short: String = if label.chars().count() > max_chars { label.chars().take(max_chars.saturating_sub(1)).collect::<String>() + "…" } else { label };
            let has = self.songs[s].is_some();
            p.text(name_r.center() - vec2(0.0, 3.0), Align2::CENTER_CENTER, short, reg(11.0), if has { t.fg } else { t.fg_dim });
            if let Some(sg) = &self.songs[s] {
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
        small("BANK ◀ Lied", 0.25, t.orange);
        small("BANK ▶ Lied", 0.33, t.orange);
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

    fn ed_deck(&mut self, ui: &mut Ui, i: usize) {
        let t = self.theme;
        let col = t.sound_color(i);
        let playing = self.deck_status.is_playing(i);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("SPUR {}", i + 1)).font(bold(16.0)).color(t.accent));
            let name = self.songs[i].as_ref().map(|s| s.name.clone());
            match (&name, self.loading[i], &self.load_err[i]) {
                (_, true, _) => ui.label(RichText::new("lädt …").color(t.yellow)),
                (_, _, Some(e)) => ui.label(RichText::new(format!("Fehler: {e}")).color(t.red)),
                (Some(n), _, _) => ui.label(RichText::new(n).font(bold(16.0)).color(col)),
                _ => ui.label(RichText::new("noch kein Lied: unten eins antippen oder eine Datei ins Fenster ziehen").color(t.fg_dim)),
            };
        });
        if let Some(sg) = self.songs[i].clone() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let txt = if playing { "■ Stop" } else { "▶ Start" };
                if ui.add(Button::new(RichText::new(txt).font(bold(14.0))).min_size(vec2(90.0, 32.0))).clicked() {
                    let _ = self.tx.send(Cmd::DeckToggle(i));
                }
                ui.checkbox(&mut self.cfg.decks[i].looped, "Endlos wiederholen");
                ui.checkbox(&mut self.cfg.decks[i].mute, "Stumm");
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
        ui.label(RichText::new("KNOBS DIESER SPUR (oben → unten)").color(t.fg_dim).font(reg(12.0)));
        for r in 0..3 {
            ui.horizontal(|ui| {
                let d = &mut self.cfg.decks[i];
                let fx = d.fx[r];
                let disp = fx.display(d.knob[r]);
                knob(ui, t, &mut d.knob[r], fx.neutral(), ["oben", "Mitte", "unten"][r], disp, col);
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
        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("LIED WÄHLEN aus").color(t.fg_dim).font(reg(12.0)));
            let r = ui.add(TextEdit::singleline(&mut self.cfg.song_dir).desired_width(320.0));
            if r.lost_focus() || ui.button("⟳ neu einlesen").clicked() {
                self.last_song_scan = Instant::now() - Duration::from_secs(60);
            }
            if self.songs[i].is_some() && ui.button(RichText::new("Spur leeren").color(t.red)).clicked() {
                self.clear_deck(i);
            }
        });
        if self.song_list.is_empty() {
            ui.label(RichText::new("Keine Lieder gefunden. Leg MP3/WAV/FLAC/OGG-Dateien in diesen Ordner oder zieh eine Datei direkt ins Fenster.").color(t.yellow));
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
        ui.label(RichText::new("Tipp: BANK ◀ / ▶ am MIDImix wechselt das Lied der ausgewählten Spur.").color(t.fg_dim).font(reg(11.0)));
    }

    // ------------------------------------------------------------ Editor

    fn editor(&mut self, ui: &mut Ui) {
        let t = self.theme;
        if let Some(i) = self.learn {
            let msg = if i == 8 {
                "Bank A fertig! Jetzt am MPK die Taste BANK B drücken, dann Pad 1 anschlagen.".to_string()
            } else {
                format!("PADS EINLERNEN: Schlag am MPK jetzt Bank {} · Pad {} an (das gelb blinkende).  Esc = abbrechen", if i < 8 { "A" } else { "B" }, i % 8 + 1)
            };
            card(ui, t, |ui| {
                ui.label(RichText::new(msg).font(bold(16.0)).color(t.yellow));
            });
            return;
        }
        if self.edit {
            ui.label(RichText::new("EDIT an: am Controller anfassen, was du ändern willst  ·  E = aus  ·  Esc = Auswahl weg").color(t.yellow));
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
                ui.label("← / →  Pitch Bend (±2 Halbtöne)");
                ui.label("↑      Modulation: Vibrato + Filter-Bewegung (über den LFO des Sounds)");
            }
        });
    }

    fn ed_none(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let rows: [(&str, &str); 4] = [
            ("EDIT", "drücken (oder Taste E), dann am MPK eine Taste, ein Pad oder einen Knob anfassen → unten Sound wählen"),
            ("●", "Behalten (oder Taste R): speichert die letzten 3 Minuten als WAV + MIDI – du musst vorher nichts starten"),
            ("MIX", "MIDImix oben einschalten: 8 Spuren, auf jede ein Lied legen und dazu spielen"),
            ("?", "Pads stimmen nicht? Oben im Geräte-Menü „Pads einlernen“"),
        ];
        ui.label(RichText::new("SO GEHT'S").font(bold(14.0)).color(t.accent));
        ui.add_space(2.0);
        for (k, s) in rows {
            ui.horizontal(|ui| {
                ui.add_sized(vec2(46.0, 18.0), Label::new(RichText::new(k).color(t.yellow).font(bold(13.0))));
                ui.label(RichText::new(s).color(t.fg_light));
            });
        }
    }

    fn ed_pad(&mut self, ui: &mut Ui, i: usize) {
        let t = self.theme;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("PAD {} · BANK {}", i % 8 + 1, if i < 8 { "A" } else { "B" })).font(bold(16.0)).color(t.accent));
            ui.label(RichText::new(format!("→ {}", self.cfg.pads[i].kind.name())).font(bold(16.0)));
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for k in DrumKind::ALL {
                let on = self.cfg.pads[i].kind == k;
                if chip(ui, t, k.name(), on, t.accent).clicked() {
                    let old = self.cfg.pads[i];
                    self.cfg.pads[i] = Pad { kind: k, reverb: k.default_reverb(), ..old };
                    self.audition = Some(i);
                }
            }
        });
        ui.add_space(10.0);
        let pad = &mut self.cfg.pads[i];
        let mut changed = false;
        ui.horizontal(|ui| {
            let mut tune = (pad.tune + 24.0) / 48.0;
            if knob(ui, t, &mut tune, 0.5, "Tune", format!("{:+.0}", pad.tune), t.accent).changed() {
                pad.tune = (tune * 48.0 - 24.0).round();
                changed = true;
            }
            let x = pct(pad.decay, 200.0);
            changed |= knob(ui, t, &mut pad.decay, 0.5, "Länge", x, t.accent).changed();
            let x = pct(pad.level, 100.0);
            changed |= knob(ui, t, &mut pad.level, 0.8, "Lautstärke", x, t.accent).changed();
            let x = pct(pad.reverb, 100.0);
            changed |= knob(ui, t, &mut pad.reverb, 0.2, "Hall", x, t.accent).changed();
            let x = pct(pad.delay, 100.0);
            changed |= knob(ui, t, &mut pad.delay, 0.0, "Delay", x, t.accent).changed();
            ui.add_space(16.0);
            if ui.add(Button::new("▶ Anhören").min_size(vec2(100.0, 32.0))).clicked() {
                self.audition = Some(i);
            }
            let learning = self.learn_single == Some(i);
            let txt = if learning { RichText::new("… jetzt das Pad am MPK anschlagen").color(t.yellow) } else { RichText::new(format!("Note neu einlernen (♪{})", self.cfg.pad_notes[i])) };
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
            ui.label(RichText::new(format!("TASTEN {range}")).font(bold(16.0)).color(t.accent));
            if lo == hi {
                ui.label(RichText::new("(zweite Taste drücken oder Shift+Klick für einen Bereich)").color(t.fg_dim));
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("SOUND FÜR DIESE TASTEN").color(t.fg_dim).font(reg(12.0)));
        let cur = self.cfg.keymap[lo as usize];
        let cur_name = if cur >= 0 { Some(self.cfg.sounds[cur as usize].name.clone()) } else { None };
        let mut pick: Option<Option<Sound>> = None;
        ui.horizontal_wrapped(|ui| {
            for s in factory_presets().into_iter().chain(self.cfg.user_presets.iter().cloned()) {
                let on = cur_name.as_deref() == Some(s.name.as_str());
                let col = if cur >= 0 { t.sound_color(cur as usize) } else { t.accent };
                if chip(ui, t, &s.name, on, col).clicked() {
                    pick = Some(Some(s));
                }
            }
            if chip(ui, t, "— stumm —", cur < 0, t.fg_dim).clicked() {
                pick = Some(None);
            }
        });
        if let Some(p) = pick {
            if let Some(slot) = self.cfg.assign_range(lo, hi, p.as_ref()) {
                self.set_focus(slot);
            }
        }
        let cur = self.cfg.keymap[lo as usize];
        if cur < 0 {
            return;
        }
        let si = cur as usize;
        self.set_focus(si);
        let col = t.sound_color(si);
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("SOUND BEARBEITEN").color(t.fg_dim).font(reg(12.0)));
            let snd = &mut self.cfg.sounds[si];
            ui.add(TextEdit::singleline(&mut snd.name).desired_width(160.0).font(bold(15.0)));
            ui.add_space(10.0);
            ui.label("Oktave");
            if ui.small_button("−").clicked() {
                snd.octave = (snd.octave - 1).max(-3);
            }
            ui.label(RichText::new(format!("{:+}", snd.octave)).font(bold(14.0)));
            if ui.small_button("+").clicked() {
                snd.octave = (snd.octave + 1).min(3);
            }
            ui.add_space(10.0);
            ui.checkbox(&mut snd.mono, "Mono / Glide");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let snd = &mut self.cfg.sounds[si];
            ui.label(RichText::new("Welle 1").color(t.fg_dim));
            for w in Wave::ALL {
                if chip_small(ui, t, w.name(), snd.wave1 == w, col).clicked() {
                    snd.wave1 = w;
                }
            }
            ui.add_space(14.0);
            ui.label(RichText::new("Welle 2").color(t.fg_dim));
            for w in Wave::ALL {
                if chip_small(ui, t, w.name(), snd.wave2 == w, col).clicked() {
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
                                let resp = knob(ui, t, v, info.default, info.name, text, col);
                                if let Some(b) = badge {
                                    ui.painter().text(resp.rect.right_top() + vec2(-4.0, 2.0), Align2::RIGHT_TOP, b, reg(10.0), t.yellow);
                                }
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
            ui.label(RichText::new("Als eigenes Preset speichern:").color(t.fg_dim));
            ui.add(TextEdit::singleline(&mut self.preset_name).desired_width(160.0));
            if ui.button("Speichern").clicked() && !self.preset_name.trim().is_empty() {
                let mut s = self.cfg.sounds[si].clone();
                s.name = self.preset_name.trim().to_string();
                self.cfg.sounds[si].name = s.name.clone();
                self.cfg.user_presets.retain(|p| p.name != s.name);
                self.cfg.user_presets.push(s);
            }
            if self.cfg.user_presets.iter().any(|p| p.name == self.preset_name.trim())
                && ui.button(RichText::new("Preset löschen").color(t.red)).clicked()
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
            ui.label(RichText::new(format!("steuert „{}“ von", PARAMS[self.cfg.knobs[k]].name)).font(bold(15.0)));
            ui.label(RichText::new(&fname).font(bold(15.0)).color(col));
        });
        ui.label(RichText::new("Der Knob wirkt immer auf den Sound, den du zuletzt gespielt hast.").color(t.fg_dim));
        ui.add_space(8.0);
        for g in Group::ALL {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized(vec2(110.0, 28.0), Label::new(RichText::new(g.name()).font(reg(11.0)).color(t.fg_dim)));
                for (pi, info) in PARAMS.iter().enumerate().filter(|(_, p)| p.group == g) {
                    if chip(ui, t, info.name, self.cfg.knobs[k] == pi, t.accent).clicked() {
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
                    ui.add_space(14.0);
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
    let audio = io::start_audio(cfg.clone(), rx_cmd, scope.clone(), deck_status.clone(), (recorder.clone(), rec_tx));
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
            Ok(Box::new(App::new(cc, cfg, tx, rx_ev, tx_ev, scope, audio, deck_status, recorder, rec_rx)))
        }),
    )
}
