//! Lieder laden (MP3, WAV, FLAC, OGG, M4A …) – komplett in den Speicher, als Stereo-i16.
use std::fs::File;
use std::path::{Path, PathBuf};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;

pub struct Song {
    pub name: String,
    pub path: PathBuf,
    /// interleaved L,R
    pub data: Vec<i16>,
    pub sr: u32,
}

impl Song {
    pub fn frames(&self) -> usize {
        self.data.len() / 2
    }
    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.sr as f32
    }
    #[inline]
    pub fn frame(&self, i: usize) -> (f32, f32) {
        let j = i * 2;
        if j + 1 < self.data.len() {
            (self.data[j] as f32 / 32768.0, self.data[j + 1] as f32 / 32768.0)
        } else {
            (0.0, 0.0)
        }
    }
}

pub const EXTS: [&str; 7] = ["mp3", "wav", "flac", "ogg", "m4a", "aac", "aiff"];

pub fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn song_name(p: &Path) -> String {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string()
}

/// Alle Audiodateien in einem Ordner (2 Ebenen tief), alphabetisch.
pub fn scan(dir: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth > 0 {
                walk(&p, depth - 1, out);
            } else if is_audio(&p) {
                out.push(p);
            }
        }
    }
    let mut v = vec![];
    walk(dir, 2, &mut v);
    v.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    v
}

pub fn load(path: &Path) -> Result<Song, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, Default::default(), Default::default())
        .map_err(|e| crate::lf!("Format nicht erkannt: {}", "Format not recognised: {}", e))?;
    let track = format.default_track(TrackType::Audio).ok_or(crate::lang::l("keine Audiospur", "no audio track"))?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|c| c.audio())
        .ok_or(crate::lang::l("keine Audiodaten", "no audio data"))?
        .clone();
    let mut sr = params.sample_rate.unwrap_or(44100);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &Default::default())
        .map_err(|e| format!("Codec: {e}"))?;
    let tid = track.id;
    let mut data: Vec<i16> = Vec::new();
    let mut tmp: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(_) => break,
        };
        if packet.track_id != tid {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let ch = buf.spec().channels().count().max(1);
                sr = buf.spec().rate();
                tmp.resize(buf.samples_interleaved(), 0.0);
                buf.copy_to_slice_interleaved(&mut tmp);
                data.reserve(tmp.len() / ch * 2);
                for f in tmp.chunks(ch) {
                    let l = f[0];
                    let r = if ch > 1 { f[1] } else { l };
                    data.push((l.clamp(-1.0, 1.0) * 32767.0) as i16);
                    data.push((r.clamp(-1.0, 1.0) * 32767.0) as i16);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }
    if data.is_empty() {
        return Err(crate::lang::l("keine Audiodaten dekodiert", "no audio data decoded").into());
    }
    Ok(Song { name: song_name(path), path: path.to_path_buf(), data, sr })
}
