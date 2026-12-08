//! Datenmodell: Sounds (Synth-Patches), Pads (Drums/FX), Knob-Zuordnung, Config.
use crate::lang::{en, l};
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
            Group::Osc => l("KLANG-QUELLE", "SOUND SOURCE"),
            Group::Filter => l("HELL / DUNKEL", "BRIGHT / DARK"),
            Group::Amp => l("LAUTSTÄRKE-VERLAUF", "VOLUME SHAPE"),
            Group::Mod => l("BEWEGUNG", "MOVEMENT"),
            Group::Fx => l("RAUM & ECHO", "SPACE & ECHO"),
        }
    }
}

pub struct ParamInfo {
    /// Name in Alltagssprache (steht am Regler), Deutsch / Englisch
    pub name_de: &'static str,
    pub name_en: &'static str,
    /// Fachbegriff (steht in der Hilfe)
    pub tech: &'static str,
    /// Ein Satz: was passiert, wenn man dreht
    pub help_de: &'static str,
    pub help_en: &'static str,
    pub default: f32,
    pub group: Group,
}

impl ParamInfo {
    pub fn name(&self) -> &'static str {
        if en() { self.name_en } else { self.name_de }
    }
    pub fn help(&self) -> &'static str {
        if en() { self.help_en } else { self.help_de }
    }
}

const fn pi(n: (&'static str, &'static str), tech: &'static str, h: (&'static str, &'static str), default: f32, group: Group) -> ParamInfo {
    ParamInfo { name_de: n.0, name_en: n.1, tech, help_de: h.0, help_en: h.1, default, group }
}

pub const PARAMS: [ParamInfo; NP] = [
    pi(("2. Stimme", "2nd Voice"), "Osc 2 Mix", ("Mischt eine zweite Klangquelle dazu – der Sound wird voller.", "Mixes in a second sound source – the sound gets fuller."), 0.5, Group::Osc),
    pi(("2. Höhe", "2nd Pitch"), "Osc 2 Semitones", ("Wie hoch die 2. Stimme klingt. +12 = eine Oktave höher, +7 = Quinte (klingt mächtig).", "How high the 2nd voice sounds. +12 = one octave up, +7 = a fifth (sounds huge)."), 0.5, Group::Osc),
    pi(("Schwebung", "Shimmer"), "Detune", ("Verstimmt zwei Stimmen leicht gegeneinander – klingt breiter und lebendiger.", "Slightly detunes two voices against each other – sounds wider and more alive."), 0.3, Group::Osc),
    pi(("Tiefe", "Depth"), "Sub Oscillator", ("Fügt einen Ton eine Oktave tiefer dazu – mehr Bass, mehr Druck.", "Adds a tone one octave lower – more bass, more punch."), 0.0, Group::Osc),
    pi(("Rauschen", "Noise"), "Noise", ("Mischt Rauschen dazu – wie Wind oder Luft im Klang.", "Mixes in noise – like wind or air in the sound."), 0.0, Group::Osc),
    pi(("Breite", "Width"), "Stereo Width", ("Links = Mitte (mono), rechts = breit über beide Lautsprecher.", "Left = centre (mono), right = wide across both speakers."), 0.5, Group::Osc),
    pi(("Helligkeit", "Brightness"), "Cutoff (Filter)", ("Der wichtigste Regler: links = dumpf und dunkel, rechts = hell und scharf.", "The most important knob: left = muffled and dark, right = bright and sharp."), 0.6, Group::Filter),
    pi(("Schärfe", "Edge"), "Resonance", ("Betont die Kante der Helligkeit – viel davon pfeift und quietscht (Acid-Sound).", "Emphasises the edge of the brightness – a lot of it whistles and squeaks (acid sound)."), 0.2, Group::Filter),
    pi(("Dreck", "Dirt"), "Drive / Distortion", ("Macht den Klang rauer und dreckiger.", "Makes the sound rougher and dirtier."), 0.1, Group::Filter),
    pi(("Wah", "Wah"), "Filter Envelope Amount", ("Wie stark der Klang beim Anschlag hell aufgeht und wieder dunkler wird.", "How much the sound opens up bright when you hit a key, then gets darker again."), 0.6, Group::Filter),
    pi(("Wah-Start", "Wah Start"), "Filter Attack", ("Wie langsam das Wah aufgeht. Rechts = langsames Aufblühen.", "How slowly the wah opens. Right = slow bloom."), 0.0, Group::Filter),
    pi(("Wah-Länge", "Wah Length"), "Filter Decay", ("Wie lange das Wah dauert. Links = kurzer „Plopp“, rechts = langes Schließen.", "How long the wah lasts. Left = short \"plop\", right = long close."), 0.4, Group::Filter),
    pi(("Einblenden", "Fade In"), "Attack", ("Wie schnell der Ton da ist. Links = sofort, rechts = langsam anschwellen (Flächen).", "How fast the tone arrives. Left = instantly, right = slow swell (pads)."), 0.05, Group::Amp),
    pi(("Abklingen", "Fade Down"), "Decay", ("Wie schnell der Ton nach dem Anschlag leiser wird.", "How fast the tone gets quieter after you hit the key."), 0.45, Group::Amp),
    pi(("Halten", "Hold"), "Sustain", ("Wie laut der Ton bleibt, solange du die Taste hältst. Links = Ton verklingt von selbst.", "How loud the tone stays while you hold the key. Left = tone fades on its own."), 0.7, Group::Amp),
    pi(("Ausklingen", "Fade Out"), "Release", ("Wie lange der Ton nach dem Loslassen nachklingt.", "How long the tone rings on after you let go."), 0.4, Group::Amp),
    pi(("Wabbel-Tempo", "Wobble Speed"), "LFO Rate", ("Wie schnell sich „Wabbeln“ und „Vibrato“ bewegen.", "How fast \"Wobble\" and \"Vibrato\" move."), 0.4, Group::Mod),
    pi(("Wabbeln", "Wobble"), "LFO → Filter", ("Lässt die Helligkeit von selbst auf und ab gehen – der Klang atmet.", "Makes the brightness go up and down by itself – the sound breathes."), 0.0, Group::Mod),
    pi(("Vibrato", "Vibrato"), "LFO → Pitch", ("Lässt den Ton leicht zittern, wie bei einer Geige.", "Makes the tone tremble slightly, like a violin."), 0.0, Group::Mod),
    pi(("Gleiten", "Glide"), "Glide / Portamento", ("Bei Mono: der Ton rutscht von einer Taste zur nächsten.", "In mono: the tone slides from one key to the next."), 0.0, Group::Mod),
    pi(("Echo", "Echo"), "Delay", ("Wiederholt den Ton im Takt – tock … tock … tock.", "Repeats the tone in time – tock … tock … tock."), 0.15, Group::Fx),
    pi(("Hall", "Reverb"), "Reverb", ("Stellt den Klang in einen großen Raum – filmisch und weit.", "Puts the sound in a big room – cinematic and wide."), 0.25, Group::Fx),
    pi(("Lautstärke", "Volume"), "Volume", ("Wie laut dieser Sound im Vergleich zu den anderen ist.", "How loud this sound is compared to the others."), 0.7, Group::Fx),
];

/// Lautstärke-Regler 0..1 → Verstärkung, wie ein Mischpult-Fader (Audio-Kurve x³):
/// 0 = aus, 0.25 ≈ −30 dB, 0.5 ≈ −12 dB, 0.79 = 0 dB, 1 = +6 dB.
/// Gleichmäßig über den ganzen Weg, statt dass alles im unteren Bereich passiert.
pub fn vol_gain(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    2.0 * x * x * x
}

/// Anzeige eines Lautstärke-Reglers in dB (für Tooltips)
pub fn vol_db_text(x: f32) -> String {
    let g = vol_gain(x);
    if g < 1e-4 { "−∞ dB".into() } else { format!("{:+.1} dB", 20.0 * g.log10()) }
}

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
        VOLUME => vol_db_text(v),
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
            Wave::Saw => l("Säge", "Saw"),
            Wave::Square => l("Rechteck", "Square"),
            Wave::Triangle => l("Dreieck", "Triangle"),
            Wave::Sine => l("Sinus", "Sine"),
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Wave::Saw => l("Säge: hell, scharf, voll – gut für Bässe und Flächen", "Saw: bright, sharp, full – good for basses and pads"),
            Wave::Square => l("Rechteck: hohl, wie ein alter Videospiel-Sound", "Square: hollow, like an old video game sound"),
            Wave::Triangle => l("Dreieck: sanft, wie eine Flöte", "Triangle: soft, like a flute"),
            Wave::Sine => l("Sinus: ganz rund und weich – reiner Ton, toller Sub-Bass", "Sine: completely round and soft – pure tone, great sub bass"),
        }
    }
}

/// Kurze Beschreibung der Werks-Sounds (für Einsteiger).
pub fn preset_hint(name: &str) -> &'static str {
    match name {
        "Dark Pad" => l("Weiche, dunkle Fläche. Tasten lange halten – ideal für Akkorde.", "Soft, dark pad. Hold the keys long – ideal for chords."),
        "Rumble Bass" => l("Tiefer, brummender Bass. Mit der linken Hand einzelne Töne spielen.", "Deep, rumbling bass. Play single notes with your left hand."),
        "Acid Bass" => l("Quietschender Techno-Bass. Kurze Töne spielen und an „Helligkeit“ drehen!", "Squelchy techno bass. Play short notes and turn \"Brightness\"!"),
        "Sub Bass" => l("Ganz tiefer, runder Bass – spürt man mehr, als man hört.", "Very deep, round bass – you feel it more than you hear it."),
        "Pluck Arp" => l("Kurzer „Zupf“-Klang mit Echo. Schnelle Töne nacheinander klingen super.", "Short plucked sound with echo. Fast notes one after another sound great."),
        "Glass Lead" => l("Klarer, glasiger Melodie-Sound. Für die rechte Hand.", "Clear, glassy melody sound. For your right hand."),
        "Strings" => l("Streicher wie im Film. Langsam spielen, Töne halten.", "Strings like in a film. Play slowly, hold the notes."),
        "Drone" => l("Dunkler Dauerton, der sich bewegt. Eine Taste halten reicht.", "Dark, moving drone. Holding one key is enough."),
        "Init" => l("Leerer Grund-Sound zum Selberbauen.", "Blank basic sound to build your own."),
        _ => l("Dein eigener Sound.", "Your own sound."),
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
    /// Hardtekk-Kick: stark verzerrt, langer Bass-Schwanz
    TekkKick,
    Off,
}

impl DrumKind {
    pub const ALL: [DrumKind; 16] = [
        DrumKind::Kick, DrumKind::Rumble, DrumKind::Snare, DrumKind::Clap,
        DrumKind::HatClosed, DrumKind::HatOpen, DrumKind::Crash, DrumKind::Tom,
        DrumKind::Rim, DrumKind::Shaker, DrumKind::Impact, DrumKind::Riser,
        DrumKind::Drop, DrumKind::Zap, DrumKind::TekkKick, DrumKind::Off,
    ];
    pub fn name(self) -> &'static str {
        match self {
            DrumKind::Kick => "Kick",
            DrumKind::Rumble => "Rumble",
            DrumKind::Snare => "Snare",
            DrumKind::Clap => "Clap",
            DrumKind::HatClosed => l("Hat zu", "Hat closed"),
            DrumKind::HatOpen => l("Hat offen", "Hat open"),
            DrumKind::Crash => "Crash",
            DrumKind::Tom => "Tom",
            DrumKind::Rim => "Rim",
            DrumKind::Shaker => "Shaker",
            DrumKind::Impact => "Impact",
            DrumKind::Riser => "Riser",
            DrumKind::Drop => "Drop",
            DrumKind::Zap => "Zap",
            DrumKind::TekkKick => "Tekk Kick",
            DrumKind::Off => l("— aus —", "— off —"),
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            DrumKind::Kick => l("Der tiefe „Bumm“ – bei Techno auf jeden Schlag", "The deep \"boom\" – on every beat in techno"),
            DrumKind::Rumble => l("Tiefes Grollen mit viel Hall – filmisch", "Deep rumble with lots of reverb – cinematic"),
            DrumKind::Snare => l("Der „Tschak“ – meist auf Schlag 2 und 4", "The \"crack\" – usually on beats 2 and 4"),
            DrumKind::Clap => l("Klatschen – wie die Snare, nur heller", "Clapping – like the snare, only brighter"),
            DrumKind::HatClosed => l("Kurzes „Ts“ – hält den Rhythmus am Laufen", "Short \"ts\" – keeps the rhythm going"),
            DrumKind::HatOpen => l("Langes „Tssss“ – klassisch zwischen den Kicks", "Long \"tssss\" – classic between the kicks"),
            DrumKind::Crash => l("Becken – für einen großen Moment", "Cymbal – for a big moment"),
            DrumKind::Tom => l("Trommel – für Übergänge und Wirbel", "Drum – for transitions and rolls"),
            DrumKind::Rim => l("Heller „Klock“ – Holz-Klang", "Bright \"clock\" – wooden sound"),
            DrumKind::Shaker => l("Rassel – leise und schnell spielen", "Shaker – play quiet and fast"),
            DrumKind::Impact => l("Riesiger Film-Schlag mit tiefem Abfall", "Huge film hit with a deep drop"),
            DrumKind::Riser => l("Rauschen, das ansteigt – kündigt etwas an", "Rising noise – announces something"),
            DrumKind::Drop => l("Rauschen, das abfällt – nach dem großen Moment", "Falling noise – after the big moment"),
            DrumKind::Zap => l("Laser-„Piu“", "Laser \"pew\""),
            DrumKind::TekkKick => l("Harte, verzerrte Hardtekk-Kick – der Bass knallt", "Hard, distorted hardtekk kick – the bass slams"),
            DrumKind::Off => l("Pad stumm", "Pad muted"),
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
    /// Härte (Verzerrung) 0..1, 0 = sauber
    #[serde(default)]
    pub drive: f32,
}

impl Pad {
    pub fn new(kind: DrumKind) -> Self {
        Pad { kind, tune: 0.0, decay: 0.5, level: 0.8, reverb: kind.default_reverb(), delay: 0.0, drive: 0.0 }
    }
}

// ---------------------------------------------------------------- Beat (eingebauter Rhythmus)

/// Standard-Tempo; einstellbar zwischen BPM_MIN und BPM_MAX (Beat, Echo und MIDI-Datei)
pub const DEFAULT_BPM: f32 = 122.0;
pub const BPM_MIN: f32 = 60.0;
pub const BPM_MAX: f32 = 180.0;
pub const BEAT_STEPS: usize = 16;

/// Längstes Muster: 4 Takte à 16 Sechzehntel. Jede Spur ist 16, 32 oder 64 Schritte lang
/// und wiederholt sich darin (eine 16er-Spur läuft also 4× pro Durchgang).
pub const BEAT_LOOP: usize = 64;

/// Eine Spur eines Beats: welcher Drum-Sound, wie lang/hoch, und das Muster.
/// `x` = laut, `o` = mittel, `g` = leise („Ghost“), `.` = Pause.
pub struct BeatTrack {
    pub kind: DrumKind,
    /// wie `Pad::decay` (0.5 = normal)
    pub decay: f32,
    /// Halbtöne
    pub tune: f32,
    pub pat: &'static str,
}

const fn tr(kind: DrumKind, decay: f32, tune: f32, pat: &'static str) -> BeatTrack {
    BeatTrack { kind, decay, tune, pat }
}

/// Anschlagstärke eines Muster-Zeichens
pub fn beat_vel(c: u8) -> Option<f32> {
    match c {
        b'x' => Some(1.0),
        b'o' => Some(0.6),
        b'g' => Some(0.3),
        _ => None,
    }
}

pub struct BeatStyle {
    /// (Deutsch, Englisch)
    pub names: (&'static str, &'static str),
    pub hints: (&'static str, &'static str),
    pub tracks: &'static [BeatTrack],
}

impl BeatStyle {
    pub fn name(&self) -> &'static str {
        if en() { self.names.1 } else { self.names.0 }
    }
    pub fn hint(&self) -> &'static str {
        if en() { self.hints.1 } else { self.hints.0 }
    }
    /// Wie viele Takte ein Durchgang hat (1, 2 oder 4)
    pub fn bars(&self) -> usize {
        self.tracks.iter().map(|t| t.pat.len()).max().unwrap_or(16) / 16
    }
}

pub const BEAT_STYLES: &[BeatStyle] = &[
    BeatStyle {
        names: ("Deep Techno", "Deep Techno"),
        hints: ("Tief, warm und gleichmäßig – rollendes Rumble zwischen den Kicks. Schön bei 120–126 BPM.", "Deep, warm and steady – rolling rumble between the kicks. Nice at 120–126 BPM."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x...x...x...x..."),
            tr(DrumKind::Rumble, 0.15, 0.0, "..o...o...o...o."),
            tr(DrumKind::Shaker, 0.50, 0.0, ".g.g.g.g.g.g.g.g"),
            tr(DrumKind::HatOpen, 0.30, 0.0, "..g...g...g...g."),
            tr(DrumKind::Rim, 0.50, 0.0, "...o......o....."),
            tr(DrumKind::Clap, 0.60, 0.0, "............o..."),
        ],
    },
    BeatStyle {
        names: ("Rolling", "Rolling"),
        hints: ("Das Rumble rollt nach jedem Kick zweimal nach – treibt und drückt. 124–130 BPM.", "The rumble rolls twice after every kick – drives and pushes. 124–130 BPM."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x...x...x...x..."),
            tr(DrumKind::Rumble, 0.05, 0.0, ".og..og..og..og."),
            tr(DrumKind::HatClosed, 0.50, 0.0, "..o...o...o...o."),
            tr(DrumKind::Clap, 0.50, 0.0, "....o.......o..."),
        ],
    },
    BeatStyle {
        names: ("Cinematic", "Cinematic"),
        hints: ("4 Takte: großer Film-Schlag am Anfang, Riser baut Spannung auf, Tom-Wirbel am Ende. 118–124 BPM.", "4 bars: big film hit at the start, riser builds tension, tom roll at the end. 118–124 BPM."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, concat!("x...x...x...x...", "x...x...x...x...", "x...x...x...x...", "x...x...x.......")),
            tr(DrumKind::Rumble, 0.15, 0.0, "..o...o...o...o."),
            tr(DrumKind::HatOpen, 0.35, 0.0, "..o...o...o...o."),
            tr(DrumKind::Clap, 0.50, 0.0, "....o.......o..."),
            tr(DrumKind::Impact, 0.50, 0.0, concat!("o...............", "................", "................", "................")),
            tr(DrumKind::Crash, 0.50, 0.0, concat!("g...............", "................", "................", "................")),
            tr(DrumKind::Riser, 0.50, 0.0, concat!("................", "................", "........o.......", "................")),
            tr(DrumKind::Tom, 0.40, -3.0, concat!("................", "................", "................", "............o.oo")),
        ],
    },
    BeatStyle {
        names: ("Hypnotisch", "Hypnotic"),
        hints: ("4 Takte, die sich langsam verändern – man verliert sich darin. 122–128 BPM.", "4 bars that slowly change – you get lost in it. 122–128 BPM."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x...x...x...x..."),
            tr(DrumKind::Rumble, 0.10, 0.0, "..g...g...g...g."),
            tr(DrumKind::HatClosed, 0.50, 0.0, concat!("..o...o...o...o.", "..o...o...o...o.", "..o...o...o.o.o.", "..o.o.o...o.o.oo")),
            tr(DrumKind::Rim, 0.50, 0.0, concat!("...o......o.....", "...o......o..o..", "...o......o.....", "...o..o...o..o.o")),
            tr(DrumKind::Zap, 0.30, -12.0, concat!("................", "................", "................", "..............g.")),
        ],
    },
    BeatStyle {
        names: ("Trailer", "Trailer"),
        hints: ("Halbes Tempo, riesige Schläge wie im Kino-Trailer. Klingt mächtig bei 100–120 BPM.", "Half tempo, huge hits like a movie trailer. Sounds mighty at 100–120 BPM."),
        tracks: &[
            tr(DrumKind::Kick, 0.60, 0.0, "x.........x....."),
            tr(DrumKind::Rumble, 0.60, 0.0, "x..............."),
            tr(DrumKind::Snare, 0.70, -3.0, "........x......."),
            tr(DrumKind::HatClosed, 0.50, 0.0, "..g...g...g...g."),
            tr(DrumKind::Impact, 0.50, 0.0, concat!("x...............", "................", "................", "................")),
            tr(DrumKind::Crash, 0.50, 0.0, concat!("o...............", "................", "................", "................")),
            tr(DrumKind::Riser, 0.50, 0.0, concat!("................", "................", "........o.......", "................")),
            tr(DrumKind::Tom, 0.50, -5.0, concat!("................", "................", "................", "........o.o.oooo")),
        ],
    },
    BeatStyle {
        names: ("Dunkler Puls", "Dark Pulse"),
        hints: ("Langsam und düster: nur ein schwerer Puls und leise Hats. Gut für ruhige Stellen.", "Slow and gloomy: just a heavy pulse and quiet hats. Good for calm parts."),
        tracks: &[
            tr(DrumKind::Kick, 0.60, 0.0, "x.......x......."),
            tr(DrumKind::Rumble, 0.40, -3.0, "x.......x......."),
            tr(DrumKind::HatClosed, 0.50, 0.0, "g.g.g.g.g.g.g.g."),
            tr(DrumKind::Rim, 0.50, 0.0, "...........o...."),
        ],
    },
    BeatStyle {
        names: ("Breakdown", "Breakdown"),
        hints: ("Ohne Kick – baut 4 Takte Spannung auf. Danach auf einen Beat mit Kick umschalten = Drop!", "No kick – builds 4 bars of tension. Then switch to a beat with a kick = drop!"),
        tracks: &[
            tr(DrumKind::Rumble, 0.90, -5.0, concat!("o...............", "................")),
            tr(DrumKind::Shaker, 0.50, 0.0, "g.g.g.g.g.g.g.g."),
            tr(DrumKind::Riser, 0.50, 0.0, concat!("................", "................", "........o.......", "................")),
            tr(DrumKind::Snare, 0.40, 0.0, concat!("................", "................", "........g...g...", "g...g...o.o.oxxx")),
        ],
    },
    BeatStyle {
        names: ("Techno", "Techno"),
        hints: ("Gerader 4/4-Beat: Bumm-Tss-Bumm-Tss. Passt zu allem.", "Straight 4/4 beat: boom-tss-boom-tss. Fits everything."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x...x...x...x..."),
            tr(DrumKind::HatOpen, 0.50, 0.0, "..o...o...o...o."),
            tr(DrumKind::Clap, 0.50, 0.0, "....x.......x..."),
            tr(DrumKind::Shaker, 0.50, 0.0, ".o.o.o.o.o.o.o.o"),
        ],
    },
    BeatStyle {
        names: ("Minimal", "Minimal"),
        hints: ("Wenig Elemente, viel Platz für deine Sounds.", "Few elements, lots of room for your sounds."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x...x...x...x..."),
            tr(DrumKind::Rim, 0.50, 0.0, "...o..o....o..o."),
            tr(DrumKind::HatClosed, 0.50, 0.0, "..o...o...o...o."),
        ],
    },
    BeatStyle {
        names: ("Breakbeat", "Breakbeat"),
        hints: ("Holpriger, wilder Rhythmus – nicht immer auf dem Schlag.", "Bumpy, wild rhythm – not always on the beat."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x.x.......x....."),
            tr(DrumKind::Snare, 0.50, 0.0, "....x..o.o..x..o"),
            tr(DrumKind::HatClosed, 0.50, 0.0, "o.o.o.o.o.o.o.o."),
        ],
    },
    BeatStyle {
        names: ("Nur Kick", "Kick Only"),
        hints: ("Nur der Grundschlag – du machst den Rest auf den Pads.", "Just the basic beat – you do the rest on the pads."),
        tracks: &[
            tr(DrumKind::Kick, 0.50, 0.0, "x...x...x...x..."),
        ],
    },
    // Am Ende angehängt, damit gespeicherte Stil-Nummern (beat.style, beat_keys) gleich bleiben.
    BeatStyle {
        names: ("Tekk", "Tekk"),
        hints: ("Hardtekk: schnelle, harte Kick mit Bumm-Schwanz, Bass und offene Hats dazwischen, Snare-Wirbel und Kick-Roll vor jedem 4. Takt. Tempo hoch auf 150–165 BPM!", "Hardtekk: fast, hard kick with a booming tail, bass and open hats in between, snare roll and kick roll before every 4th bar. Turn the tempo up to 150–165 BPM!"),
        tracks: &[
            // Kick aus drei Schichten: Kick + kurzes verzerrtes Rumble (Bumm) + Zap-Klick (Biss)
            tr(DrumKind::Kick, 0.45, 1.0, concat!("x...x...x...x...", "x...x...x...x...", "x...x...x...x...", "x...x...x...x.xx")),
            tr(DrumKind::Rumble, 0.05, 2.0, concat!("g...g...g...g...", "g...g...g...g...", "g...g...g...g...", "g...g...g...g.gg")),
            tr(DrumKind::Zap, 0.0, 12.0, concat!("g...g...g...g...", "g...g...g...g...", "g...g...g...g...", "g...g...g...g.gg")),
            // Bass auf dem Offbeat
            tr(DrumKind::Rumble, 0.0, 7.0, concat!("..o...o...o...o.", "..o...o...o...o.", "..o...o...o...o.", "..o...o...o.....")),
            tr(DrumKind::HatOpen, 0.20, 0.0, "..x...x...x...x."),
            tr(DrumKind::HatClosed, 0.50, 0.0, ".g.g.g.g.g.g.g.g"),
            tr(DrumKind::Clap, 0.30, 0.0, "....x.......x..."),
            tr(DrumKind::Snare, 0.30, 2.0, concat!("................", "................", "................", "........o.o.oooo")),
            tr(DrumKind::Crash, 0.50, 0.0, concat!("o...............", "................", "................", "................")),
            tr(DrumKind::Riser, 0.50, 0.0, concat!("................", "................", "o...............", "................")),
        ],
    },
    BeatStyle {
        names: ("Tekk 2", "Tekk 2"),
        hints: ("Harter Hardtekk: verzerrte Tekk-Kick, deren Bass bis zum nächsten Schlag durchknallt, Offbeat-Bass, Snare + Clap auf 2 und 4, Wirbel und Pause vor dem Drop. Tempo auf 170–180 BPM!", "Hard hardtekk: distorted tekk kick whose bass slams right up to the next hit, offbeat bass, snare + clap on 2 and 4, roll and a gap before the drop. Tempo to 170–180 BPM!"),
        tracks: &[
            // Takt 4: letzter Schlag Pause, dann knallt die 1 wieder rein
            tr(DrumKind::TekkKick, 0.55, 0.0, concat!("x...x...x...x...", "x...x...x...x...", "x...x...x...x...", "x...x...x.......")),
            tr(DrumKind::Rumble, 0.0, 12.0, concat!("..o...o...o...o.", "..o...o...o...o.", "..o...o...o...o.", "..o...o.........")),
            tr(DrumKind::HatOpen, 0.15, 2.0, "..x...x...x...x."),
            tr(DrumKind::HatClosed, 0.40, 0.0, "gogggogggogggogg"),
            tr(DrumKind::Clap, 0.25, 0.0, "....x.......x..."),
            tr(DrumKind::Snare, 0.25, 3.0, concat!("....o.......o...", "....o.......o...", "....o.......o...", "....o...oooooooo")),
            tr(DrumKind::Crash, 0.45, 0.0, concat!("x...............", "................", "................", "................")),
            tr(DrumKind::Riser, 0.40, 0.0, concat!("................", "................", "........o.......", "................")),
        ],
    },
];

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct BeatCfg {
    pub style: usize,
    pub vol: f32,
    #[serde(default = "default_bpm")]
    pub bpm: f32,
    /// Klang des Beats, alle 0..1, 0.5 = so wie der Stil gebaut ist (außer Härte: 0 = sauber)
    #[serde(default = "half")]
    pub bright: f32,
    #[serde(default)]
    pub drive: f32,
    #[serde(default = "half")]
    pub tune: f32,
    #[serde(default = "half")]
    pub length: f32,
    #[serde(default = "half")]
    pub reverb: f32,
}

fn default_bpm() -> f32 {
    DEFAULT_BPM
}
fn half() -> f32 {
    0.5
}

impl Default for BeatCfg {
    fn default() -> Self {
        BeatCfg { style: 0, vol: 0.8, bpm: DEFAULT_BPM, bright: 0.5, drive: 0.0, tune: 0.5, length: 0.5, reverb: 0.5 }
    }
}

impl BeatCfg {
    /// Tonhöhe in Halbtönen (−12..+12)
    pub fn tune_semis(&self) -> f32 {
        ((self.tune - 0.5) * 24.0).round()
    }
    /// Klang-Regler zurück auf die Grundstellung
    pub fn reset_sound(&mut self) {
        let d = BeatCfg::default();
        (self.bright, self.drive, self.tune, self.length, self.reverb) = (d.bright, d.drive, d.tune, d.length, d.reverb);
    }
    /// Hallanteil für einen Drum-Sound: 0 = trocken, 0.5 = Standard des Sounds, 1 = viel
    pub fn reverb_for(&self, base: f32) -> f32 {
        let x = self.reverb.clamp(0.0, 1.0);
        if x < 0.5 { base * x * 2.0 } else { base + (x - 0.5) * 2.0 * (0.8 - base).max(0.0) }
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
            Fx::Hall => l("Hall", "Reverb"),
            Fx::Echo => "Echo",
            Fx::Bass => l("Bässe", "Bass"),
            Fx::Mitten => l("Mitten", "Mids"),
            Fx::Hoehen => l("Höhen", "Highs"),
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Fx::Filter => l("Mitte = aus · links = dumpf · rechts = dünn", "centre = off · left = muffled · right = thin"),
            Fx::Hall => l("links = trocken · rechts = großer Raum", "left = dry · right = big room"),
            Fx::Echo => l("links = aus · rechts = viel Echo", "left = off · right = lots of echo"),
            Fx::Bass | Fx::Mitten | Fx::Hoehen => l("Mitte = normal · links = weg · rechts = mehr", "centre = normal · left = gone · right = more"),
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
                if (v - 0.5).abs() < 0.03 { l("aus", "off").into() } else if v < 0.5 { format!("{} {:.0}%", l("dumpf", "muffled"), (0.5 - v) * 200.0) } else { format!("{} {:.0}%", l("dünn", "thin"), (v - 0.5) * 200.0) }
            }
            Fx::Hall | Fx::Echo => format!("{:.0}%", v * 100.0),
            _ => {
                let g = eq_gain(v);
                if g < 0.01 { l("weg", "gone").into() } else { format!("{:+.0} dB", 20.0 * g.log10()) }
            }
        }
    }
}

/// EQ-Knob 0..1 → Verstärkung (0 = weg, 0.5 = 1, 1 = +6 dB)
pub fn eq_gain(v: f32) -> f32 {
    if v < 0.5 { (v / 0.5).powi(2) } else { 1.0 + (v - 0.5) * 2.0 }
}

/// Was auf einer MIDImix-Spur liegt: ein Lied von der Platte, ein Klang-Loop (nimmt den Ton auf)
/// oder ein Noten-Loop (merkt sich Tasten und Pads, im Raster sicht- und änderbar).
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum DeckKind {
    #[default]
    Song,
    /// Klang-Loop (Tonband)
    Loop,
    /// Noten-Loop
    Notes,
}
impl DeckKind {
    pub fn is_loop(self) -> bool {
        matches!(self, DeckKind::Loop | DeckKind::Notes)
    }
}

/// `LoopNote::sound` für Pad-Schläge (dann ist `key` die Pad-Nummer)
pub const NOTE_PAD: u8 = 255;

/// Eine Note in einem Noten-Loop. Zeiten in Sechzehnteln ab dem Loop-Anfang,
/// so folgt der Loop jedem Tempo.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct LoopNote {
    pub start: f32,
    pub len: f32,
    /// Taste am MPK (wie gespielt, ohne Oktave des Sounds) bzw. Pad-Nummer
    pub key: u8,
    /// Sound-Slot, `NOTE_PAD` = Pad
    pub sound: u8,
    pub vel: u8,
}
impl LoopNote {
    pub fn is_pad(&self) -> bool {
        self.sound == NOTE_PAD
    }
}

/// Noten aufs 1/16-Raster schieben, Längen auf ganze Sechzehntel (mind. eins).
pub fn quantize_notes(notes: &mut Vec<LoopNote>, steps: f32) {
    for n in notes.iter_mut() {
        n.start = n.start.round();
        if n.start >= steps {
            n.start = 0.0; // knapp vor der „1“ gespielt gehört an den Anfang
        }
        n.len = n.len.round().max(1.0);
    }
    // dabei entstandene Doppelte entfernen
    let mut seen: Vec<(i32, u8, u8)> = vec![];
    notes.retain(|n| {
        let k = (n.start as i32, n.key, n.sound);
        if seen.contains(&k) {
            false
        } else {
            seen.push(k);
            true
        }
    });
}

/// Erlaubte Loop-Längen in Takten (4/4)
pub const LOOP_BARS: [u8; 4] = [1, 2, 4, 8];
pub const DEFAULT_LOOP_BARS: u8 = 2;
fn default_loop_bars() -> u8 {
    DEFAULT_LOOP_BARS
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
    #[serde(default)]
    pub kind: DeckKind,
    /// Länge eines neuen Loops in Takten (1, 2, 4, 8)
    #[serde(default = "default_loop_bars")]
    pub loop_bars: u8,
    /// Inhalt eines Noten-Loops (wird mit gespeichert)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<LoopNote>,
}

impl Default for Deck {
    fn default() -> Self {
        let fx = [Fx::Hall, Fx::Echo, Fx::Filter];
        Deck { path: None, vol: 0.8, mute: false, looped: false, fx, knob: fx.map(|f| f.neutral()), kind: DeckKind::Song, loop_bars: DEFAULT_LOOP_BARS, notes: vec![] }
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
    /// SOLO losgelassen (falls das Gerät Note-Off sendet)
    SoloUp,
    /// MUTE-Taste bei gehaltenem SOLO (Note 2, 5, 8 …): Loop der Spur löschen
    SoloMute(usize),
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
                _ => Some(MixEv::SoloMute(s)), // MUTE bei gehaltenem SOLO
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
    /// eigener Looper-Bereich offen
    #[serde(default)]
    pub show_looper: bool,
    #[serde(default)]
    pub beat: BeatCfg,
    /// Taste → Beat: -1 = keiner, -2 = Beat stoppen, 0.. = Beat-Stil starten/wechseln
    #[serde(default = "default_beat_keys")]
    pub beat_keys: Vec<i8>,
    /// Sprache der Oberfläche: false = Deutsch, true = English (Standard)
    #[serde(default = "default_true")]
    pub english: bool,
}

pub const BEAT_KEY_STOP: i8 = -2;

fn default_true() -> bool {
    true
}

fn default_beat_keys() -> Vec<i8> {
    vec![-1; 128]
}

fn default_song_dir() -> String {
    crate::paths::music_dir().to_string_lossy().into_owned()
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
            show_looper: false,
            beat: BeatCfg::default(),
            beat_keys: default_beat_keys(),
            english: true,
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
        for dk in &mut self.decks {
            if !LOOP_BARS.contains(&dk.loop_bars) {
                dk.loop_bars = DEFAULT_LOOP_BARS;
            }
        }
        self.beat.style = self.beat.style.min(BEAT_STYLES.len() - 1);
        for v in [&mut self.beat.bright, &mut self.beat.drive, &mut self.beat.tune, &mut self.beat.length, &mut self.beat.reverb] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        }
        self.beat.vol = self.beat.vol.clamp(0.0, 1.0);
        if self.beat_keys.len() != 128 {
            self.beat_keys = default_beat_keys();
        }
        for b in &mut self.beat_keys {
            if *b < BEAT_KEY_STOP || *b >= BEAT_STYLES.len() as i8 {
                *b = -1;
            }
        }
        self.beat.bpm = if self.beat.bpm.is_finite() { self.beat.bpm.clamp(BPM_MIN, BPM_MAX).round() } else { DEFAULT_BPM };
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
        crate::paths::config_dir().join("config.toml")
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

    /// Liegt auf dieser Taste ein Beat (oder Beat-Stopp)?
    pub fn beat_key(&self, note: u8) -> Option<i8> {
        let b = *self.beat_keys.get(note as usize)?;
        (b != -1).then_some(b)
    }

    /// Beat-Taste gedrückt: Stil setzen und sagen, ob der Beat danach laufen soll.
    /// Gleiche Regel in Engine und GUI, damit beide Configs gleich bleiben.
    /// Läuft genau dieser Beat schon → stoppen. Sonst → wechseln bzw. starten.
    pub fn apply_beat_key(&mut self, b: i8, playing: bool) -> bool {
        if b < 0 {
            return false;
        }
        let s = (b as usize).min(BEAT_STYLES.len() - 1);
        if playing && self.beat.style == s {
            return false;
        }
        self.beat.style = s;
        true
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
    fn note_loop_is_saved() {
        use super::*;
        let mut c = Config::default();
        c.decks[2].kind = DeckKind::Notes;
        c.decks[2].notes = vec![
            LoopNote { start: 0.0, len: 2.0, key: 60, sound: 1, vel: 100 },
            LoopNote { start: 4.25, len: 1.0, key: 3, sound: NOTE_PAD, vel: 127 },
        ];
        let txt = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&txt).unwrap();
        assert_eq!(back.decks[2], c.decks[2]);
        assert!(back.decks[0].notes.is_empty());
        // alte Config ohne Noten lädt weiter
        assert!(!txt.contains("notes = []"), "leere Noten werden nicht geschrieben");
    }

    #[test]
    fn volume_taper_is_even() {
        use super::vol_gain;
        let db = |x: f32| 20.0 * vol_gain(x).log10();
        // gleich große Schritte am Regler ≈ ähnlich große Lautstärke-Schritte (oben nicht „tot“)
        let upper = db(1.0) - db(0.5);
        let lower = db(0.5) - db(0.25);
        println!("0.25 {:.1} dB · 0.5 {:.1} dB · 0.75 {:.1} dB · 1.0 {:.1} dB", db(0.25), db(0.5), db(0.75), db(1.0));
        assert!(upper > 15.0 && lower > 15.0, "oben {upper:.1} dB, unten {lower:.1} dB");
        assert_eq!(vol_gain(0.0), 0.0);
        // Standardstellungen bleiben etwa gleich laut wie vorher (≤ 1 dB Unterschied)
        let same = |new: f32, old: f32| (20.0 * (new / old).log10()).abs() < 1.0;
        assert!(same(vol_gain(0.8) * 0.94, 0.8 * 1.2), "Pad");
        assert!(same(vol_gain(0.7) * 1.4, (1.4f32 * 0.7).powi(2)), "Sound");
        assert!(same(vol_gain(0.8) * 0.56, 0.8 * 0.8 * 0.9), "Spur");
        assert!(same(vol_gain(0.75), 0.75 * 0.75 * 1.5), "Master");
    }

    #[test]
    fn migrate_user_config() {
        let Ok(p) = std::env::var("CINESYNTH_TEST_CFG") else { return };
        let mut c: super::Config = toml::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        c.fix();
        println!("notes {:?}", c.pad_notes);
        println!("kinds {:?}", c.pads.iter().map(|p| p.kind.name()).collect::<Vec<_>>());
    }
}
