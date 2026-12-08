//! Audio-Engine: polyphoner Synth, Drum-Synthese, Delay, Hall.
use crate::model::*;
use crate::song::Song;
use crate::rec::{gm_drum, sound_channel, RecEv, Recorder};
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;

pub enum Cmd {
    Note { ch: u8, note: u8, vel: u8, on: bool },
    Cc { cc: u8, val: u8 },
    Bend(f32),
    Config(Box<Config>),
    Focus(usize),
    PadHit(usize, f32),
    Panic,
    Mix(MixEv),
    DeckLoad(usize, Option<Arc<Song>>),
    DeckToggle(usize),
    DeckSeek(usize, f32),
    /// Eingebauten Beat starten/stoppen
    BeatToggle,
    /// Loop-Puffer für eine Spur setzen (None = Spur ist kein Loop mehr)
    LoopBuf(usize, Option<Arc<LoopBuf>>),
    /// Loop-Knopf (wie REC ARM): aufnehmen → Overdub an/aus, gestoppt → starten
    LoopPress(usize),
    LoopStop(usize),
    LoopClear(usize),
    /// Note im Noten-Raster probehören (wird nirgends aufgenommen). `sound` = `NOTE_PAD` → Pad `key`
    Preview { sound: u8, key: u8, on: bool },
}

/// Eine im Noten-Loop aufgenommene Note, von der Engine an die Oberfläche
/// (die besitzt die Noten in der Config und schickt sie mit der nächsten Config zurück).
#[derive(Clone, Copy, Debug)]
pub struct LoopNoteEv {
    pub deck: usize,
    pub note: LoopNote,
}

/// Wer eine Stimme / einen Drum-Schlag ausgelöst hat: live (0), Noten-Loop einer Spur (1..=8)
/// oder Probehören im Raster. Loop-Stimmen laufen über Fader/EQ/Mute ihrer Spur.
const SRC_LIVE: u8 = 0;
const SRC_PREVIEW: u8 = NUM_DECKS as u8 + 1;
fn src_deck(src: u8) -> Option<usize> {
    (1..=NUM_DECKS as u8).contains(&src).then(|| src as usize - 1)
}

/// Gehaltene Taste während ein Noten-Loop aufnimmt
#[derive(Clone, Copy)]
struct Held {
    /// Anschlag auf der Takt-Uhr (Sechzehntel)
    t: f64,
    vel: u8,
    sound: u8,
    /// welche Spuren beim Anschlag aufgenommen haben (Bit je Spur)
    decks: u8,
}

/// Zustand einer Loop-Spur (für die Oberfläche als u8 in `DeckStatus`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum LoopState {
    /// nichts aufgenommen
    #[default]
    Empty = 0,
    /// wartet auf die nächste „1“, dann Aufnahme
    Armed = 1,
    /// erste Aufnahme läuft, Länge steht fest
    Rec = 2,
    Play = 3,
    /// spielt und nimmt dazu auf
    Dub = 4,
    /// hat Inhalt, läuft aber nicht
    Stopped = 5,
    /// wartet auf die nächste „1“, dann Wiedergabe
    StartArmed = 6,
}
impl LoopState {
    pub fn from_u8(v: u8) -> Self {
        use LoopState::*;
        [Empty, Armed, Rec, Play, Dub, Stopped, StartArmed].get(v as usize).copied().unwrap_or(Empty)
    }
    /// Läuft im Takt (oder wartet darauf)?
    fn on_grid(self) -> bool {
        !matches!(self, LoopState::Empty | LoopState::Stopped)
    }
}

/// Speicher eines Loops: je Frame trocken L/R + Hall-Send + Echo-Send (Mono), als f32-Bits.
/// Lock-frei wie der Rekorder: der Audio-Thread schreibt, die Oberfläche kann lesen.
/// Angelegt wird er in der Oberfläche (groß genug für 8 Takte bei 60 BPM).
pub struct LoopBuf {
    data: Vec<AtomicU32>,
    frames: usize,
}
impl LoopBuf {
    pub fn new(sr: f32) -> Self {
        let frames = (sr as f64 * 60.0 / BPM_MIN as f64 * 4.0 * *LOOP_BARS.last().unwrap() as f64) as usize + CHUNK;
        LoopBuf { data: (0..frames * 4).map(|_| AtomicU32::new(0)).collect(), frames }
    }
    pub fn frames(&self) -> usize {
        self.frames
    }
    #[inline]
    pub fn get(&self, i: usize) -> [f32; 4] {
        let b = &self.data[i * 4..i * 4 + 4];
        std::array::from_fn(|k| f32::from_bits(b[k].load(Ordering::Relaxed)))
    }
    #[inline]
    fn set(&self, i: usize, v: [f32; 4]) {
        let b = &self.data[i * 4..i * 4 + 4];
        for k in 0..4 {
            b[k].store(v[k].to_bits(), Ordering::Relaxed);
        }
    }
}

/// Status der Song-Spuren für die Oberfläche.
pub struct DeckStatus {
    pub playing: Vec<std::sync::atomic::AtomicBool>,
    pub pos: Vec<std::sync::atomic::AtomicU64>,
    /// Aktueller Beat-Schritt (0..16), -1 = Beat aus
    pub beat_step: std::sync::atomic::AtomicI32,
    /// Loop-Spuren: Zustand (`LoopState` als u8) und Länge in Frames; Position steht in `pos`
    pub loop_state: Vec<AtomicU8>,
    pub loop_len: Vec<AtomicU64>,
    /// Sechzehntel seit dem letzten Start der Takt-Uhr (für die Anzeige „wartet auf die 1“)
    pub sixteenth: AtomicU64,
}
impl DeckStatus {
    pub fn new() -> Self {
        DeckStatus {
            playing: (0..NUM_DECKS).map(|_| Default::default()).collect(),
            pos: (0..NUM_DECKS).map(|_| Default::default()).collect(),
            beat_step: std::sync::atomic::AtomicI32::new(-1),
            loop_state: (0..NUM_DECKS).map(|_| Default::default()).collect(),
            loop_len: (0..NUM_DECKS).map(|_| Default::default()).collect(),
            sixteenth: AtomicU64::new(0),
        }
    }
    pub fn loop_state(&self, i: usize) -> LoopState {
        LoopState::from_u8(self.loop_state[i].load(Ordering::Relaxed))
    }
    pub fn is_playing(&self, i: usize) -> bool {
        self.playing[i].load(Ordering::Relaxed)
    }
    pub fn frame(&self, i: usize) -> u64 {
        self.pos[i].load(Ordering::Relaxed)
    }
    /// Welcher Beat-Schritt gerade läuft (None = Beat aus)
    pub fn beat(&self) -> Option<usize> {
        let s = self.beat_step.load(Ordering::Relaxed);
        (s >= 0).then_some(s as usize)
    }
}

#[derive(Default)]
struct DeckState {
    song: Option<Arc<Song>>,
    pos: f64,
    playing: bool,
    lo: [Svf; 2],
    hi: [Svf; 2],
    filt: [Svf; 2],
    gain: f32,
    lp: Option<Arc<LoopBuf>>,
    ls: LoopState,
    lpos: usize,
    llen: usize,
    /// Noten-Loop: Anfang auf der Takt-Uhr (Sechzehntel)
    lstart: f64,
}

/// Klang-Einstellungen einer Spur, einmal pro Block ausgerechnet.
struct DeckFx {
    eq: [f32; 3],
    fmode: u8,
    gf: f32,
    glo: f32,
    ghi: f32,
    rev: f32,
    dly: f32,
}
impl DeckFx {
    fn new(cfg: &Deck, sr: f32) -> Self {
        let (mut eq, mut filt, mut rev, mut dly) = ([1.0f32; 3], 0.5f32, 0.0f32, 0.0f32);
        for r in 0..3 {
            let v = cfg.knob[r];
            match cfg.fx[r] {
                Fx::Filter => filt = v,
                Fx::Hall => rev = v * v,
                Fx::Echo => dly = v * v,
                Fx::Bass => eq[0] = eq_gain(v),
                Fx::Mitten => eq[1] = eq_gain(v),
                Fx::Hoehen => eq[2] = eq_gain(v),
            }
        }
        // DJ-Filter
        let (fmode, gf) = if filt < 0.47 {
            let x = filt / 0.47;
            (1, g_of(80.0 * 250f32.powf(x), sr))
        } else if filt > 0.53 {
            let x = (filt - 0.53) / 0.47;
            (2, g_of(20.0 * 200f32.powf(x), sr))
        } else {
            (0, 0.0)
        };
        DeckFx { eq, fmode, gf, glo: g_of(220.0, sr), ghi: g_of(3200.0, sr), rev, dly }
    }
    /// 3-Band-EQ + DJ-Filter für ein Stereo-Sample
    #[inline]
    fn run(&self, d: &mut DeckState, mut x: [f32; 2]) -> [f32; 2] {
        for c in 0..2 {
            let (low, _, _) = d.lo[c].run(x[c], self.glo, 1.414);
            let (_, _, high) = d.hi[c].run(x[c], self.ghi, 1.414);
            let mid = x[c] - low - high;
            let mut y = low * self.eq[0] + mid * self.eq[1] + high * self.eq[2];
            if self.fmode != 0 {
                let (lp, _, hp) = d.filt[c].run(y, self.gf, 1.1);
                y = if self.fmode == 1 { lp } else { hp };
            }
            x[c] = y;
        }
        x
    }
}

/// Ringpuffer für das Oszilloskop (lock-free).
pub struct Scope {
    pub buf: Vec<AtomicU32>,
    pub pos: AtomicUsize,
}
pub const SCOPE_LEN: usize = 4096;
impl Scope {
    pub fn new() -> Self {
        Scope { buf: (0..SCOPE_LEN).map(|_| AtomicU32::new(0)).collect(), pos: AtomicUsize::new(0) }
    }
    pub fn read(&self, n: usize) -> Vec<f32> {
        let p = self.pos.load(Ordering::Relaxed);
        (0..n)
            .map(|i| {
                let idx = (p + SCOPE_LEN - n + i) % SCOPE_LEN;
                f32::from_bits(self.buf[idx].load(Ordering::Relaxed))
            })
            .collect()
    }
}

// ---------------------------------------------------------------- DSP-Bausteine

#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}
impl Svf {
    /// returns (lp, bp, hp)
    #[inline]
    fn run(&mut self, x: f32, g: f32, k: f32) -> (f32, f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1, x - k * v1 - v2)
    }
}

#[inline]
fn g_of(fc: f32, sr: f32) -> f32 {
    (PI * fc.clamp(10.0, sr * 0.45) / sr).tan()
}

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

#[inline]
fn osc(w: Wave, t: f32, dt: f32) -> f32 {
    match w {
        Wave::Saw => 2.0 * t - 1.0 - blep(t, dt),
        Wave::Square => {
            let s = if t < 0.5 { 1.0 } else { -1.0 };
            s + blep(t, dt) - blep((t + 0.5) % 1.0, dt)
        }
        Wave::Triangle => 4.0 * (t - 0.5).abs() - 1.0,
        Wave::Sine => (TAU * t).sin(),
    }
}

#[inline]
fn adv(ph: &mut f32, inc: f32) {
    *ph += inc;
    if *ph >= 1.0 {
        *ph -= 1.0;
    }
}

struct Rng(u32);
impl Rng {
    #[inline]
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Clone, Copy)]
struct Env {
    stage: Stage,
    level: f32,
}
impl Env {
    fn new() -> Self {
        Env { stage: Stage::Idle, level: 0.0 }
    }
    #[inline]
    fn step(&mut self, ainc: f32, dcoef: f32, sus: f32, rcoef: f32) {
        match self.stage {
            Stage::Attack => {
                self.level += ainc;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level = sus + (self.level - sus) * dcoef,
            Stage::Release => {
                self.level *= rcoef;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
            Stage::Idle => {}
        }
    }
}

#[inline]
fn coef(t: f32, sr: f32) -> f32 {
    (-4.6 / (t * sr)).exp()
}

// ---------------------------------------------------------------- Synth-Stimme

#[derive(Clone)]
struct Voice {
    sound: usize,
    input_note: u8,
    pitch: f32,
    freq: f32,
    vel: f32,
    gate: bool,
    held_by_sustain: bool,
    age: u64,
    /// SRC_LIVE, Loop-Spur (1..=8) oder SRC_PREVIEW
    src: u8,
    /// nur Loop-Stimmen: Sechzehntel bis zum Loslassen
    left: f32,
    ph: [f32; 4],
    env: Env,
    fenv: Env,
    fl: Svf,
    fr: Svf,
}

impl Voice {
    fn new() -> Self {
        Voice {
            sound: 0,
            input_note: 0,
            pitch: 60.0,
            freq: 261.6,
            vel: 0.0,
            gate: false,
            held_by_sustain: false,
            age: 0,
            src: SRC_LIVE,
            left: 0.0,
            ph: [0.0, 0.25, 0.5, 0.0],
            env: Env::new(),
            fenv: Env::new(),
            fl: Svf::default(),
            fr: Svf::default(),
        }
    }
    fn active(&self) -> bool {
        self.env.stage != Stage::Idle
    }
    fn release(&mut self) {
        self.gate = false;
        self.env.stage = Stage::Release;
        self.fenv.stage = Stage::Release;
    }
}

fn midi_hz(p: f32) -> f32 {
    440.0 * 2f32.powf((p - 69.0) / 12.0)
}

// ---------------------------------------------------------------- Drums

#[derive(Clone, Copy)]
struct Drum {
    active: bool,
    pad: usize,
    src: u8,
    kind: DrumKind,
    t: f32,
    len: f32,
    ratio: f32,
    dm: f32,
    amp: f32,
    rev: f32,
    dly: f32,
    ph: f32,
    f1: Svf,
    f2: Svf,
    /// Klangfarbe (nur Beat): 0 = aus, 1 = dunkler (Tiefpass), 2 = heller (Höhen dazu)
    tone: u8,
    tone_g: f32,
    tone_amt: f32,
    /// Härte (nur Beat): Verzerrungsfaktor, 0 = aus
    drive: f32,
}

impl Drum {
    fn idle() -> Self {
        Drum {
            active: false, pad: 0, src: SRC_LIVE, kind: DrumKind::Off, t: 0.0, len: 0.0, ratio: 1.0, dm: 1.0,
            amp: 0.0, rev: 0.0, dly: 0.0, ph: 0.0, f1: Svf::default(), f2: Svf::default(),
            tone: 0, tone_g: 0.0, tone_amt: 0.0, drive: 0.0,
        }
    }

    /// Helligkeit und Härte des Beats auf diesen Schlag legen (einmal beim Anschlag gerechnet).
    fn set_color(&mut self, bright: f32, drive: f32, sr: f32) {
        if bright < 0.48 {
            self.tone = 1;
            self.tone_g = g_of(150.0 * (20000.0f32 / 150.0).powf(bright / 0.48), sr);
        } else if bright > 0.52 {
            self.tone = 2;
            self.tone_g = g_of(2500.0, sr);
            self.tone_amt = (bright - 0.52) / 0.48 * 2.0;
        } else {
            self.tone = 0;
        }
        self.drive = if drive > 0.01 { 1.0 + drive * 9.0 } else { 0.0 };
    }

    #[inline]
    fn sample(&mut self, sr: f32, rng: &mut Rng) -> f32 {
        let t = self.t;
        let r = self.ratio;
        let dm = self.dm;
        let e = |rate: f32| (-t * rate / dm).exp();
        let sine = |f: f32, ph: &mut f32| {
            adv(ph, f / sr);
            (TAU * *ph).sin()
        };
        let out = match self.kind {
            DrumKind::Kick => {
                let f = r * (48.0 + 130.0 * (-t * 30.0).exp());
                let s = sine(f, &mut self.ph) * e(5.0) + rng.next() * (-t * 400.0).exp() * 0.25;
                (s * 1.6).tanh()
            }
            DrumKind::Rumble => {
                let f = r * (40.0 + 60.0 * (-t * 20.0).exp());
                let s = (sine(f, &mut self.ph) * 2.5 * e(1.3)).tanh() * 0.7;
                let (lp, _, _) = self.f1.run(s + rng.next() * 0.05 * e(2.0), g_of(220.0 * r, sr), 1.2);
                lp
            }
            DrumKind::Snare => {
                let tone = sine(185.0 * r, &mut self.ph) * e(22.0) * 0.5;
                let (_, _, hp) = self.f1.run(rng.next(), g_of(1500.0 * r, sr), 1.0);
                tone + hp * e(14.0) * 0.7
            }
            DrumKind::Clap => {
                let (_, bp, _) = self.f1.run(rng.next(), g_of(1200.0 * r, sr), 0.9);
                let env = if t < 0.03 { (-(t % 0.01) * 300.0).exp() } else { (-(t - 0.03) * 12.0 / dm).exp() };
                bp * env * 1.6
            }
            DrumKind::HatClosed | DrumKind::HatOpen => {
                let rate = if self.kind == DrumKind::HatClosed { 60.0 } else { 7.0 };
                let (_, _, hp) = self.f1.run(rng.next(), g_of(7000.0 * r, sr), 1.0);
                hp * e(rate) * 0.5
            }
            DrumKind::Crash => {
                let (_, _, hp) = self.f1.run(rng.next(), g_of(3500.0 * r, sr), 1.2);
                hp * e(1.8) * 0.4 * (t * 300.0).min(1.0)
            }
            DrumKind::Tom => {
                let f = r * (90.0 + 60.0 * (-t * 15.0).exp());
                sine(f, &mut self.ph) * e(6.0)
            }
            DrumKind::Rim => {
                let (_, bp, _) = self.f1.run(rng.next(), g_of(2500.0 * r, sr), 0.8);
                sine(820.0 * r, &mut self.ph) * e(80.0) * 0.6 + bp * (-t * 120.0).exp()
            }
            DrumKind::Shaker => {
                let (_, _, hp) = self.f1.run(rng.next(), g_of(5000.0 * r, sr), 1.0);
                hp * (t / 0.012).min(1.0) * e(25.0) * 0.5
            }
            DrumKind::Impact => {
                let f = r * (30.0 + 80.0 * (-t * 8.0).exp());
                let low = sine(f, &mut self.ph) * e(0.9);
                let (lp, _, _) = self.f1.run(rng.next(), g_of(800.0 * r, sr), 1.0);
                ((low + lp * e(4.0) * 0.8) * 2.0).tanh() * 0.8
            }
            DrumKind::Riser | DrumKind::Drop => {
                let p = (t / self.len).min(1.0);
                let (f, amp) = if self.kind == DrumKind::Riser {
                    (200.0 * 40f32.powf(p), p * p)
                } else {
                    (6000.0 * (1.0 / 40f32).powf(p), (1.0 - p) * (1.0 - p))
                };
                let (_, bp, _) = self.f1.run(rng.next(), g_of(f * r, sr), 0.4);
                let tone = sine(f * r * 0.25, &mut self.ph) * 0.15;
                (bp * 1.4 + tone) * amp
            }
            DrumKind::Zap => {
                let f = r * (80.0 + 3000.0 * (-t * 25.0).exp());
                sine(f, &mut self.ph) * e(8.0)
            }
            DrumKind::TekkKick => {
                // Schneller Pitch-Fall (Punch) auf einen tiefen Ton, der stehen bleibt (Bass),
                // dann hart verzerrt und oben etwas abgerundet, damit es knallt statt kratzt.
                let f = r * (52.0 + 380.0 * (-t * 55.0).exp() + 70.0 * (-t * 9.0).exp());
                let body = sine(f, &mut self.ph) * (-t * 3.2 / dm).exp();
                let click = rng.next() * (-t * 900.0).exp() * 0.6;
                let x = ((body + click) * 9.0).tanh();
                let x = (x * 1.6).clamp(-1.0, 1.0); // noch etwas härter: oben abschneiden
                let (lp, _, _) = self.f1.run(x, g_of(4500.0, sr), 1.3);
                // ganz am Ende sanft ausblenden (kein Knacksen)
                lp * 0.5 * (1.0 - (t / self.len).powi(8))
            }
            DrumKind::Off => 0.0,
        };
        let mut out = out;
        match self.tone {
            1 => out = self.f2.run(out, self.tone_g, 1.414).0,
            2 => out += self.f2.run(out, self.tone_g, 1.414).2 * self.tone_amt,
            _ => {}
        }
        if self.drive > 0.0 {
            // lauter Anteil wird gequetscht, leiser hochgezogen = härter und dichter
            out = (out * self.drive).tanh() / self.drive.powf(0.3);
        }
        self.t += 1.0 / sr;
        if self.t >= self.len {
            self.active = false;
        }
        out * self.amp
    }
}

fn drum_len(k: DrumKind, dm: f32) -> f32 {
    let base = match k {
        DrumKind::Kick => 1.2,
        DrumKind::Rumble => 4.0,
        DrumKind::Snare => 0.6,
        DrumKind::Clap => 0.7,
        DrumKind::HatClosed => 0.2,
        DrumKind::HatOpen => 1.0,
        DrumKind::Crash => 3.5,
        DrumKind::Tom => 1.0,
        DrumKind::Rim => 0.15,
        DrumKind::Shaker => 0.3,
        DrumKind::Impact => 6.0,
        DrumKind::Riser => 3.0,
        DrumKind::Drop => 2.5,
        DrumKind::Zap => 0.8,
        DrumKind::TekkKick => 0.9,
        DrumKind::Off => 0.0,
    };
    base * dm
}

// ---------------------------------------------------------------- Effekte

struct Delay {
    l: Vec<f32>,
    r: Vec<f32>,
    w: usize,
    len: usize,
    lpl: f32,
    lpr: f32,
}
impl Delay {
    fn new(sr: f32) -> Self {
        // Puffer reicht für das langsamste Tempo; benutzt wird `len`
        let cap = (60.0 / BPM_MIN * 0.75 * sr) as usize + 1;
        let mut d = Delay { l: vec![0.0; cap], r: vec![0.0; cap], w: 0, len: 1, lpl: 0.0, lpr: 0.0 };
        d.set_bpm(DEFAULT_BPM, sr);
        d
    }
    /// Echo-Zeit = punktierte Achtel im aktuellen Tempo
    fn set_bpm(&mut self, bpm: f32, sr: f32) {
        let len = ((60.0 / bpm.clamp(BPM_MIN, BPM_MAX) * 0.75 * sr) as usize).clamp(1, self.l.len());
        if len != self.len {
            self.len = len;
            self.w %= len;
        }
    }
    #[inline]
    fn run(&mut self, inl: f32, inr: f32) -> (f32, f32) {
        let dl = self.l[self.w];
        let dr = self.r[self.w];
        self.lpl += 0.35 * (dr - self.lpl);
        self.lpr += 0.35 * (dl - self.lpr);
        self.l[self.w] = (inl + inr) * 0.5 + self.lpl * 0.5;
        self.r[self.w] = self.lpr * 0.5;
        self.w = (self.w + 1) % self.len;
        (dl, dr)
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}
impl Allpass {
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let g = 0.6;
        let b = self.buf[self.i];
        let v = x + g * b;
        self.buf[self.i] = v;
        self.i = (self.i + 1) % self.buf.len();
        b - g * v
    }
}

struct Reverb {
    lines: Vec<Vec<f32>>,
    idx: [usize; 8],
    lp: [f32; 8],
    ap: Vec<Allpass>,
}
impl Reverb {
    fn new(sr: f32) -> Self {
        let s = sr / 48000.0;
        let lens = [1557, 1617, 1491, 1422, 1277, 1356, 1188, 1116];
        let aps = [225, 341, 441, 556];
        Reverb {
            lines: lens.iter().map(|&l| vec![0.0; ((l as f32) * 1.7 * s) as usize]).collect(),
            idx: [0; 8],
            lp: [0.0; 8],
            ap: aps
                .iter()
                .map(|&l| Allpass { buf: vec![0.0; ((l as f32) * s) as usize], i: 0 })
                .collect(),
        }
    }
    #[inline]
    fn run(&mut self, inl: f32, inr: f32) -> (f32, f32) {
        let mut x = (inl + inr) * 0.5;
        for a in &mut self.ap {
            x = a.run(x);
        }
        let mut sum = 0.0;
        for i in 0..8 {
            let o = self.lines[i][self.idx[i]];
            self.lp[i] += 0.3 * (o - self.lp[i]);
            sum += self.lp[i];
        }
        let g = 0.91;
        let mut l = 0.0;
        let mut r = 0.0;
        for i in 0..8 {
            let v = self.lp[i];
            let input = if i % 2 == 0 { x + inl * 0.2 } else { x + inr * 0.2 };
            let n = self.lines[i].len();
            self.lines[i][self.idx[i]] = (v - sum * 0.25) * g + input;
            self.idx[i] = (self.idx[i] + 1) % n;
            if i % 2 == 0 { l += v } else { r += v }
        }
        (l * 0.3, r * 0.3)
    }
}

// ---------------------------------------------------------------- Engine

const VOICES: usize = 40;
const DRUMS: usize = 24;
const CHUNK: usize = 32;

pub struct Engine {
    sr: f32,
    cfg: Config,
    focus: usize,
    voices: Vec<Voice>,
    drums: Vec<Drum>,
    mono_stack: Vec<Vec<u8>>,
    sustain: bool,
    bend: f32,
    modw: f32,
    lfo: [f32; NUM_SOUNDS],
    age: u64,
    rng: Rng,
    delay: Delay,
    reverb: Reverb,
    scope: Arc<Scope>,
    decks: Vec<DeckState>,
    deck_status: Arc<DeckStatus>,
    rec: Option<(Arc<Recorder>, crossbeam_channel::Sender<RecEv>)>,
    /// Taste → (Kanal, Tonhöhe) beim Anschlag, damit Note-Off passt
    rec_notes: [Option<(u8, u8)>; 128],
    /// Noten-Loops: gehaltene Tasten (für die Länge) und Kanal zur Oberfläche
    held: [Option<Held>; 128],
    loop_tx: Option<crossbeam_channel::Sender<LoopNoteEv>>,
    /// Klang der Noten-Loops je Spur: L, R, Hall-Send, Echo-Send
    nb: [[[f32; CHUNK]; 4]; NUM_DECKS],
    beat_on: bool,
    /// Beat startet auf der nächsten „1“
    beat_pending: bool,
    beat_step: usize,
    /// Takt-Uhr: Frames bis zum nächsten Sechzehntel und dessen Nummer (16 = ein Takt)
    six_wait: f64,
    six: u64,
    // Was gerade in Loops aufgenommen wird: Synth + Pads trocken, Hall- und Echo-Send (Mono)
    cl: [f32; CHUNK],
    cr: [f32; CHUNK],
    crv: [f32; CHUNK],
    cdy: [f32; CHUNK],
    // Chunk-Puffer
    dl: [f32; CHUNK],
    dr: [f32; CHUNK],
    sdl: [f32; CHUNK],
    sdr: [f32; CHUNK],
    srl: [f32; CHUNK],
    srr: [f32; CHUNK],
}

impl Engine {
    #[cfg(test)]
    pub fn new(sr: f32, cfg: Config, scope: Arc<Scope>) -> Self {
        Self::with_status(sr, cfg, scope, Arc::new(DeckStatus::new()))
    }

    pub fn with_status(sr: f32, cfg: Config, scope: Arc<Scope>, deck_status: Arc<DeckStatus>) -> Self {
        let mut e = Engine {
            sr,
            cfg,
            focus: 0,
            voices: (0..VOICES).map(|_| Voice::new()).collect(),
            drums: vec![Drum::idle(); DRUMS],
            mono_stack: (0..NUM_SOUNDS).map(|_| Vec::with_capacity(32)).collect(),
            sustain: false,
            bend: 0.0,
            modw: 0.0,
            lfo: [0.0; NUM_SOUNDS],
            age: 0,
            rng: Rng(0x1234_5678),
            delay: Delay::new(sr),
            reverb: Reverb::new(sr),
            scope,
            decks: (0..NUM_DECKS).map(|_| DeckState::default()).collect(),
            deck_status,
            rec: None,
            rec_notes: [None; 128],
            held: [None; 128],
            loop_tx: None,
            nb: [[[0.0; CHUNK]; 4]; NUM_DECKS],
            beat_on: false,
            beat_pending: false,
            beat_step: 0,
            six_wait: 0.0,
            six: 0,
            cl: [0.0; CHUNK],
            cr: [0.0; CHUNK],
            crv: [0.0; CHUNK],
            cdy: [0.0; CHUNK],
            dl: [0.0; CHUNK],
            dr: [0.0; CHUNK],
            sdl: [0.0; CHUNK],
            sdr: [0.0; CHUNK],
            srl: [0.0; CHUNK],
            srr: [0.0; CHUNK],
        };
        // gespeicherte Noten-Loops sind gleich startbereit
        e.note_loops_sync();
        e
    }

    pub fn handle(&mut self, c: Cmd) {
        match c {
            Cmd::Note { ch, note, vel, on } => {
                if self.cfg.is_pad(ch, note) {
                    if on {
                        let hits: [Option<usize>; 4] = {
                            let mut it = self.cfg.pads_for(ch, note);
                            [it.next(), it.next(), it.next(), it.next()]
                        };
                        for i in hits.into_iter().flatten() {
                            self.hit_pad(i, vel as f32 / 127.0);
                        }
                    }
                } else if ch == self.cfg.pad_channel && ch == PAD_CHANNEL {
                    // unbekanntes Pad auf Drum-Kanal: ignorieren
                } else if let Some(b) = self.cfg.beat_key(note) {
                    if on {
                        let want = self.cfg.apply_beat_key(b, self.beat_active());
                        self.set_beat(want);
                    }
                } else if on {
                    self.note_on(note, vel as f32 / 127.0);
                } else {
                    self.note_off(note);
                }
            }
            Cmd::Cc { cc, val } => match cc {
                1 => self.modw = val as f32 / 127.0,
                64 => {
                    self.sustain = val >= 64;
                    if !self.sustain {
                        for v in &mut self.voices {
                            if v.held_by_sustain && v.src == SRC_LIVE {
                                v.held_by_sustain = false;
                                v.release();
                            }
                        }
                    }
                }
                c if (KNOB_BASE_CC..KNOB_BASE_CC + NUM_KNOBS as u8).contains(&c) => {
                    self.cfg.apply_knob(self.focus, (c - KNOB_BASE_CC) as usize, val);
                }
                123 => self.panic(),
                _ => {}
            },
            Cmd::Bend(b) => self.bend = b * 2.0,
            Cmd::Config(c) => {
                self.cfg = *c;
                self.note_loops_sync();
            }
            Cmd::Preview { sound, key, on } => {
                if sound == NOTE_PAD {
                    if let Some(p) = self.cfg.pads.get(key as usize).copied().filter(|_| on) {
                        self.trigger_drum(p, key as usize, 0.8, SRC_PREVIEW);
                    }
                } else if (sound as usize) < NUM_SOUNDS {
                    if on {
                        self.voice_on(sound as usize, key, 0.8, SRC_PREVIEW, 0.0);
                    } else {
                        for v in &mut self.voices {
                            if v.src == SRC_PREVIEW && v.gate && v.input_note == key {
                                v.release();
                            }
                        }
                    }
                }
            }
            Cmd::Focus(f) => self.focus = f.min(NUM_SOUNDS - 1),
            Cmd::PadHit(i, v) => self.hit_pad(i, v),
            Cmd::Panic => self.panic(),
            Cmd::Mix(m) => match m {
                MixEv::Rec(s) if self.is_loop(s) => self.loop_press(s),
                MixEv::Rec(s) => self.deck_play(s, !self.decks[s].playing),
                MixEv::SoloMute(s) if self.is_loop(s) => self.loop_clear(s),
                _ => self.cfg.apply_mix(m),
            },
            Cmd::LoopBuf(i, b) => {
                self.voices_off(i as u8 + 1);
                let d = &mut self.decks[i];
                d.lp = b;
                d.ls = LoopState::Empty;
                d.lpos = 0;
                d.llen = 0;
                self.loop_status(i);
            }
            Cmd::LoopPress(i) => self.loop_press(i),
            Cmd::LoopStop(i) => self.loop_stop(i),
            Cmd::LoopClear(i) => self.loop_clear(i),
            Cmd::DeckLoad(i, song) => {
                let d = &mut self.decks[i];
                d.song = song;
                d.pos = 0.0;
                d.playing = false;
                self.deck_status.playing[i].store(false, Ordering::Relaxed);
            }
            Cmd::DeckToggle(i) => self.deck_play(i, !self.decks[i].playing),
            Cmd::BeatToggle => self.set_beat(!self.beat_active()),
            Cmd::DeckSeek(i, f) => {
                if let Some(s) = &self.decks[i].song {
                    self.decks[i].pos = (f.clamp(0.0, 1.0) as f64) * s.frames() as f64;
                }
            }
        }
    }

    /// Kanal, über den aufgenommene Noten der Noten-Loops zur Oberfläche gehen.
    pub fn attach_loop_tx(&mut self, tx: crossbeam_channel::Sender<LoopNoteEv>) {
        self.loop_tx = Some(tx);
    }

    pub fn attach_recorder(&mut self, r: Arc<Recorder>, tx: crossbeam_channel::Sender<RecEv>) {
        r.sr.store(self.sr as u32, Ordering::Relaxed);
        self.rec = Some((r, tx));
    }

    fn rec_ev(&self, ch: u8, note: u8, vel: u8, on: bool) {
        if let Some((r, tx)) = &self.rec {
            let frame = r.written.load(Ordering::Relaxed);
            let _ = tx.try_send(RecEv { frame, ch, note, vel, on });
        }
    }

    fn deck_play(&mut self, i: usize, on: bool) {
        let d = &mut self.decks[i];
        if d.song.is_none() {
            return;
        }
        if on {
            d.gain = 0.0; // sanft einblenden
        } else {
            d.pos = 0.0; // Stop = zurück an den Anfang
        }
        d.playing = on;
        self.deck_status.playing[i].store(on, Ordering::Relaxed);
    }

    fn render_decks(&mut self, n: usize) {
        let sr = self.sr;
        for (i, d) in self.decks.iter_mut().enumerate() {
            let cfg = &self.cfg.decks[i];
            if cfg.kind == DeckKind::Notes {
                // Stimmen dieses Loops (auch ausklingende) durch EQ/Filter/Fader der Spur
                let fx = DeckFx::new(cfg, sr);
                let target = if cfg.mute { 0.0 } else { vol_gain(cfg.vol) };
                let b = &self.nb[i];
                for k in 0..n {
                    let x = fx.run(d, [b[0][k], b[1][k]]);
                    d.gain += (target - d.gain) * 0.002;
                    let (l, r) = (x[0] * d.gain, x[1] * d.gain);
                    let (rv, dy) = (b[2][k] * d.gain, b[3][k] * d.gain);
                    self.dl[k] += l;
                    self.dr[k] += r;
                    self.srl[k] += rv + l * fx.rev;
                    self.srr[k] += rv + r * fx.rev;
                    self.sdl[k] += dy + l * fx.dly;
                    self.sdr[k] += dy + r * fx.dly;
                }
                continue;
            }
            if cfg.kind == DeckKind::Loop {
                let Some(buf) = d.lp.clone() else { continue };
                if !matches!(d.ls, LoopState::Rec | LoopState::Play | LoopState::Dub) || d.llen == 0 {
                    continue;
                }
                let fx = DeckFx::new(cfg, sr);
                let target = if cfg.mute { 0.0 } else { vol_gain(cfg.vol) };
                for k in 0..n {
                    let cap = [self.cl[k], self.cr[k], self.crv[k], self.cdy[k]];
                    let v = buf.get(d.lpos);
                    let v = match d.ls {
                        LoopState::Rec => {
                            buf.set(d.lpos, cap);
                            [0.0; 4] // man hört sich ja schon live
                        }
                        LoopState::Dub => {
                            buf.set(d.lpos, std::array::from_fn(|c| v[c] + cap[c]));
                            v
                        }
                        _ => v,
                    };
                    d.lpos += 1;
                    if d.lpos >= d.llen {
                        d.lpos = 0;
                        if d.ls == LoopState::Rec {
                            d.ls = LoopState::Play;
                        }
                    }
                    let x = fx.run(d, [v[0], v[1]]);
                    d.gain += (target - d.gain) * 0.002;
                    let (l, r) = (x[0] * d.gain, x[1] * d.gain);
                    // Hall/Echo des Sounds kommen aus dem Loop, die Knobs der Spur legen noch etwas dazu
                    let (rv, dy) = (v[2] * d.gain, v[3] * d.gain);
                    self.dl[k] += l;
                    self.dr[k] += r;
                    self.srl[k] += rv + l * fx.rev;
                    self.srr[k] += rv + r * fx.rev;
                    self.sdl[k] += dy + l * fx.dly;
                    self.sdr[k] += dy + r * fx.dly;
                }
                self.deck_status.loop_state[i].store(d.ls as u8, Ordering::Relaxed);
                self.deck_status.pos[i].store(d.lpos as u64, Ordering::Relaxed);
                continue;
            }
            if !d.playing {
                continue;
            }
            let Some(song) = d.song.clone() else { continue };
            let step = song.sr as f64 / sr as f64;
            let frames = song.frames() as f64;
            let target = if cfg.mute { 0.0 } else { vol_gain(cfg.vol) * 0.56 };
            let fx = DeckFx::new(cfg, sr);
            for k in 0..n {
                if d.pos >= frames {
                    if cfg.looped {
                        d.pos = 0.0;
                    } else {
                        d.playing = false;
                        d.pos = 0.0;
                        break;
                    }
                }
                let p = d.pos.floor() as usize;
                let fr = (d.pos - p as f64) as f32;
                let (a0, a1) = song.frame(p);
                let (b0, b1) = song.frame(p + 1);
                d.pos += step;
                let x = fx.run(d, [a0 + (b0 - a0) * fr, a1 + (b1 - a1) * fr]);
                d.gain += (target - d.gain) * 0.002;
                let (l, r) = (x[0] * d.gain, x[1] * d.gain);
                self.dl[k] += l;
                self.dr[k] += r;
                self.srl[k] += l * fx.rev;
                self.srr[k] += r * fx.rev;
                self.sdl[k] += l * fx.dly;
                self.sdr[k] += r * fx.dly;
            }
            self.deck_status.playing[i].store(d.playing, Ordering::Relaxed);
            self.deck_status.pos[i].store(d.pos as u64, Ordering::Relaxed);
        }
    }

    // ------------------------------------------------------------ Looper

    fn is_loop(&self, i: usize) -> bool {
        self.cfg.decks[i].kind.is_loop()
    }

    fn is_note_loop(&self, i: usize) -> bool {
        self.cfg.decks[i].kind == DeckKind::Notes
    }

    /// Alle Stimmen einer Quelle loslassen (z. B. Loop-Spur gestoppt)
    fn voices_off(&mut self, src: u8) {
        for v in &mut self.voices {
            if v.src == src && v.gate {
                v.release();
            }
        }
    }

    // ------------------------------------------------------------ Noten-Loops

    /// Frames je Sechzehntel beim eingestellten Tempo
    fn step_len(&self) -> f64 {
        self.sr as f64 * 60.0 / self.cfg.beat.bpm.clamp(BPM_MIN, BPM_MAX) as f64 / 4.0
    }

    /// Jetzt auf der Takt-Uhr in Sechzehnteln (Ende des zuletzt gerechneten Blocks)
    fn clock_now(&self) -> f64 {
        self.six as f64 - self.six_wait / self.step_len()
    }

    /// Länge eines Noten-Loops in Sechzehnteln
    fn note_steps(&self, i: usize) -> f64 {
        self.cfg.decks[i].loop_bars.max(1) as f64 * 16.0
    }

    /// Position im Noten-Loop (Sechzehntel, 0..Länge) zu einem Zeitpunkt der Takt-Uhr
    fn loop_pos(&self, i: usize, t: f64) -> f64 {
        (t - self.decks[i].lstart).rem_euclid(self.note_steps(i))
    }

    fn note_loop_recording(&self, i: usize) -> bool {
        self.is_note_loop(i) && matches!(self.decks[i].ls, LoopState::Rec | LoopState::Dub)
    }

    fn emit_loop_note(&self, deck: usize, note: LoopNote) {
        if let Some(tx) = &self.loop_tx {
            let _ = tx.try_send(LoopNoteEv { deck, note });
        }
    }

    /// Taste live angeschlagen: merken, wenn gerade ein Noten-Loop aufnimmt
    fn loop_rec_on(&mut self, key: u8, vel: u8, sound: u8) {
        let mut decks = 0u8;
        for d in 0..NUM_DECKS {
            if self.note_loop_recording(d) {
                decks |= 1 << d;
            }
        }
        self.held[key as usize] = (decks != 0).then(|| Held { t: self.clock_now(), vel, sound, decks });
    }

    /// Taste losgelassen: jetzt steht die Länge fest → Note an die Oberfläche
    fn loop_rec_off(&mut self, key: u8) {
        let Some(h) = self.held[key as usize].take() else { return };
        let now = self.clock_now();
        for d in 0..NUM_DECKS {
            if h.decks & (1 << d) == 0 || !self.is_note_loop(d) {
                continue;
            }
            let steps = self.note_steps(d);
            let start = self.loop_pos(d, h.t) as f32;
            let len = (now - h.t).clamp(0.25, steps) as f32;
            self.emit_loop_note(d, LoopNote { start, len, key, sound: h.sound, vel: h.vel });
        }
    }

    fn play_loop_note(&mut self, i: usize, n: LoopNote) {
        let vel = n.vel as f32 / 127.0;
        let src = i as u8 + 1;
        if n.is_pad() {
            if let Some(p) = self.cfg.pads.get(n.key as usize).copied() {
                self.trigger_drum(p, n.key as usize, vel, src);
            }
        } else if (n.sound as usize) < NUM_SOUNDS {
            self.voice_on(n.sound as usize, n.key, vel, src, n.len);
        }
    }

    /// Nach einer neuen Config: Noten-Loop mit Noten ist „gestoppt“, ohne Noten „leer“;
    /// Spuren, die kein Noten-Loop mehr sind, verstummen.
    fn note_loops_sync(&mut self) {
        for i in 0..NUM_DECKS {
            if !self.is_note_loop(i) {
                if self.voices.iter().any(|v| v.src == i as u8 + 1 && v.gate) {
                    self.voices_off(i as u8 + 1);
                }
                continue;
            }
            let has = !self.cfg.decks[i].notes.is_empty();
            let d = &mut self.decks[i];
            d.ls = match d.ls {
                LoopState::Empty if has => LoopState::Stopped,
                LoopState::Stopped if !has => LoopState::Empty,
                s => s,
            };
            self.loop_status(i);
        }
    }

    /// Pro Block: fällige Noten der laufenden Noten-Loops anschlagen, abgelaufene loslassen.
    /// Allokiert nichts.
    fn note_loops_tick(&mut self, n: usize) {
        let adv = n as f64 / self.step_len();
        for v in &mut self.voices {
            if src_deck(v.src).is_some() && v.gate {
                v.left -= adv as f32;
                if v.left <= 0.0 {
                    v.release();
                }
            }
        }
        let now = self.clock_now();
        for i in 0..NUM_DECKS {
            if !self.is_note_loop(i) || !matches!(self.decks[i].ls, LoopState::Rec | LoopState::Play | LoopState::Dub) {
                continue;
            }
            let steps = self.note_steps(i);
            let p1 = now - self.decks[i].lstart;
            let p0 = p1 - adv;
            if self.decks[i].ls == LoopState::Rec && p1 >= steps {
                self.decks[i].ls = LoopState::Play;
            }
            for k in 0..self.cfg.decks[i].notes.len() {
                let nt = self.cfg.decks[i].notes[k];
                let st = nt.start as f64;
                if !(0.0..steps).contains(&st) {
                    continue;
                }
                // nächster Zeitpunkt dieser Note ab p0 (der Loop wiederholt sich alle `steps`)
                let q = st + steps * ((p0 - st) / steps).ceil();
                if q < p1 {
                    self.play_loop_note(i, nt);
                }
            }
            let d = &mut self.decks[i];
            d.lpos = (p1.rem_euclid(steps) * 1000.0) as usize;
            d.llen = (steps * 1000.0) as usize;
            self.loop_status(i);
        }
    }

    fn loop_status(&self, i: usize) {
        let d = &self.decks[i];
        self.deck_status.loop_state[i].store(d.ls as u8, Ordering::Relaxed);
        self.deck_status.loop_len[i].store(d.llen as u64, Ordering::Relaxed);
        self.deck_status.pos[i].store(d.lpos as u64, Ordering::Relaxed);
    }

    /// Läuft schon etwas im Takt (Beat oder Loop)? Sonst darf die Takt-Uhr neu anfangen.
    fn grid_busy(&self) -> bool {
        self.beat_on || self.beat_pending || self.decks.iter().any(|d| d.ls.on_grid())
    }

    /// Takt-Uhr neu starten, damit die „1“ jetzt ist (nur wenn nichts im Takt läuft).
    fn restart_clock_if_idle(&mut self) {
        if !self.grid_busy() {
            self.six = 0;
            self.six_wait = 0.0;
        }
    }

    fn loop_press(&mut self, i: usize) {
        let notes = self.is_note_loop(i);
        if !notes && self.decks[i].lp.is_none() {
            return;
        }
        let has_notes = notes && !self.cfg.decks[i].notes.is_empty();
        use LoopState::*;
        let next = match self.decks[i].ls {
            Empty | Stopped if has_notes => {
                self.restart_clock_if_idle();
                StartArmed
            }
            Empty => {
                self.restart_clock_if_idle();
                Armed
            }
            Armed => Empty,
            Rec => Rec, // hört nach der eingestellten Länge von selbst auf
            Play => Dub,
            Dub => Play,
            Stopped => {
                self.restart_clock_if_idle();
                StartArmed
            }
            StartArmed => Stopped,
        };
        self.decks[i].ls = next;
        self.loop_status(i);
    }

    fn loop_stop(&mut self, i: usize) {
        use LoopState::*;
        self.voices_off(i as u8 + 1);
        // Noten-Loop: was schon aufgenommen ist, bleibt
        let keep = self.is_note_loop(i) && !self.cfg.decks[i].notes.is_empty();
        let d = &mut self.decks[i];
        d.ls = match d.ls {
            _ if keep => Stopped,
            Armed | Rec | Empty => Empty,
            _ => Stopped,
        };
        if d.ls == Empty {
            d.llen = 0;
        }
        d.lpos = 0;
        self.loop_status(i);
    }

    fn loop_clear(&mut self, i: usize) {
        self.voices_off(i as u8 + 1);
        let d = &mut self.decks[i];
        d.ls = LoopState::Empty;
        d.llen = 0;
        d.lpos = 0;
        self.loop_status(i);
    }

    /// Auf jeder „1“: wartende Loops und den Beat starten.
    fn bar_start(&mut self) {
        let bar = self.sr as f64 * 60.0 / self.cfg.beat.bpm.clamp(BPM_MIN, BPM_MAX) as f64 * 4.0;
        for i in 0..NUM_DECKS {
            let bars = self.cfg.decks[i].loop_bars as f64;
            if self.cfg.decks[i].kind == DeckKind::Notes {
                let six = self.six as f64;
                let c = &self.cfg.decks[i];
                let d = &mut self.decks[i];
                match d.ls {
                    LoopState::Armed => {
                        d.ls = LoopState::Rec;
                        d.gain = if c.mute { 0.0 } else { vol_gain(c.vol) };
                    }
                    LoopState::StartArmed => d.ls = LoopState::Play,
                    _ => continue,
                }
                d.lstart = six;
                self.loop_status(i);
                continue;
            }
            let d = &mut self.decks[i];
            let Some(buf) = &d.lp else { continue };
            match d.ls {
                LoopState::Armed => {
                    d.llen = ((bar * bars).round() as usize).min(buf.frames());
                    d.lpos = 0;
                    d.ls = LoopState::Rec;
                    let c = &self.cfg.decks[i];
                    d.gain = if c.mute { 0.0 } else { vol_gain(c.vol) };
                }
                LoopState::StartArmed => {
                    d.lpos = 0;
                    d.ls = LoopState::Play;
                }
                _ => continue,
            }
            self.loop_status(i);
        }
        if self.beat_pending {
            self.beat_pending = false;
            self.beat_on = true;
            self.beat_step = 0;
        }
    }

    fn panic(&mut self) {
        for v in &mut self.voices {
            v.env = Env::new();
            v.gate = false;
        }
        for d in &mut self.drums {
            d.active = false;
        }
        for s in &mut self.mono_stack {
            s.clear();
        }
        self.beat_on = false;
        self.beat_pending = false;
        self.deck_status.beat_step.store(-1, Ordering::Relaxed);
        for i in 0..NUM_DECKS {
            if self.decks[i].ls != LoopState::Empty {
                self.loop_stop(i);
            }
        }
    }

    /// Pad live angeschlagen (MPK oder Klick): spielen und in aufnehmende Noten-Loops schreiben.
    fn hit_pad(&mut self, i: usize, vel: f32) {
        let Some(p) = self.cfg.pads.get(i).copied() else { return };
        self.trigger_drum(p, i, vel, SRC_LIVE);
        let now = self.clock_now();
        let vel = (vel * 127.0).clamp(1.0, 127.0) as u8;
        for d in 0..NUM_DECKS {
            if self.note_loop_recording(d) {
                let start = self.loop_pos(d, now) as f32;
                self.emit_loop_note(d, LoopNote { start, len: 1.0, key: i as u8, sound: NOTE_PAD, vel });
            }
        }
    }

    fn beat_active(&self) -> bool {
        self.beat_on || self.beat_pending
    }

    /// Beat an/aus. Er startet immer auf einer „1“: läuft nichts im Takt, sofort (die Takt-Uhr
    /// fängt neu an), sonst auf der nächsten „1“, damit er zu den Loops passt.
    /// Läuft er schon, bleibt er im Takt (Stilwechsel ohne Holpern).
    fn set_beat(&mut self, on: bool) {
        if on && !self.beat_active() {
            self.restart_clock_if_idle();
            self.beat_pending = true;
        }
        if !on {
            self.beat_on = false;
            self.beat_pending = false;
            self.deck_status.beat_step.store(-1, Ordering::Relaxed);
        }
    }

    /// Takt-Uhr: pro Audio-Block prüfen, ob ein neues Sechzehntel fällig ist; auf der „1“
    /// starten wartende Loops, bei laufendem Beat wird der Schritt gespielt.
    /// Genauigkeit: ein Block (32 Samples ≈ 0,7 ms). Allokiert nichts.
    fn clock_tick(&mut self, n: usize) {
        let step_len = self.sr as f64 * 60.0 / self.cfg.beat.bpm.clamp(BPM_MIN, BPM_MAX) as f64 / 4.0;
        while self.six_wait < n as f64 {
            if self.six % 16 == 0 {
                self.bar_start();
            }
            if self.beat_on {
                self.beat_step_play();
            }
            self.six += 1;
            self.six_wait += step_len;
        }
        self.six_wait -= n as f64;
        self.deck_status.sixteenth.store(self.six, Ordering::Relaxed);
    }

    fn beat_step_play(&mut self) {
        let st = &BEAT_STYLES[self.cfg.beat.style.min(BEAT_STYLES.len() - 1)];
        let vol = self.cfg.beat.vol;
        for t in st.tracks {
            let pat = t.pat.as_bytes();
            let Some(vel) = beat_vel(pat[self.beat_step % pat.len()]) else { continue };
            let b = &self.cfg.beat;
            let mut pad = Pad::new(t.kind);
            pad.level = vol; // Kurve kommt in trigger_drum (vol_gain)
            pad.decay = (t.decay + b.length - 0.5).clamp(0.0, 1.0);
            pad.tune = t.tune + b.tune_semis();
            pad.reverb = b.reverb_for(pad.reverb);
            self.trigger_drum(pad, usize::MAX, vel, SRC_LIVE);
        }
        self.deck_status.beat_step.store(self.beat_step as i32, Ordering::Relaxed);
        self.beat_step = (self.beat_step + 1) % BEAT_LOOP;
    }

    fn trigger_drum(&mut self, p: Pad, i: usize, vel: f32, src: u8) {
        if p.kind == DrumKind::Off {
            return;
        }
        if p.kind == DrumKind::HatClosed {
            for d in &mut self.drums {
                if d.active && d.kind == DrumKind::HatOpen {
                    d.active = false;
                }
            }
        }
        // gleiches Pad mit langen Sounds nicht stapeln
        let slot = self
            .drums
            .iter()
            .position(|d| !d.active)
            .unwrap_or_else(|| {
                (0..DRUMS)
                    .max_by(|&a, &b| self.drums[a].t.partial_cmp(&self.drums[b].t).unwrap())
                    .unwrap()
            });
        if src == SRC_LIVE {
            let gm = gm_drum(p.kind);
            self.rec_ev(9, gm, (vel * 127.0).clamp(1.0, 127.0) as u8, true);
        }
        let dm = 0.25 * 16f32.powf(p.decay);
        self.drums[slot] = Drum {
            active: true,
            pad: i,
            src,
            kind: p.kind,
            t: 0.0,
            len: drum_len(p.kind, dm),
            ratio: 2f32.powf(p.tune / 12.0),
            dm,
            amp: (0.3 + 0.7 * vel) * vol_gain(p.level) * 0.94 * match p.kind {
                DrumKind::Impact | DrumKind::Riser | DrumKind::Drop | DrumKind::Rumble => 0.6,
                _ => 1.0,
            },
            rev: p.reverb,
            dly: p.delay,
            ph: 0.0,
            f1: Svf::default(),
            f2: Svf::default(),
            tone: 0,
            tone_g: 0.0,
            tone_amt: 0.0,
            drive: 0.0,
        };
        if i == usize::MAX {
            // Schlag vom Beat: Helligkeit und Härte aus den Beat-Reglern
            let b = self.cfg.beat;
            self.drums[slot].set_color(b.bright, b.drive, self.sr);
        } else {
            // Pad: eigene Härte, Helligkeit neutral
            self.drums[slot].set_color(0.5, p.drive, self.sr);
        }
    }

    fn note_on(&mut self, note: u8, vel: f32) {
        let s = self.cfg.keymap[note as usize];
        if s < 0 {
            return;
        }
        let s = s as usize;
        self.focus = s;
        let pitch_i = (note as i32 + self.cfg.sounds[s].octave as i32 * 12).clamp(0, 127) as u8;
        let ch = sound_channel(s);
        if let Some((pc, pp)) = self.rec_notes[note as usize].take() {
            self.rec_ev(pc, pp, 0, false);
        }
        self.rec_ev(ch, pitch_i, (vel * 127.0).clamp(1.0, 127.0) as u8, true);
        self.rec_notes[note as usize] = Some((ch, pitch_i));
        self.loop_rec_on(note, (vel * 127.0).clamp(1.0, 127.0) as u8, s as u8);
        self.voice_on(s, note, vel, SRC_LIVE, 0.0);
    }

    /// Stimme für Sound `s` anschlagen. `src`: wer spielt (live, Loop-Spur, Probehören);
    /// `left`: bei Loop-Stimmen die Länge in Sechzehnteln.
    fn voice_on(&mut self, s: usize, note: u8, vel: f32, src: u8, left: f32) {
        let snd = &self.cfg.sounds[s];
        let pitch = note as f32 + snd.octave as f32 * 12.0;
        self.age += 1;
        if snd.mono {
            if src == SRC_LIVE {
                self.mono_stack[s].retain(|&n| n != note);
                self.mono_stack[s].push(note);
            }
            if let Some(v) = self.voices.iter_mut().find(|v| v.sound == s && v.src == src && v.active() && v.gate) {
                v.input_note = note;
                v.pitch = pitch;
                v.vel = vel;
                v.held_by_sustain = false;
                v.left = left;
                return;
            }
        }
        // gleiche Note → gleiche Stimme neu anschlagen
        let idx = self
            .voices
            .iter()
            .position(|v| v.active() && v.sound == s && v.src == src && v.input_note == note)
            .or_else(|| self.voices.iter().position(|v| !v.active()))
            .unwrap_or_else(|| {
                let released = self.voices.iter().enumerate().filter(|(_, v)| !v.gate).min_by_key(|(_, v)| v.age);
                match released {
                    Some((i, _)) => i,
                    None => self.voices.iter().enumerate().min_by_key(|(_, v)| v.age).unwrap().0,
                }
            });
        let v = &mut self.voices[idx];
        let was_active = v.active() && v.sound == s;
        let glide = snd.params[GLIDE] > 0.01;
        v.sound = s;
        v.input_note = note;
        v.pitch = pitch;
        if !(was_active && glide) {
            v.freq = midi_hz(pitch);
        }
        if !was_active {
            v.fl = Svf::default();
            v.fr = Svf::default();
            v.env.level = 0.0;
            v.fenv.level = 0.0;
        }
        v.vel = vel;
        v.gate = true;
        v.held_by_sustain = false;
        v.src = src;
        v.left = left;
        v.age = self.age;
        v.env.stage = Stage::Attack;
        v.fenv.stage = Stage::Attack;
    }

    fn note_off(&mut self, note: u8) {
        if let Some((pc, pp)) = self.rec_notes[note as usize].take() {
            self.rec_ev(pc, pp, 0, false);
        }
        self.loop_rec_off(note);
        // Mono-Sounds: zurück zur vorherigen gehaltenen Taste
        for s in 0..NUM_SOUNDS {
            if !self.cfg.sounds[s].mono {
                continue;
            }
            let st = &mut self.mono_stack[s];
            let was_top = st.last() == Some(&note);
            st.retain(|&n| n != note);
            if was_top {
                if let Some(&prev) = st.last() {
                    let oct = self.cfg.sounds[s].octave as f32 * 12.0;
                    if let Some(v) = self.voices.iter_mut().find(|v| v.sound == s && v.src == SRC_LIVE && v.gate && v.input_note == note) {
                        v.input_note = prev;
                        v.pitch = prev as f32 + oct;
                    }
                    return;
                }
            }
        }
        let sus = self.sustain;
        for v in &mut self.voices {
            if v.gate && v.src == SRC_LIVE && v.input_note == note {
                if sus {
                    v.held_by_sustain = true;
                } else {
                    v.release();
                }
            }
        }
    }

    fn render_chunk(&mut self, n: usize) {
        let sr = self.sr;
        for b in [&mut self.dl, &mut self.dr, &mut self.sdl, &mut self.sdr, &mut self.srl, &mut self.srr, &mut self.cl, &mut self.cr, &mut self.crv, &mut self.cdy] {
            b[..n].fill(0.0);
        }
        for d in self.nb.iter_mut() {
            for b in d.iter_mut() {
                b[..n].fill(0.0);
            }
        }
        // LFOs
        let mut lfo = [0.0f32; NUM_SOUNDS];
        for s in 0..NUM_SOUNDS {
            let rate = lfo_hz(self.cfg.sounds[s].params[LFO_RATE]);
            self.lfo[s] = (self.lfo[s] + rate * n as f32 / sr) % 1.0;
            lfo[s] = (TAU * self.lfo[s]).sin();
        }
        let bend = self.bend;
        let modw = self.modw;
        for v in self.voices.iter_mut() {
            if !v.active() {
                continue;
            }
            let snd = &self.cfg.sounds[v.sound];
            let p = &snd.params;
            let l = lfo[v.sound];
            // Glide
            let target = midi_hz(v.pitch + bend);
            let gt = p[GLIDE] * p[GLIDE];
            if gt > 0.001 {
                let c = (-(n as f32) / (gt * sr * 0.3)).exp();
                v.freq = target + (v.freq - target) * c;
            } else {
                v.freq = target;
            }
            let vib = (p[LFO_PITCH] * p[LFO_PITCH] * 100.0 + modw * 25.0) * l;
            let f = v.freq * 2f32.powf(vib / 1200.0);
            let det = p[DETUNE] * p[DETUNE] * 50.0;
            let r = 2f32.powf(det / 1200.0);
            let semi2 = osc2_semis(p[OSC2_SEMI]);
            let inc = [
                f / r / sr,
                f * r / sr,
                f * 2f32.powf(semi2 / 12.0) * 2f32.powf(det * 0.3 / 1200.0) / sr,
                f * 0.5 / sr,
            ];
            let ainc = 1.0 / (time_s(p[ATTACK]) * sr);
            let dcoef = coef(time_s(p[DECAY]), sr);
            let sus = p[SUSTAIN];
            let rcoef = coef(time_s(p[RELEASE]), sr);
            let fainc = 1.0 / (time_s(p[F_ATTACK]) * sr);
            let fdcoef = coef(time_s(p[F_DECAY]), sr);
            // Filter-Cutoff (pro Chunk)
            let oct = p[CUTOFF] * 1000f32.log2()
                + (p[ENV_AMT] - 0.5) * 2.0 * 7.0 * v.fenv.level
                + l * (p[LFO_CUT] * 3.0 + modw * 1.5)
                + (v.pitch - 60.0) / 12.0 * 0.3
                + v.vel * 0.5;
            let g = g_of(20.0 * 2f32.powf(oct), sr);
            let k = 2.0 - 1.95 * p[RESO];
            let drive = 1.0 + p[DRIVE] * 6.0;
            let dcomp = 0.8 / drive.sqrt();
            let mix2 = p[OSC2_MIX];
            let m1 = 1.0 - mix2 * 0.5;
            let sub = p[SUB];
            let noise = p[NOISE] * p[NOISE];
            let w = p[WIDTH];
            let wa = 0.5 + 0.5 * w;
            let wb = 0.5 - 0.5 * w;
            let vol = vol_gain(p[VOLUME]) * 1.4 * (0.35 + 0.65 * v.vel) * 0.9;
            let (sd, srv) = (p[DELAY] * p[DELAY], p[REVERB] * p[REVERB]);
            let (w1, w2) = (snd.wave1, snd.wave2);
            let deck = src_deck(v.src);
            let capture = v.src == SRC_LIVE;
            for i in 0..n {
                let a = osc(w1, v.ph[0], inc[0]);
                let b = osc(w1, v.ph[1], inc[1]);
                let o2 = osc(w2, v.ph[2], inc[2]);
                let s = (TAU * v.ph[3]).sin();
                for j in 0..4 {
                    adv(&mut v.ph[j], inc[j]);
                }
                let base = o2 * mix2 + s * sub + self.rng.next() * noise;
                let xl = (a * wa + b * wb) * m1 + base;
                let xr = (a * wb + b * wa) * m1 + base;
                let xl = (xl * 0.5 * drive).tanh() * dcomp;
                let xr = (xr * 0.5 * drive).tanh() * dcomp;
                let (yl, _, _) = v.fl.run(xl, g, k);
                let (yr, _, _) = v.fr.run(xr, g, k);
                v.env.step(ainc, dcoef, sus, rcoef);
                v.fenv.step(fainc, fdcoef, 0.0, rcoef);
                let e = v.env.level * vol;
                let (ol, or) = (yl * e, yr * e);
                if let Some(k) = deck {
                    // Noten-Loop: geht über die Spur (Fader, EQ, Mute)
                    let b = &mut self.nb[k];
                    b[0][i] += ol;
                    b[1][i] += or;
                    b[2][i] += (ol + or) * 0.5 * srv;
                    b[3][i] += (ol + or) * 0.5 * sd;
                    continue;
                }
                self.dl[i] += ol;
                self.dr[i] += or;
                self.sdl[i] += ol * sd;
                self.sdr[i] += or * sd;
                self.srl[i] += ol * srv;
                self.srr[i] += or * srv;
                if capture {
                    self.cl[i] += ol;
                    self.cr[i] += or;
                    self.crv[i] += (ol + or) * 0.5 * srv;
                    self.cdy[i] += (ol + or) * 0.5 * sd;
                }
            }
        }
        // Drums
        for d in self.drums.iter_mut() {
            if !d.active {
                continue;
            }
            let (rv, dy) = (d.rev * d.rev, d.dly * d.dly);
            let capture = d.pad != usize::MAX && d.src == SRC_LIVE; // Beat-Drums kommen nicht in den Loop
            let deck = src_deck(d.src);
            for i in 0..n {
                if !d.active {
                    break;
                }
                let s = d.sample(sr, &mut self.rng);
                if let Some(k) = deck {
                    let b = &mut self.nb[k];
                    b[0][i] += s;
                    b[1][i] += s;
                    b[2][i] += s * rv;
                    b[3][i] += s * dy;
                    continue;
                }
                self.dl[i] += s;
                self.dr[i] += s;
                self.srl[i] += s * rv;
                self.srr[i] += s * rv;
                self.sdl[i] += s * dy;
                self.sdr[i] += s * dy;
                if capture {
                    self.cl[i] += s;
                    self.cr[i] += s;
                    self.crv[i] += s * rv;
                    self.cdy[i] += s * dy;
                }
            }
        }
    }

    /// Füllt einen interleaved Puffer.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let frames = out.len() / channels;
        let master = vol_gain(self.cfg.master);
        self.delay.set_bpm(self.cfg.beat.bpm, self.sr);
        let mut f = 0;
        while f < frames {
            let n = CHUNK.min(frames - f);
            self.clock_tick(n);
            self.note_loops_tick(n);
            self.render_chunk(n);
            self.render_decks(n);
            for i in 0..n {
                let (del_l, del_r) = self.delay.run(self.sdl[i], self.sdr[i]);
                let (rl, rr) = self.reverb.run(self.srl[i] + del_l * 0.3, self.srr[i] + del_r * 0.3);
                let l = ((self.dl[i] + del_l + rl) * master).tanh();
                let r = ((self.dr[i] + del_r + rr) * master).tanh();
                let fr = &mut out[(f + i) * channels..(f + i + 1) * channels];
                if channels == 1 {
                    fr[0] = (l + r) * 0.5;
                } else {
                    fr[0] = l;
                    fr[1] = r;
                    for x in fr.iter_mut().skip(2) {
                        *x = 0.0;
                    }
                }
                if let Some((rc, _)) = &self.rec {
                    rc.push(l, r);
                }
                let p = self.scope.pos.load(Ordering::Relaxed);
                self.scope.buf[p].store(((l + r) * 0.5).to_bits(), Ordering::Relaxed);
                self.scope.pos.store((p + 1) % SCOPE_LEN, Ordering::Relaxed);
            }
            f += n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(e: &mut Engine, secs: f32) -> (f32, f32) {
        let mut buf = vec![0.0f32; 512 * 2];
        let (mut peak, mut sum, mut n) = (0.0f32, 0.0f32, 0.0f32);
        for _ in 0..(secs * 48000.0 / 512.0) as usize {
            e.render(&mut buf, 2);
            for &x in &buf {
                assert!(x.is_finite(), "NaN/inf");
                peak = peak.max(x.abs());
                sum += x * x;
                n += 1.0;
            }
        }
        (peak, (sum / n).sqrt())
    }

    #[test]
    fn presets_and_pads_sound() {
        for p in factory_presets() {
            let mut cfg = Config::default();
            cfg.sounds[0] = p.clone();
            cfg.keymap = vec![0; 128];
            let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
            for n in [50u8, 57, 62] {
                e.handle(Cmd::Note { ch: 0, note: n, vel: 110, on: true });
            }
            let (pk, rms) = run(&mut e, 1.5);
            for n in [50u8, 57, 62] {
                e.handle(Cmd::Note { ch: 0, note: n, vel: 0, on: false });
            }
            run(&mut e, 0.5);
            println!("{:12} peak {:.2} rms {:.3}", p.name, pk, rms);
            assert!(rms > 0.01, "{} zu leise", p.name);
        }
        for k in DrumKind::ALL {
            if k == DrumKind::Off { continue; }
            let mut cfg = Config::default();
            cfg.pads[0] = Pad::new(k);
            let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
            e.handle(Cmd::Note { ch: PAD_CHANNEL, note: 36, vel: 110, on: true });
            let (pk, rms) = run(&mut e, 3.0);
            println!("{:12} peak {:.2} rms {:.3}", k.name(), pk, rms);
            assert!(pk > 0.05, "{} zu leise", k.name());
        }
    }
}

#[cfg(test)]
mod deck_tests {
    use super::*;
    #[test]
    fn deck_plays_files() {
        let Ok(list) = std::env::var("CINESYNTH_TEST_SONGS") else { return };
        for f in list.split(':') {
            let s = crate::song::load(std::path::Path::new(f)).expect(f);
            println!("{f}: {:.2}s @ {} Hz", s.seconds(), s.sr);
            let mut cfg = Config::default();
            cfg.decks[0].knob = [0.3, 0.0, 0.3]; // Hall, Echo, Filter dumpf
            let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
            e.handle(Cmd::DeckLoad(0, Some(Arc::new(s))));
            e.handle(Cmd::DeckToggle(0));
            let mut buf = vec![0.0f32; 1024];
            let mut peak = 0.0f32;
            for _ in 0..50 {
                e.render(&mut buf, 2);
                for &x in &buf { assert!(x.is_finite()); peak = peak.max(x.abs()); }
            }
            println!("  peak {peak:.3} playing={}", e.decks[0].playing);
            assert!(peak > 0.01);
        }
    }
}

#[cfg(test)]
mod rec_tests {
    use super::*;
    #[test]
    fn engine_records_take() {
        let r = Arc::new(Recorder::new());
        let (tx, rx) = crossbeam_channel::bounded(1000);
        let mut e = Engine::new(48000.0, Config::default(), Arc::new(Scope::new()));
        e.attach_recorder(r.clone(), tx);
        let mut buf = vec![0.0f32; 512];
        let mut run = |e: &mut Engine, n: usize| for _ in 0..n { e.render(&mut buf, 2); };
        run(&mut e, 50); // Stille vorne (wird abgeschnitten)
        e.handle(Cmd::Note { ch: 0, note: 62, vel: 100, on: true });   // Dark Pad
        e.handle(Cmd::Note { ch: 0, note: 50, vel: 100, on: true });   // Rumble Bass
        e.handle(Cmd::PadHit(0, 0.9));
        run(&mut e, 100);
        e.handle(Cmd::Note { ch: 0, note: 62, vel: 0, on: false });
        e.handle(Cmd::Note { ch: 0, note: 50, vel: 0, on: false });
        run(&mut e, 200);
        let evs: Vec<RecEv> = rx.try_iter().collect();
        println!("events {:?}", evs);
        assert_eq!(evs.iter().filter(|x| x.on).count(), 3);
        let names: [String; 16] = std::array::from_fn(|i| format!("ch{i}"));
        let t = crate::rec::save(&r, &evs, &names, 122.0).unwrap();
        println!("take {:?} {:.2}s notes {}", t.wav, t.seconds, t.notes);
        assert!(t.seconds > 0.8 && t.seconds < 4.0);
        std::env::var("KEEP_TAKE").is_err().then(|| { let _ = std::fs::remove_file(&t.wav); if let Some(m) = &t.mid { let _ = std::fs::remove_file(m); } });
        if let Some(m) = &t.mid { println!("MID {}", m.display()); }
    }

    #[test]
    fn beat_plays_in_time() {
        for st in BEAT_STYLES {
            for t in st.tracks {
                assert!(matches!(t.pat.len(), 16 | 32 | 64), "{}: {}", st.name(), t.pat);
                assert!(t.pat.bytes().all(|c| c == b'.' || beat_vel(c).is_some()), "{}: {}", st.name(), t.pat);
            }
        }
        let r = Arc::new(Recorder::new());
        let (tx, rx) = crossbeam_channel::bounded(1000);
        let mut cfg = Config::default();
        cfg.beat.style = BEAT_STYLES.iter().position(|s| s.names.0 == "Techno").unwrap();
        let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
        e.attach_recorder(r, tx);
        e.handle(Cmd::BeatToggle);
        // genau ein Takt (16 Sechzehntel) im Standard-Tempo, minus ein Block, damit Schritt 1 des 2. Takts fehlt
        let bar = (48000.0 * 60.0 / DEFAULT_BPM * 4.0) as usize;
        let mut buf = vec![0.0f32; 64];
        for _ in 0..(bar - 64) / 32 {
            e.render(&mut buf, 2);
        }
        let evs: Vec<RecEv> = rx.try_iter().collect();
        let kicks: Vec<u64> = evs.iter().filter(|x| x.note == 36).map(|x| x.frame).collect();
        println!("techno: {} hits, kicks at {:?}", evs.len(), kicks);
        assert_eq!(kicks.len(), 4);
        let beat = bar as u64 / 4;
        for (k, f) in kicks.iter().enumerate() {
            assert!((*f as i64 - k as i64 * beat as i64).abs() <= 32, "kick {k} at {f}");
        }
        let techno = BEAT_STYLES.iter().position(|s| s.names.0 == "Techno").unwrap();
        let hits = BEAT_STYLES[techno].tracks.iter().map(|t| t.pat.chars().filter(|c| *c != '.').count()).sum::<usize>();
        assert_eq!(evs.len(), hits);
        e.handle(Cmd::Panic);
        assert_eq!(e.deck_status.beat(), None);
        // Beat-Tasten: C2 = Stil 1, D2 = Stil 2, E2 = Stopp
        let mut cfg = e.cfg.clone();
        cfg.beat_keys[36] = 1;
        cfg.beat_keys[38] = 2;
        cfg.beat_keys[40] = BEAT_KEY_STOP;
        e.handle(Cmd::Config(Box::new(cfg)));
        let press = |e: &mut Engine, n: u8| {
            e.handle(Cmd::Note { ch: 0, note: n, vel: 100, on: true });
            e.handle(Cmd::Note { ch: 0, note: n, vel: 0, on: false });
            e.render(&mut [0.0; 64], 2);
        };
        press(&mut e, 36);
        assert!(e.beat_on && e.cfg.beat.style == 1);
        press(&mut e, 38);
        assert!(e.beat_on && e.cfg.beat.style == 2, "wechseln");
        press(&mut e, 38);
        assert!(!e.beat_on, "gleiche Taste nochmal = stopp");
        press(&mut e, 36);
        press(&mut e, 40);
        assert!(!e.beat_on, "Stopp-Taste");
        assert!(e.voices.iter().all(|v| !v.active()), "Beat-Tasten spielen keinen Synth-Ton");
    }
}

#[cfg(test)]
mod loop_tests {
    use super::*;

    const SR: f32 = 48000.0;

    /// Engine mit Spur 1 als 1-Takt-Loop bei 120 BPM (1 Takt = 2 s = 96 000 Frames)
    fn looper() -> (Engine, usize) {
        let mut cfg = Config::default();
        cfg.beat.bpm = 120.0;
        cfg.decks[0].kind = DeckKind::Loop;
        cfg.decks[0].loop_bars = 1;
        cfg.decks[0].knob = [0.0, 0.0, 0.5]; // kein Extra-Hall/Echo, Filter aus
        cfg.sounds[0].params[REVERB] = 0.0;
        cfg.sounds[0].params[DELAY] = 0.0;
        cfg.keymap = vec![0; 128];
        let mut e = Engine::new(SR, cfg, Arc::new(Scope::new()));
        e.handle(Cmd::LoopBuf(0, Some(Arc::new(LoopBuf::new(SR)))));
        (e, 96_000)
    }

    /// `frames` Frames rendern, RMS zurück
    fn rms(e: &mut Engine, frames: usize) -> f32 {
        let mut buf = vec![0.0f32; 64];
        let (mut s, mut n) = (0.0f32, 0.0f32);
        for _ in 0..frames / 32 {
            e.render(&mut buf, 2);
            for &x in &buf {
                assert!(x.is_finite());
                s += x * x;
                n += 1.0;
            }
        }
        (s / n.max(1.0)).sqrt()
    }

    fn silence_voices(e: &mut Engine) {
        for v in &mut e.voices {
            v.env = Env::new();
            v.gate = false;
        }
        for d in &mut e.drums {
            d.active = false;
        }
        // auch Hall- und Echo-Fahnen weg
        e.reverb = Reverb::new(SR);
        e.delay = Delay::new(SR);
    }

    #[test]
    fn loop_records_then_plays() {
        let (mut e, bar) = looper();
        e.handle(Cmd::Mix(MixEv::Rec(0))); // REC ARM: nichts läuft → Aufnahme sofort
        e.handle(Cmd::Note { ch: 0, note: 60, vel: 110, on: true });
        rms(&mut e, 32);
        assert_eq!(e.decks[0].ls, LoopState::Rec);
        assert_eq!(e.decks[0].llen, bar);
        rms(&mut e, bar / 2);
        e.handle(Cmd::Note { ch: 0, note: 60, vel: 0, on: false });
        rms(&mut e, bar / 2 - 32);
        assert_eq!(e.decks[0].ls, LoopState::Play, "nach einem Takt spielt der Loop");
        // Live-Ton weg: was jetzt klingt, kommt nur noch aus dem Loop
        silence_voices(&mut e);
        let first = rms(&mut e, bar / 4);
        println!("loop plays back: rms {first:.4}");
        assert!(first > 0.01, "Loop ist zu hören");
        // Stumm (MUTE) → still, Loop läuft aber im Takt weiter
        let mut cfg = e.cfg.clone();
        cfg.decks[0].mute = true;
        e.handle(Cmd::Config(Box::new(cfg.clone())));
        rms(&mut e, 4800);
        assert!(rms(&mut e, 4800) < 1e-3, "MUTE macht still");
        assert_eq!(e.decks[0].ls, LoopState::Play);
        // SOLO + MUTE löscht
        e.handle(Cmd::Mix(MixEv::SoloMute(0)));
        assert_eq!(e.decks[0].ls, LoopState::Empty);
        assert_eq!(e.deck_status.loop_state(0), LoopState::Empty);
    }

    /// Noten-Loop: 1 Takt bei 120 BPM = 16 Sechzehntel à 6000 Frames
    fn note_looper() -> (Engine, crossbeam_channel::Receiver<LoopNoteEv>) {
        let (mut e, _) = looper();
        let mut cfg = e.cfg.clone();
        cfg.decks[0].kind = DeckKind::Notes;
        e.handle(Cmd::LoopBuf(0, None));
        e.handle(Cmd::Config(Box::new(cfg)));
        let (tx, rx) = crossbeam_channel::bounded(100);
        e.attach_loop_tx(tx);
        (e, rx)
    }

    #[test]
    fn note_loop_records_notes_and_plays_them() {
        let (mut e, rx) = note_looper();
        let step = 6000;
        e.handle(Cmd::LoopPress(0)); // nichts läuft → Aufnahme sofort
        rms(&mut e, 32);
        assert_eq!(e.decks[0].ls, LoopState::Rec);
        // auf Schritt 4 (Schlag 2) eine Taste, zwei Sechzehntel lang; auf Schritt 8 ein Pad
        rms(&mut e, step * 4 - 32);
        e.handle(Cmd::Note { ch: 0, note: 64, vel: 100, on: true });
        rms(&mut e, step * 2);
        e.handle(Cmd::Note { ch: 0, note: 64, vel: 0, on: false });
        rms(&mut e, step * 2);
        e.handle(Cmd::PadHit(0, 0.8));
        let got: Vec<LoopNoteEv> = rx.try_iter().collect();
        assert_eq!(got.len(), 2, "Taste + Pad aufgenommen: {got:?}");
        let key = got.iter().find(|g| !g.note.is_pad()).unwrap().note;
        let pad = got.iter().find(|g| g.note.is_pad()).unwrap().note;
        println!("key {key:?}  pad {pad:?}");
        assert!((key.start - 4.0).abs() < 0.05, "Start auf Schritt 4");
        assert!((key.len - 2.0).abs() < 0.05, "zwei Sechzehntel lang");
        assert_eq!((key.key, key.sound, key.vel), (64, 0, 100));
        assert!((pad.start - 8.0).abs() < 0.05 && pad.key == 0);
        // Oberfläche übernimmt die Noten in die Config
        let mut cfg = e.cfg.clone();
        cfg.decks[0].notes = got.iter().map(|g| g.note).collect();
        e.handle(Cmd::Config(Box::new(cfg.clone())));
        rms(&mut e, step * 8);
        assert_eq!(e.decks[0].ls, LoopState::Play, "nach einem Takt spielt der Loop");
        silence_voices(&mut e);
        // zweite Runde: bis kurz vor Schritt 4 still, dann klingt die Note über die Spur
        assert!(rms(&mut e, step * 4 - 64) < 1e-3, "vor der Note still");
        rms(&mut e, 128);
        assert!(e.voices.iter().any(|v| v.gate && v.src == 1 && v.input_note == 64), "Loop schlägt die Note an");
        let on = rms(&mut e, step);
        println!("note loop plays: rms {on:.4}");
        assert!(on > 0.01, "Loop ist zu hören");
        // nach zwei Sechzehnteln wieder losgelassen
        rms(&mut e, step + 200);
        assert!(!e.voices.iter().any(|v| v.gate && v.src == 1), "Note wieder losgelassen");
        // Pad auf Schritt 8 kommt über die Spur
        rms(&mut e, step * 2);
        assert!(e.drums.iter().any(|d| d.active && d.src == 1), "Pad aus dem Loop");
        // Live-Note-Off lässt Loop-Stimmen in Ruhe
        let mut cfg2 = cfg.clone();
        cfg2.decks[0].notes = vec![LoopNote { start: 0.0, len: 15.0, key: 60, sound: 0, vel: 100 }];
        e.handle(Cmd::Config(Box::new(cfg2)));
        rms(&mut e, step * 9); // über die „1“ der nächsten Runde
        assert!(e.voices.iter().any(|v| v.gate && v.src == 1 && v.input_note == 60));
        e.handle(Cmd::Note { ch: 0, note: 60, vel: 0, on: false });
        assert!(e.voices.iter().any(|v| v.gate && v.src == 1 && v.input_note == 60), "Loop-Stimme bleibt");
        // MUTE: still; Stop: Inhalt bleibt, Zustand Stopped
        let mut m = e.cfg.clone();
        m.decks[0].mute = true;
        e.handle(Cmd::Config(Box::new(m)));
        rms(&mut e, 4800);
        assert!(rms(&mut e, 4800) < 1e-3, "MUTE macht still");
        e.handle(Cmd::LoopStop(0));
        assert_eq!(e.decks[0].ls, LoopState::Stopped);
        assert!(!e.voices.iter().any(|v| v.gate && v.src == 1));
        // REC ARM startet ihn wieder (Noten vorhanden → kein neues Aufnehmen)
        e.handle(Cmd::Mix(MixEv::Rec(0)));
        assert_eq!(e.decks[0].ls, LoopState::StartArmed);
        rms(&mut e, 64);
        assert_eq!(e.decks[0].ls, LoopState::Play);
    }

    #[test]
    fn note_loop_drawn_without_playing() {
        let (mut e, _rx) = note_looper();
        let mut cfg = e.cfg.clone();
        cfg.decks[0].notes = vec![LoopNote { start: 0.0, len: 1.0, key: 3, sound: NOTE_PAD, vel: 120 }];
        e.handle(Cmd::Config(Box::new(cfg.clone())));
        assert_eq!(e.decks[0].ls, LoopState::Stopped, "gezeichnete Noten = startbereit");
        e.handle(Cmd::LoopPress(0));
        rms(&mut e, 64);
        assert_eq!(e.decks[0].ls, LoopState::Play);
        assert!(e.drums.iter().any(|d| d.active && d.src == 1 && d.pad == 3));
        // Probehören klingt, wird aber nicht aufgenommen und geht nicht über die Spur
        e.handle(Cmd::Preview { sound: 0, key: 70, on: true });
        assert!(e.voices.iter().any(|v| v.gate && v.src == SRC_PREVIEW));
        e.handle(Cmd::Preview { sound: 0, key: 70, on: false });
        assert!(!e.voices.iter().any(|v| v.gate && v.src == SRC_PREVIEW));
        // alle Noten weg → leer
        cfg.decks[0].notes.clear();
        e.handle(Cmd::LoopStop(0));
        e.handle(Cmd::Config(Box::new(cfg)));
        assert_eq!(e.decks[0].ls, LoopState::Empty);
    }

    #[test]
    fn quantize_snaps_to_grid() {
        let mut n = vec![
            LoopNote { start: 3.8, len: 1.7, key: 60, sound: 0, vel: 90 },
            LoopNote { start: 4.2, len: 0.3, key: 60, sound: 0, vel: 90 },
            LoopNote { start: 15.7, len: 0.6, key: 62, sound: 0, vel: 90 },
        ];
        quantize_notes(&mut n, 16.0);
        assert_eq!(n.len(), 2, "doppelte Note auf Schritt 4 zusammengefasst");
        assert_eq!((n[0].start, n[0].len), (4.0, 2.0));
        assert_eq!((n[1].start, n[1].len), (0.0, 1.0), "knapp vor der 1 → an den Anfang");
    }

    #[test]
    fn overdub_adds_and_beat_is_not_recorded() {
        let (mut e, bar) = looper();
        // Beat läuft beim Aufnehmen mit, kommt aber nicht in den Loop
        e.handle(Cmd::BeatToggle);
        rms(&mut e, 32);
        e.handle(Cmd::Mix(MixEv::Rec(0)));
        // wartet auf die nächste „1“
        rms(&mut e, bar / 2);
        assert_eq!(e.decks[0].ls, LoopState::Armed);
        rms(&mut e, bar / 2 + 64);
        assert_eq!(e.decks[0].ls, LoopState::Rec, "startet auf der 1");
        rms(&mut e, bar);
        assert_eq!(e.decks[0].ls, LoopState::Play);
        e.handle(Cmd::BeatToggle);
        silence_voices(&mut e);
        rms(&mut e, 4800);
        assert!(rms(&mut e, bar / 2) < 1e-3, "Beat steckt nicht im Loop");
        // Overdub: ein Ton kommt dazu und bleibt
        e.handle(Cmd::LoopPress(0));
        assert_eq!(e.decks[0].ls, LoopState::Dub);
        e.handle(Cmd::Note { ch: 0, note: 64, vel: 110, on: true });
        rms(&mut e, bar / 4);
        e.handle(Cmd::Note { ch: 0, note: 64, vel: 0, on: false });
        rms(&mut e, bar - bar / 4);
        e.handle(Cmd::LoopPress(0));
        assert_eq!(e.decks[0].ls, LoopState::Play);
        silence_voices(&mut e);
        let r = rms(&mut e, bar);
        println!("after overdub: rms {r:.4}");
        assert!(r > 0.005, "Overdub ist im Loop");
        // Panik stoppt, Inhalt bleibt; REC ARM startet ihn wieder auf der 1
        e.handle(Cmd::Panic);
        assert_eq!(e.decks[0].ls, LoopState::Stopped);
        e.handle(Cmd::Mix(MixEv::Rec(0)));
        rms(&mut e, 64);
        assert_eq!(e.decks[0].ls, LoopState::Play);
        assert!(rms(&mut e, bar) > 0.005);
    }

    #[test]
    fn beat_waits_for_the_one_while_looping() {
        let (mut e, bar) = looper();
        let (tx, rx) = crossbeam_channel::bounded(1000);
        e.attach_recorder(Arc::new(Recorder::new()), tx);
        e.handle(Cmd::Mix(MixEv::Rec(0)));
        rms(&mut e, 32);
        let t0 = e.rec.as_ref().unwrap().0.written.load(Ordering::Relaxed) - 32;
        rms(&mut e, bar / 3);
        e.handle(Cmd::BeatToggle);
        rms(&mut e, 64);
        assert!(!e.beat_on && e.beat_pending, "Beat wartet auf die 1");
        rms(&mut e, bar);
        assert!(e.beat_on);
        let first = rx.try_iter().find(|x| x.ch == 9 && x.on).expect("Beat spielt").frame;
        println!("loop start {t0}, first beat hit {first}");
        assert!((first as i64 - (t0 + bar as u64) as i64).abs() <= 64, "erster Schlag auf der 1 des Loops");
    }
}

#[cfg(test)]
mod beat_level_tests {
    use super::*;

    /// Pad-Härte: verzerrt hörbar, bleibt heil.
    #[test]
    fn pad_drive() {
        let hit = |drive: f32| {
            let mut cfg = Config::default();
            cfg.pads[0] = Pad { drive, decay: 0.55, ..Pad::new(DrumKind::TekkKick) };
            let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
            e.handle(Cmd::PadHit(0, 1.0));
            let mut out = vec![0.0f32; 24000 * 2];
            for c in out.chunks_mut(512) {
                e.render(c, 2);
            }
            assert!(out.iter().all(|x| x.is_finite()));
            (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt()
        };
        let (clean, hard) = (hit(0.0), hit(1.0));
        println!("Tekk Kick pad rms: clean {clean:.3}, hard {hard:.3}");
        assert!(clean > 0.02 && hard > clean, "hart klingt dichter");
    }

    /// Beat-Klangregler: Extremstellungen bleiben heil und ändern den Klang hörbar.
    #[test]
    fn beat_sound_knobs() {
        let render = |f: &dyn Fn(&mut BeatCfg)| -> (f32, f32, f32) {
            let mut cfg = Config::default();
            cfg.beat.style = BEAT_STYLES.iter().position(|s| s.names.0 == "Tekk 2").unwrap();
            cfg.beat.bpm = 175.0;
            f(&mut cfg.beat);
            let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
            e.handle(Cmd::BeatToggle);
            let mut out = vec![0.0f32; 48000 * 2 * 2];
            for c in out.chunks_mut(512) {
                e.render(c, 2);
            }
            assert!(out.iter().all(|x| x.is_finite()));
            let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
            // Höhenanteil: mittlere Differenz aufeinanderfolgender Samples
            let hf = out.chunks(2).collect::<Vec<_>>().windows(2).map(|w| (w[1][0] - w[0][0]).abs()).sum::<f32>() / out.len() as f32;
            (peak, rms, hf)
        };
        let base = render(&|_| {});
        let cases: [(&str, &dyn Fn(&mut BeatCfg)); 7] = [
            ("dunkel", &|b| b.bright = 0.0),
            ("hell", &|b| b.bright = 1.0),
            ("hart", &|b| b.drive = 1.0),
            ("tief", &|b| b.tune = 0.0),
            ("hoch", &|b| b.tune = 1.0),
            ("lang", &|b| b.length = 1.0),
            ("hall", &|b| b.reverb = 1.0),
        ];
        println!("normal  peak {:.2} rms {:.3} hf {:.4}", base.0, base.1, base.2);
        for (n, f) in cases {
            let r = render(f);
            println!("{n:7} peak {:.2} rms {:.3} hf {:.4}", r.0, r.1, r.2);
            assert!(r.1 > 0.05, "{n} zu leise");
            assert!((r.1 - base.1).abs() > 0.005 || (r.2 - base.2).abs() > 0.0005, "{n} ändert nichts");
        }
        assert!(render(cases[0].1).2 < base.2, "dunkel hat weniger Höhen");
        assert!(render(cases[1].1).2 > base.2, "hell hat mehr Höhen");
    }

    /// Jeder Beat-Stil 4 Takte lang: keine NaN, hörbar, nicht übersteuert.
    /// `CINESYNTH_BEAT_WAV=Ordner` schreibt jeden Stil als WAV (zum Anhören).
    #[test]
    fn beats_sound() {
        let dir = std::env::var("CINESYNTH_BEAT_WAV").ok();
        for (i, st) in BEAT_STYLES.iter().enumerate() {
            let mut cfg = Config::default();
            cfg.beat.style = i;
            match st.names.0 {
                "Tekk" => cfg.beat.bpm = 158.0,
                "Tekk 2" => cfg.beat.bpm = 175.0,
                _ => {}
            }
            let bars = 4.0 * 240.0 / cfg.beat.bpm;
            let mut e = Engine::new(48000.0, cfg, Arc::new(Scope::new()));
            e.handle(Cmd::BeatToggle);
            let mut out = vec![0.0f32; (bars * 48000.0) as usize * 2];
            for c in out.chunks_mut(512) {
                e.render(c, 2);
            }
            let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
            println!("{:12} peak {peak:.2} rms {rms:.3}", st.name());
            assert!(out.iter().all(|x| x.is_finite()));
            assert!(rms > 0.02, "{} zu leise", st.name());
            if let Some(d) = &dir {
                let pcm: Vec<u8> = out.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
                let mut w = Vec::new();
                w.extend(b"RIFF");
                w.extend((36 + pcm.len() as u32).to_le_bytes());
                w.extend(b"WAVEfmt ");
                w.extend(16u32.to_le_bytes());
                w.extend(1u16.to_le_bytes());
                w.extend(2u16.to_le_bytes());
                w.extend(48000u32.to_le_bytes());
                w.extend((48000u32 * 4).to_le_bytes());
                w.extend(4u16.to_le_bytes());
                w.extend(16u16.to_le_bytes());
                w.extend(b"data");
                w.extend((pcm.len() as u32).to_le_bytes());
                w.extend(pcm);
                std::fs::write(format!("{d}/beat-{}.wav", st.names.1.replace(' ', "-")), w).unwrap();
            }
        }
    }
}
