//! Datenmodell: Sounds (Synth-Patches), Pads (Drums/FX), Knob-Zuordnung, Config.
use serde::{Deserialize, Serialize};

pub const NUM_SOUNDS: usize = 8;
pub const NUM_PADS: usize = 16;
pub const NUM_KNOBS: usize = 8;
/// Pads des MPK Mini MK3: Bank A = 36..43, Bank B = 44..51 auf MIDI-Kanal 10.
pub const PAD_BASE_NOTE: u8 = 36;
pub const PAD_CHANNEL: u8 = 9;
/// Knobs des MPK Mini MK3 (Programm 1): CC 70..77.
pub const KNOB_BASE_CC: u8 = 70;

// ---------------------------------------------------------------- Parameter

pub const OSC2_MIX: usize = 0;
pub const OSC2_SEMI: usize = 1;
pub const DETUNE: usize = 2;
pub const SUB: usize = 3;
pub const NOISE: usize = 4;
pub const WIDTH: usize = 5;
pub const CUTOFF: usize = 6;
pub const RESO: usize = 7;
pub const DRIVE: usize = 8;
pub const ENV_AMT: usize = 9;
pub const F_ATTACK: usize = 10;
pub const F_DECAY: usize = 11;
pub const ATTACK: usize = 12;
pub const DECAY: usize = 13;
pub const SUSTAIN: usize = 14;
pub const RELEASE: usize = 15;
pub const LFO_RATE: usize = 16;
pub const LFO_CUT: usize = 17;
pub const LFO_PITCH: usize = 18;
pub const GLIDE: usize = 19;
pub const DELAY: usize = 20;
pub const REVERB: usize = 21;
pub const VOLUME: usize = 22;
pub const NP: usize = 23;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Osc,
    Filter,
    Amp,
    Mod,
    Fx,
}

impl Group {
    pub const ALL: [Group; 5] = [Group::Osc, Group::Filter, Group::Amp, Group::Mod, Group::Fx];
    pub fn name(self) -> &'static str {
        match self {
            Group::Osc => "OSZILLATOR",
            Group::Filter => "FILTER",
            Group::Amp => "LAUTSTÄRKE",
            Group::Mod => "BEWEGUNG",
            Group::Fx => "EFFEKTE",
        }
    }
}

pub struct ParamInfo {
    pub name: &'static str,
    pub default: f32,
    pub group: Group,
}

pub const PARAMS: [ParamInfo; NP] = [
    ParamInfo { name: "Osc 2", default: 0.5, group: Group::Osc },
    ParamInfo { name: "Osc 2 Ton", default: 0.5, group: Group::Osc },
    ParamInfo { name: "Detune", default: 0.3, group: Group::Osc },
    ParamInfo { name: "Sub", default: 0.0, group: Group::Osc },
    ParamInfo { name: "Rauschen", default: 0.0, group: Group::Osc },
    ParamInfo { name: "Breite", default: 0.5, group: Group::Osc },
    ParamInfo { name: "Cutoff", default: 0.6, group: Group::Filter },
    ParamInfo { name: "Resonanz", default: 0.2, group: Group::Filter },
    ParamInfo { name: "Drive", default: 0.1, group: Group::Filter },
    ParamInfo { name: "Env Menge", default: 0.6, group: Group::Filter },
    ParamInfo { name: "F Attack", default: 0.0, group: Group::Filter },
    ParamInfo { name: "F Decay", default: 0.4, group: Group::Filter },
    ParamInfo { name: "Attack", default: 0.05, group: Group::Amp },
    ParamInfo { name: "Decay", default: 0.45, group: Group::Amp },
    ParamInfo { name: "Sustain", default: 0.7, group: Group::Amp },
    ParamInfo { name: "Release", default: 0.4, group: Group::Amp },
    ParamInfo { name: "LFO Tempo", default: 0.4, group: Group::Mod },
    ParamInfo { name: "LFO→Filter", default: 0.0, group: Group::Mod },
    ParamInfo { name: "Vibrato", default: 0.0, group: Group::Mod },
    ParamInfo { name: "Glide", default: 0.0, group: Group::Mod },
    ParamInfo { name: "Delay", default: 0.15, group: Group::Fx },
    ParamInfo { name: "Hall", default: 0.25, group: Group::Fx },
    ParamInfo { name: "Volume", default: 0.7, group: Group::Fx },
];

/// Zeit-Mapping 0..1 → Sekunden (1 ms .. 12 s, kubisch).
pub fn time_s(x: f32) -> f32 {
    0.001 + 12.0 * x * x * x
}
pub fn cutoff_hz(x: f32) -> f32 {
    20.0 * 1000f32.powf(x)
}
pub fn osc2_semis(x: f32) -> f32 {
    ((x - 0.5) * 48.0).round()
}
pub fn lfo_hz(x: f32) -> f32 {
    0.05 * 400f32.powf(x)
}

/// Anzeige-Text für einen Parameterwert.
pub fn display(idx: usize, v: f32) -> String {
    match idx {
        OSC2_SEMI => format!("{:+}", osc2_semis(v) as i32),
        DETUNE => format!("{:.0} ct", v * v * 50.0),
        CUTOFF => {
            let hz = cutoff_hz(v);
            if hz >= 1000.0 { format!("{:.1} k", hz / 1000.0) } else { format!("{:.0} Hz", hz) }
        }
        ENV_AMT => format!("{:+.0}%", (v - 0.5) * 200.0),
        F_ATTACK | F_DECAY | ATTACK | DECAY | RELEASE => {
            let t = time_s(v);
            if t >= 1.0 { format!("{:.1} s", t) } else { format!("{:.0} ms", t * 1000.0) }
        }
        LFO_RATE => format!("{:.2} Hz", lfo_hz(v)),
        GLIDE => format!("{:.0} ms", v * v * 1000.0),
        _ => format!("{:.0}%", v * 100.0),
    }
}

// ---------------------------------------------------------------- Sounds

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Wave {
    Saw,
    Square,
    Triangle,
    Sine,
}

impl Wave {
    pub const ALL: [Wave; 4] = [Wave::Saw, Wave::Square, Wave::Triangle, Wave::Sine];
    pub fn name(self) -> &'static str {
        match self {
            Wave::Saw => "Säge",
            Wave::Square => "Rechteck",
            Wave::Triangle => "Dreieck",
            Wave::Sine => "Sinus",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Sound {
    pub name: String,
    pub wave1: Wave,
    pub wave2: Wave,
    #[serde(default)]
    pub mono: bool,
    #[serde(default)]
    pub octave: i8,
    pub params: Vec<f32>,
}

impl Sound {
    pub fn init(name: &str) -> Self {
        Sound {
            name: name.to_string(),
            wave1: Wave::Saw,
            wave2: Wave::Saw,
            mono: false,
            octave: 0,
            params: PARAMS.iter().map(|p| p.default).collect(),
        }
    }
    fn with(mut self, f: &[(usize, f32)]) -> Self {
        for &(i, v) in f {
            self.params[i] = v;
        }
        self
    }
    fn waves(mut self, a: Wave, b: Wave) -> Self {
        self.wave1 = a;
        self.wave2 = b;
        self
    }
    fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    fn oct(mut self, o: i8) -> Self {
        self.octave = o;
        self
    }
    pub fn fix(&mut self) {
        let n = self.params.len();
        if n < NP {
            self.params.extend(PARAMS[n..].iter().map(|p| p.default));
        }
        self.params.truncate(NP);
        for v in &mut self.params {
            *v = v.clamp(0.0, 1.0);
        }
        self.octave = self.octave.clamp(-3, 3);
    }
}

pub fn factory_presets() -> Vec<Sound> {
    use Wave::*;
    vec![
        Sound::init("Dark Pad").waves(Saw, Saw).with(&[
            (OSC2_SEMI, 0.75), (DETUNE, 0.6), (WIDTH, 0.9), (CUTOFF, 0.45), (RESO, 0.15),
            (ENV_AMT, 0.62), (F_ATTACK, 0.5), (F_DECAY, 0.7), (ATTACK, 0.55), (DECAY, 0.6),
            (SUSTAIN, 0.85), (RELEASE, 0.6), (LFO_RATE, 0.25), (LFO_CUT, 0.25),
            (REVERB, 0.7), (DELAY, 0.25), (VOLUME, 0.6),
        ]),
        Sound::init("Rumble Bass").waves(Saw, Square).oct(-1).mono().with(&[
            (SUB, 0.7), (CUTOFF, 0.32), (RESO, 0.3), (DRIVE, 0.4), (ENV_AMT, 0.65),
            (F_DECAY, 0.3), (ATTACK, 0.02), (DECAY, 0.35), (SUSTAIN, 0.6), (RELEASE, 0.2),
            (REVERB, 0.3), (DELAY, 0.0), (WIDTH, 0.1), (GLIDE, 0.15),
        ]),
        Sound::init("Acid Bass").waves(Saw, Saw).oct(-1).mono().with(&[
            (OSC2_MIX, 0.0), (CUTOFF, 0.33), (RESO, 0.8), (ENV_AMT, 0.82), (F_DECAY, 0.25),
            (DRIVE, 0.5), (ATTACK, 0.01), (SUSTAIN, 0.5), (DECAY, 0.3), (RELEASE, 0.15),
            (GLIDE, 0.2), (DELAY, 0.2), (REVERB, 0.1), (WIDTH, 0.2),
        ]),
        Sound::init("Sub Bass").waves(Sine, Sine).oct(-1).mono().with(&[
            (OSC2_MIX, 0.0), (SUB, 0.3), (CUTOFF, 0.5), (DRIVE, 0.25), (ATTACK, 0.02),
            (SUSTAIN, 1.0), (RELEASE, 0.2), (REVERB, 0.0), (DELAY, 0.0), (WIDTH, 0.0),
            (ENV_AMT, 0.5),
        ]),
        Sound::init("Pluck Arp").waves(Square, Saw).with(&[
            (OSC2_SEMI, 0.75), (CUTOFF, 0.4), (ENV_AMT, 0.8), (F_DECAY, 0.25), (ATTACK, 0.01),
            (DECAY, 0.3), (SUSTAIN, 0.0), (RELEASE, 0.3), (DELAY, 0.45), (REVERB, 0.4),
        ]),
        Sound::init("Glass Lead").waves(Triangle, Sine).with(&[
            (OSC2_SEMI, 0.75), (CUTOFF, 0.75), (ATTACK, 0.1), (SUSTAIN, 0.8),
            (LFO_PITCH, 0.3), (LFO_RATE, 0.55), (DELAY, 0.4), (REVERB, 0.5), (ENV_AMT, 0.5),
        ]),
        Sound::init("Strings").waves(Saw, Saw).with(&[
            (DETUNE, 0.45), (WIDTH, 0.8), (CUTOFF, 0.5), (ATTACK, 0.5), (RELEASE, 0.55),
            (SUSTAIN, 0.9), (LFO_CUT, 0.1), (REVERB, 0.6), (ENV_AMT, 0.55),
        ]),
        Sound::init("Drone").waves(Saw, Square).with(&[
            (OSC2_SEMI, 0.25), (DETUNE, 0.8), (NOISE, 0.15), (CUTOFF, 0.3), (RESO, 0.4),
            (LFO_RATE, 0.1), (LFO_CUT, 0.5), (ATTACK, 0.8), (RELEASE, 0.8), (SUSTAIN, 1.0),
            (REVERB, 0.85), (DELAY, 0.3), (WIDTH, 1.0), (ENV_AMT, 0.5),
        ]),
        Sound::init("Init"),
    ]
}

// ---------------------------------------------------------------- Pads

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum DrumKind {
    Kick,
    Rumble,
    Snare,
    Clap,
    HatClosed,
    HatOpen,
    Crash,
    Tom,
    Rim,
    Shaker,
    Impact,
    Riser,
    Drop,
    Zap,
    Off,
}

impl DrumKind {
    pub const ALL: [DrumKind; 15] = [
        DrumKind::Kick, DrumKind::Rumble, DrumKind::Snare, DrumKind::Clap,
        DrumKind::HatClosed, DrumKind::HatOpen, DrumKind::Crash, DrumKind::Tom,
        DrumKind::Rim, DrumKind::Shaker, DrumKind::Impact, DrumKind::Riser,
        DrumKind::Drop, DrumKind::Zap, DrumKind::Off,
    ];
    pub fn name(self) -> &'static str {
        match self {
            DrumKind::Kick => "Kick",
            DrumKind::Rumble => "Rumble",
            DrumKind::Snare => "Snare",
            DrumKind::Clap => "Clap",
            DrumKind::HatClosed => "Hat zu",
            DrumKind::HatOpen => "Hat offen",
            DrumKind::Crash => "Crash",
            DrumKind::Tom => "Tom",
            DrumKind::Rim => "Rim",
            DrumKind::Shaker => "Shaker",
            DrumKind::Impact => "Impact",
            DrumKind::Riser => "Riser",
            DrumKind::Drop => "Drop",
            DrumKind::Zap => "Zap",
            DrumKind::Off => "— aus —",
        }
    }
    /// Standard-Hallanteil je Sound.
    pub fn default_reverb(self) -> f32 {
        match self {
            DrumKind::Rumble | DrumKind::Impact | DrumKind::Riser | DrumKind::Drop => 0.7,
            DrumKind::Clap | DrumKind::Snare | DrumKind::Crash => 0.3,
            _ => 0.1,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Pad {
    pub kind: DrumKind,
    /// Halbtöne -24..+24
    pub tune: f32,
    /// 0..1, 0.5 = normal
    pub decay: f32,
    pub level: f32,
    pub reverb: f32,
    pub delay: f32,
}

impl Pad {
    pub fn new(kind: DrumKind) -> Self {
        Pad { kind, tune: 0.0, decay: 0.5, level: 0.8, reverb: kind.default_reverb(), delay: 0.0 }
    }
}

// ---------------------------------------------------------------- Song-Spuren (MIDImix)

pub const NUM_DECKS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Fx {
    Filter,
    Hall,
    Echo,
    Bass,
    Mitten,
    Hoehen,
}

impl Fx {
    pub const ALL: [Fx; 6] = [Fx::Hall, Fx::Echo, Fx::Filter, Fx::Bass, Fx::Mitten, Fx::Hoehen];
    pub fn name(self) -> &'static str {
        match self {
            Fx::Filter => "Filter",
            Fx::Hall => "Hall",
            Fx::Echo => "Echo",
            Fx::Bass => "Bässe",
            Fx::Mitten => "Mitten",
            Fx::Hoehen => "Höhen",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Fx::Filter => "Mitte = aus · links = dumpf · rechts = dünn",
            Fx::Hall => "links = trocken · rechts = großer Raum",
            Fx::Echo => "links = aus · rechts = viel Echo",
            Fx::Bass | Fx::Mitten | Fx::Hoehen => "Mitte = normal · links = weg · rechts = mehr",
        }
    }
    /// Neutralstellung
    pub fn neutral(self) -> f32 {
        match self {
            Fx::Hall | Fx::Echo => 0.0,
            _ => 0.5,
        }
    }
    pub fn display(self, v: f32) -> String {
        match self {
            Fx::Filter => {
                if (v - 0.5).abs() < 0.03 { "aus".into() } else if v < 0.5 { format!("dumpf {:.0}%", (0.5 - v) * 200.0) } else { format!("dünn {:.0}%", (v - 0.5) * 200.0) }
            }
            Fx::Hall | Fx::Echo => format!("{:.0}%", v * 100.0),
            _ => {
                let g = eq_gain(v);
                if g < 0.01 { "weg".into() } else { format!("{:+.0} dB", 20.0 * g.log10()) }
            }
        }
    }
}

/// EQ-Knob 0..1 → Verstärkung (0 = weg, 0.5 = 1, 1 = +6 dB)
pub fn eq_gain(v: f32) -> f32 {
    if v < 0.5 { (v / 0.5).powi(2) } else { 1.0 + (v - 0.5) * 2.0 }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Deck {
    pub path: Option<String>,
    pub vol: f32,
    pub mute: bool,
    #[serde(default)]
    pub looped: bool,
    pub fx: [Fx; 3],
    pub knob: [f32; 3],
}

impl Default for Deck {
    fn default() -> Self {
        let fx = [Fx::Hall, Fx::Echo, Fx::Filter];
        Deck { path: None, vol: 0.8, mute: false, looped: false, fx, knob: fx.map(|f| f.neutral()) }
    }
}

/// Ereignisse vom Akai MIDImix (Werkseinstellung).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MixEv {
    Knob { strip: usize, row: usize, val: f32 },
    Fader { strip: usize, val: f32 },
    Master(f32),
    Mute(usize),
    Rec(usize),
    BankLeft,
    BankRight,
    Solo,
}

const MM_KNOB_BASE: [u8; 8] = [16, 20, 24, 28, 46, 50, 54, 58];

pub fn midimix_cc(cc: u8, val: u8) -> Option<MixEv> {
    let v = val as f32 / 127.0;
    if cc == 62 {
        return Some(MixEv::Master(v));
    }
    for (s, &b) in MM_KNOB_BASE.iter().enumerate() {
        if (b..b + 3).contains(&cc) {
            return Some(MixEv::Knob { strip: s, row: (cc - b) as usize, val: v });
        }
        if cc == b + 3 {
            return Some(MixEv::Fader { strip: s, val: v });
        }
    }
    None
}

pub fn midimix_note(note: u8) -> Option<MixEv> {
    match note {
        25 => Some(MixEv::BankLeft),
        26 => Some(MixEv::BankRight),
        27 => Some(MixEv::Solo),
        1..=24 => {
            let s = ((note - 1) / 3) as usize;
            match (note - 1) % 3 {
                0 => Some(MixEv::Mute(s)),
                2 => Some(MixEv::Rec(s)),
                _ => None, // Solo-Funktion (mit gedrücktem SOLO)
            }
        }
        _ => None,
    }
}

/// LED-Noten am MIDImix
pub fn midimix_mute_led(s: usize) -> u8 {
    1 + 3 * s as u8
}
pub fn midimix_rec_led(s: usize) -> u8 {
    3 + 3 * s as u8
}

// ---------------------------------------------------------------- Config

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Config {
    pub sounds: Vec<Sound>,
    /// Taste (MIDI-Note) → Sound-Index (oder -1 = stumm)
    pub keymap: Vec<i8>,
    pub pads: Vec<Pad>,
    /// Knob K1..K8 → Parameter-Index
    pub knobs: Vec<usize>,
    pub master: f32,
    #[serde(default)]
    pub user_presets: Vec<Sound>,
    /// Welche MIDI-Note jedes Pad sendet (eingelernt)
    #[serde(default = "default_pad_notes")]
    pub pad_notes: Vec<u8>,
    #[serde(default = "default_pad_channel")]
    pub pad_channel: u8,
    /// 0 = alte Ansicht (Reihen vertauscht), 1 = wie am Gerät
    #[serde(default)]
    pub pad_layout: u8,
    #[serde(default)]
    pub decks: Vec<Deck>,
    #[serde(default = "default_song_dir")]
    pub song_dir: String,
    #[serde(default)]
    pub show_midimix: bool,
}

fn default_song_dir() -> String {
    format!("{}/Music", std::env::var("HOME").unwrap_or_default())
}

pub fn default_pad_notes() -> Vec<u8> {
    (0..NUM_PADS as u8).map(|i| PAD_BASE_NOTE + i).collect()
}
fn default_pad_channel() -> u8 {
    PAD_CHANNEL
}

impl Default for Config {
    fn default() -> Self {
        let fp = factory_presets();
        let get = |n: &str| fp.iter().find(|s| s.name == n).unwrap().clone();
        let mut sounds = vec![get("Rumble Bass"), get("Dark Pad")];
        while sounds.len() < NUM_SOUNDS {
            sounds.push(Sound::init("Init"));
        }
        let keymap = (0..128).map(|n| if n < 60 { 0 } else { 1 }).collect();
        use DrumKind::*;
        let kinds = [
            Kick, Snare, Clap, HatClosed, HatOpen, Rim, Tom, Shaker,
            Rumble, Impact, Riser, Drop, Zap, Crash, Kick, Tom,
        ];
        let mut pads: Vec<Pad> = kinds.iter().map(|&k| Pad::new(k)).collect();
        pads[14].tune = -5.0;
        pads[15].tune = 5.0;
        Config {
            sounds,
            keymap,
            pads,
            knobs: vec![CUTOFF, RESO, ENV_AMT, ATTACK, RELEASE, DETUNE, DELAY, REVERB],
            master: 0.75,
            user_presets: vec![],
            pad_notes: default_pad_notes(),
            pad_channel: PAD_CHANNEL,
            pad_layout: 1,
            decks: vec![Deck::default(); NUM_DECKS],
            song_dir: default_song_dir(),
            show_midimix: false,
        }
    }
}

impl Config {
    pub fn fix(&mut self) {
        let d = Config::default();
        self.sounds.truncate(NUM_SOUNDS);
        while self.sounds.len() < NUM_SOUNDS {
            self.sounds.push(Sound::init("Init"));
        }
        for s in &mut self.sounds {
            s.fix();
        }
        for s in &mut self.user_presets {
            s.fix();
        }
        if self.keymap.len() != 128 {
            self.keymap = d.keymap;
        }
        for k in &mut self.keymap {
            if *k >= NUM_SOUNDS as i8 {
                *k = -1;
            }
        }
        if self.pads.len() != NUM_PADS {
            self.pads = d.pads;
        }
        if self.pad_notes.len() != NUM_PADS {
            self.pad_notes = default_pad_notes();
        }
        if self.pad_layout == 0 {
            // Einmalige Umstellung: Pads wurden in der vertauschten Ansicht eingelernt.
            if self.pad_notes[3] == 38 && self.pad_notes[1] == 38 && !self.pad_notes.contains(&44) {
                self.pad_notes[3] = 44;
            }
            if self.pad_notes != default_pad_notes() {
                for b in [0usize, 8] {
                    for j in 0..4 {
                        self.pad_notes.swap(b + j, b + j + 4);
                        self.pads.swap(b + j, b + j + 4);
                    }
                }
            }
            self.pad_layout = 1;
        }
        self.pad_channel &= 0x0F;
        self.decks.resize(NUM_DECKS, Deck::default());
        if self.knobs.len() != NUM_KNOBS {
            self.knobs = d.knobs;
        }
        for k in &mut self.knobs {
            if *k >= NP {
                *k = CUTOFF;
            }
        }
    }

    pub fn path() -> std::path::PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        std::path::PathBuf::from(home).join(".config/cinesynth/config.toml")
    }

    pub fn load() -> Self {
        let mut c = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| toml::from_str::<Config>(&s).ok())
            .unwrap_or_default();
        c.fix();
        c
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = toml::to_string_pretty(self) {
            let tmp = p.with_extension("toml.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        }
    }

    /// MIDImix-Regler anwenden (Fader, Knobs, Mute, Master). Transport macht die Engine.
    pub fn apply_mix(&mut self, e: MixEv) {
        match e {
            MixEv::Knob { strip, row, val } => self.decks[strip].knob[row] = val,
            MixEv::Fader { strip, val } => self.decks[strip].vol = val,
            MixEv::Master(v) => self.master = v,
            MixEv::Mute(s) => self.decks[s].mute = !self.decks[s].mute,
            _ => {}
        }
    }

    /// Alle Pads, die diese Note senden.
    pub fn pads_for(&self, ch: u8, note: u8) -> impl Iterator<Item = usize> + '_ {
        let ok = ch == self.pad_channel;
        self.pad_notes.iter().enumerate().filter(move |(_, n)| ok && **n == note).map(|(i, _)| i)
    }
    pub fn is_pad(&self, ch: u8, note: u8) -> bool {
        ch == self.pad_channel && self.pad_notes.contains(&note)
    }

    /// Welcher Sound wird gerade von Knob-CC verändert? (Fokus)
    pub fn apply_knob(&mut self, focus: usize, knob: usize, val: u8) {
        if let (Some(&p), Some(s)) = (self.knobs.get(knob), self.sounds.get_mut(focus)) {
            s.params[p] = val as f32 / 127.0;
        }
    }

    /// Weist einem Tastenbereich einen Sound (Kopie eines Presets) zu.
    /// Gibt den verwendeten Sound-Slot zurück.
    pub fn assign_range(&mut self, lo: u8, hi: u8, preset: Option<&Sound>) -> Option<usize> {
        let (lo, hi) = (lo.min(hi) as usize, lo.max(hi) as usize);
        let Some(preset) = preset else {
            for k in lo..=hi {
                self.keymap[k] = -1;
            }
            return None;
        };
        // Wenn der ganze Bereich schon genau einen Sound hat, der nur dort liegt → ersetzen.
        let cur = self.keymap[lo];
        if cur >= 0 && (lo..=hi).all(|k| self.keymap[k] == cur) {
            let others = (0..128).any(|k| (k < lo || k > hi) && self.keymap[k] == cur);
            if !others {
                self.sounds[cur as usize] = preset.clone();
                return Some(cur as usize);
            }
        }
        // Sonst: Bereich frei machen, freien Slot suchen.
        for k in lo..=hi {
            self.keymap[k] = -1;
        }
        let used = |c: &Config, i: usize| c.keymap.iter().any(|&k| k == i as i8);
        let slot = (0..NUM_SOUNDS).find(|&i| !used(self, i)).unwrap_or_else(|| {
            // Kein Slot frei: den Sound mit den wenigsten Tasten opfern.
            (0..NUM_SOUNDS)
                .min_by_key(|&i| self.keymap.iter().filter(|&&k| k == i as i8).count())
                .unwrap()
        });
        for k in self.keymap.iter_mut() {
            if *k == slot as i8 {
                *k = -1;
            }
        }
        self.sounds[slot] = preset.clone();
        for k in lo..=hi {
            self.keymap[k] = slot as i8;
        }
        Some(slot)
    }
}

pub fn note_name(n: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[(n % 12) as usize], n as i32 / 12 - 1)
}

pub fn is_black(n: u8) -> bool {
    matches!(n % 12, 1 | 3 | 6 | 8 | 10)
}

#[cfg(test)]
mod tests {
    #[test]
    fn migrate_user_config() {
        let Ok(p) = std::env::var("CINESYNTH_TEST_CFG") else { return };
        let mut c: super::Config = toml::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        c.fix();
        println!("notes {:?}", c.pad_notes);
        println!("kinds {:?}", c.pads.iter().map(|p| p.kind.name()).collect::<Vec<_>>());
    }
}
