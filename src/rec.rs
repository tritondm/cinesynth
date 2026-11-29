//! Rückwärts-Rekorder: hört immer mit (letzte Minuten im Ringpuffer),
//! „Behalten" speichert WAV (wie es klang) + MIDI (jede Note, für Renoise).
use crate::model::DrumKind;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Wie viele Minuten rückwärts gespeichert werden können.
pub const MINUTES: usize = 3;
/// Tempo für die MIDI-Datei (passend zum Delay)
pub const BPM: f64 = 122.0;
const PPQ: u16 = 480;

/// Ein aufgezeichnetes MIDI-Ereignis, Zeit in Audio-Frames (gleiche Uhr wie das WAV).
#[derive(Clone, Copy, Debug)]
pub struct RecEv {
    pub frame: u64,
    pub ch: u8,
    pub note: u8,
    pub vel: u8,
    pub on: bool,
}

/// Lock-freier Stereo-Ringpuffer, den der Audio-Thread beschreibt.
pub struct Recorder {
    buf: Vec<AtomicU32>,
    cap: usize,
    pub written: AtomicU64,
    pub sr: AtomicU32,
}

impl Recorder {
    pub fn new() -> Self {
        let cap = 48_000 * 60 * MINUTES;
        Recorder {
            buf: (0..cap * 2).map(|_| AtomicU32::new(0)).collect(),
            cap,
            written: AtomicU64::new(0),
            sr: AtomicU32::new(48_000),
        }
    }

    /// Nur vom Audio-Thread aufrufen.
    #[inline]
    pub fn push(&self, l: f32, r: f32) {
        let w = self.written.load(Ordering::Relaxed);
        let i = (w as usize % self.cap) * 2;
        self.buf[i].store(l.to_bits(), Ordering::Relaxed);
        self.buf[i + 1].store(r.to_bits(), Ordering::Relaxed);
        self.written.store(w + 1, Ordering::Release);
    }

    pub fn capacity_frames(&self) -> u64 {
        self.cap as u64
    }

    /// Kopie der letzten Frames: (Startframe, interleaved Samples)
    fn snapshot(&self) -> (u64, Vec<f32>) {
        let end = self.written.load(Ordering::Acquire);
        let n = end.min(self.cap as u64);
        let start = end - n;
        let mut out = Vec::with_capacity(n as usize * 2);
        for f in start..end {
            let i = (f as usize % self.cap) * 2;
            out.push(f32::from_bits(self.buf[i].load(Ordering::Relaxed)));
            out.push(f32::from_bits(self.buf[i + 1].load(Ordering::Relaxed)));
        }
        (start, out)
    }
}

/// General-MIDI-Drumnoten, damit die Pads in Renoise/anderswo sinnvoll ankommen.
pub fn gm_drum(k: DrumKind) -> u8 {
    match k {
        DrumKind::Kick => 36,
        DrumKind::Rumble => 35,
        DrumKind::Snare => 38,
        DrumKind::Clap => 39,
        DrumKind::HatClosed => 42,
        DrumKind::HatOpen => 46,
        DrumKind::Crash => 49,
        DrumKind::Tom => 45,
        DrumKind::Rim => 37,
        DrumKind::Shaker => 70,
        DrumKind::Impact => 57,
        DrumKind::Riser => 55,
        DrumKind::Drop => 52,
        DrumKind::Zap => 81,
        DrumKind::Off => 0,
    }
}

/// MIDI-Kanal für einen Synth-Sound (Kanal 10 = Drums wird übersprungen).
pub fn sound_channel(s: usize) -> u8 {
    if s < 9 { s as u8 } else { s as u8 + 1 }
}

pub struct Take {
    pub wav: PathBuf,
    pub mid: Option<PathBuf>,
    pub seconds: f32,
    pub notes: usize,
}

pub fn out_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Music/cinesynth-aufnahmen")
}

/// Speichert die letzten Minuten. `names[ch]` = Spurname je MIDI-Kanal.
pub fn save(rec: &Recorder, events: &[RecEv], names: &[String; 16]) -> Result<Take, String> {
    let sr = rec.sr.load(Ordering::Relaxed).max(8000);
    let (buf_start, samples) = rec.snapshot();
    let frames = samples.len() / 2;
    // Stille am Anfang/Ende abschneiden (Hall-Ausklang bleibt drin)
    let loud = |f: usize| samples[f * 2].abs().max(samples[f * 2 + 1].abs()) > 0.0015;
    let first_audio = (0..frames).find(|&f| loud(f));
    let first_ev = events.iter().filter(|e| e.frame >= buf_start).map(|e| (e.frame - buf_start) as usize).min();
    let first = match (first_audio, first_ev) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return Err("Es war noch nichts zu hören – nichts zu speichern.".into()),
    };
    let last = (0..frames).rev().find(|&f| loud(f)).unwrap_or(frames.saturating_sub(1));
    let pad = (sr as f32 * 0.25) as usize;
    let a = first.saturating_sub(pad);
    let b = (last + sr as usize).min(frames);
    if b <= a {
        return Err("Aufnahme zu kurz.".into());
    }

    let dir = out_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = timestamp();
    let wav = dir.join(format!("jam-{stamp}.wav"));
    write_wav(&wav, &samples[a * 2..b * 2], sr).map_err(|e| e.to_string())?;

    // MIDI: Ereignisse im selben Zeitfenster, Zeit relativ zum WAV-Start
    let t0 = buf_start + a as u64;
    let t1 = buf_start + b as u64;
    let evs: Vec<RecEv> = events.iter().copied().filter(|e| e.frame >= t0 && e.frame <= t1).collect();
    let notes = evs.iter().filter(|e| e.on).count();
    let mid = if notes > 0 {
        let p = dir.join(format!("jam-{stamp}.mid"));
        // MIDI beginnt genau mit der ersten Note → landet in Renoise auf Schlag 1
        let m0 = evs.iter().map(|e| e.frame).min().unwrap_or(t0);
        write_midi(&p, &evs, m0, t1, sr, names).map_err(|e| e.to_string())?;
        Some(p)
    } else {
        None
    };
    Ok(Take { wav, mid, seconds: (b - a) as f32 / sr as f32, notes })
}

fn timestamp() -> String {
    // lokale Zeit über `date`, damit keine Zeit-Bibliothek nötig ist
    std::process::Command::new("date")
        .arg("+%Y-%m-%d_%H-%M-%S")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            s.to_string()
        })
}

fn write_wav(p: &Path, s: &[f32], sr: u32) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(p)?);
    let data_len = (s.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&2u16.to_le_bytes())?; // Stereo
    f.write_all(&sr.to_le_bytes())?;
    f.write_all(&(sr * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for &x in s {
        f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
    }
    f.flush()
}

fn vlq(mut v: u32, out: &mut Vec<u8>) {
    let mut bytes = vec![(v & 0x7F) as u8];
    v >>= 7;
    while v > 0 {
        bytes.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    bytes.reverse();
    out.extend(bytes);
}

fn track(events: &mut Vec<(u32, Vec<u8>)>, name: &str) -> Vec<u8> {
    events.sort_by_key(|(t, m)| (*t, m[0] & 0xF0 == 0x90)); // bei gleicher Zeit: erst Note-Off
    let mut d = vec![];
    // Spurname
    vlq(0, &mut d);
    d.extend([0xFF, 0x03]);
    vlq(name.len() as u32, &mut d);
    d.extend(name.as_bytes());
    let mut last = 0;
    for (t, m) in events.iter() {
        vlq(t - last, &mut d);
        d.extend(m);
        last = *t;
    }
    vlq(0, &mut d);
    d.extend([0xFF, 0x2F, 0x00]);
    let mut chunk = b"MTrk".to_vec();
    chunk.extend((d.len() as u32).to_be_bytes());
    chunk.extend(d);
    chunk
}

fn write_midi(p: &Path, evs: &[RecEv], t0: u64, t1: u64, sr: u32, names: &[String; 16]) -> std::io::Result<()> {
    let tick = |f: u64| ((f.saturating_sub(t0)) as f64 / sr as f64 * BPM / 60.0 * PPQ as f64).round() as u32;
    let end = tick(t1);
    let mut per_ch: Vec<Vec<(u32, Vec<u8>)>> = vec![vec![]; 16];
    let mut open: [[Option<u32>; 128]; 16] = [[None; 128]; 16];
    for e in evs {
        let ch = (e.ch & 15) as usize;
        let n = (e.note & 127) as usize;
        let t = tick(e.frame);
        if ch == 9 {
            if e.on {
                per_ch[9].push((t, vec![0x99, e.note, e.vel.max(1)]));
                per_ch[9].push((t + PPQ as u32 / 4, vec![0x89, e.note, 64]));
            }
            continue;
        }
        if e.on {
            if open[ch][n].is_some() {
                per_ch[ch].push((t, vec![0x80 | ch as u8, e.note, 64]));
            }
            per_ch[ch].push((t, vec![0x90 | ch as u8, e.note, e.vel.max(1)]));
            open[ch][n] = Some(t);
        } else if open[ch][n].take().is_some() {
            per_ch[ch].push((t, vec![0x80 | ch as u8, e.note, 64]));
        }
    }
    // noch gehaltene Noten am Ende beenden
    for ch in 0..16 {
        for n in 0..128 {
            if open[ch][n].is_some() {
                per_ch[ch].push((end, vec![0x80 | ch as u8, n as u8, 64]));
            }
        }
    }
    let used: Vec<usize> = (0..16).filter(|&c| !per_ch[c].is_empty()).collect();
    let mut file = b"MThd".to_vec();
    file.extend(6u32.to_be_bytes());
    file.extend(1u16.to_be_bytes()); // Format 1: mehrere Spuren
    file.extend(((used.len() + 1) as u16).to_be_bytes());
    file.extend(PPQ.to_be_bytes());
    // Tempo-Spur
    let us = (60_000_000.0 / BPM) as u32;
    let mut tempo = vec![(0u32, vec![0xFF, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8]),
                         (0u32, vec![0xFF, 0x58, 0x04, 4, 2, 24, 8])];
    file.extend(track(&mut tempo, &format!("cinesynth {BPM} BPM")));
    for c in used {
        file.extend(track(&mut per_ch[c], &names[c]));
    }
    std::fs::write(p, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_take_roundtrip() {
        let r = Recorder::new();
        for i in 0..48_000 {
            let x = if i > 10_000 { ((i as f32) * 0.05).sin() * 0.5 } else { 0.0 };
            r.push(x, x);
        }
        let evs = vec![
            RecEv { frame: 12_000, ch: 0, note: 48, vel: 100, on: true },
            RecEv { frame: 30_000, ch: 0, note: 48, vel: 0, on: false },
            RecEv { frame: 20_000, ch: 9, note: 36, vel: 120, on: true },
        ];
        let names: [String; 16] = std::array::from_fn(|i| format!("Spur {i}"));
        let t = save(&r, &evs, &names).unwrap();
        let wav = std::fs::read(&t.wav).unwrap();
        let mid = std::fs::read(t.mid.as_ref().unwrap()).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&mid[..4], b"MThd");
        assert_eq!(t.notes, 2);
        println!("{:?} {:.2}s, mid {} bytes", t.wav, t.seconds, mid.len());
        let _ = std::fs::remove_file(&t.wav);
        let _ = std::fs::remove_file(t.mid.unwrap());
    }
}
