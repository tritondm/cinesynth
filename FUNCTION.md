# cinesynth – Funktion & Programmierung

Wie cinesynth intern aufgebaut ist. Die Bedienung steht in der [README](README.md).

## Technik

| Baustein | Crate | Zweck |
|---|---|---|
| Oberfläche | `eframe`/`egui` 0.37 | Immediate-Mode-GUI, nativ auf Wayland (`app_id = cinesynth`) |
| Audio-Ausgang | `cpal` 0.18 | ALSA → PipeWire, Puffer 256 Frames (Fallback: Standard) |
| MIDI | `midir` 0.11 | ALSA-Sequencer, läuft parallel zu Renoise |
| Lieder dekodieren | `symphonia` 0.6 | MP3, WAV, FLAC, OGG/Vorbis, AAC/M4A, ALAC … |
| Threads | `crossbeam-channel` | lock-freie Nachrichten zwischen den Threads |
| Speichern | `serde` + `toml` | `~/.config/cinesynth/config.toml` |

Keine DSP-Bibliothek: Oszillatoren, Filter, Hüllkurven, Drums, Delay und Hall sind selbst geschrieben.

## Dateien

```
cinesynth/
├── Cargo.toml
├── README.md      Bedienung (Englisch), README.de.md (Deutsch)
├── FUNCTION.md    Funktion & Programmierung (diese Datei)
├── docs/screenshots/  Bilder für die READMEs
├── packaging/     cinesynth.desktop, cinesynth.svg (Icon), arch/PKGBUILD
├── .github/workflows/release.yml  baut Windows-ZIP + Arch-Paket
└── src/
    ├── main.rs    Oberfläche: App-Zustand, MPK-Bild, MIDImix-Bild, Editoren, Widgets
    ├── engine.rs  Audio-Engine: Synth-Stimmen, Drums, Song-Spuren, Delay, Hall, Tests
    ├── model.rs   Datenmodell + Config: Parameter, Presets, Pads, Spuren, MIDImix-Belegung
    ├── io.rs      MIDI-Eingang/-LEDs (midir) und Audio-Stream (cpal)
    ├── song.rs    Lieder laden (symphonia) und Ordner durchsuchen
    ├── rec.rs     Rückwärts-Rekorder: Ringpuffer, WAV- und MIDI-Datei schreiben
    ├── theme.rs   Theme-Farben laden, egui-Stil, Schrift
    ├── paths.rs   Plattform-Unterschiede: Ordner, Schriften, Ordner öffnen, Zeitstempel
    └── lang.rs    Sprache: l("Deutsch", "English") und lf!(…) für format!
```

## Threads und Datenfluss

```
 MPK Mini ──┐                                    ┌──────────────────────────┐
            │  midir-Callback (MIDI-Thread)      │  Audio-Thread (cpal)     │
 MIDImix ───┼─► parse()/parse_mix()  ──Cmd──────►│  Engine::handle(Cmd)     │──► Lautsprecher
            │                       ──Ev───┐     │  Engine::render()        │
            │                              ▼     └──────────▲───────────────┘
            │                    ┌──────────────────┐       │ Cmd::Config (Kopie),
            │                    │  GUI-Thread      │───────┘ DeckLoad, PadHit …
            │                    │  App (egui)      │
            │                    │  cfg = "Wahrheit"│◄── Scope (Ringpuffer, atomar)
            │                    └──────┬───────────┘◄── DeckStatus (atomar)
            │                           │ LED-Noten
 MIDImix ◄──┴───────────────────────────┘
 Lade-Threads: song::load() ──(Spur, Song)──► GUI ──Arc<Song>──► Engine
```

- **MIDI-Thread:** Jede Nachricht wird geparst und **doppelt** verschickt: als `Cmd` direkt an
  die Audio-Engine (kein Umweg über die GUI → geringe Latenz, funktioniert auch bei
  verstecktem Fenster) und als `Ev` an die GUI (Leuchten, EDIT-Auswahl). Der MIDImix bekommt
  einen eigenen Parser (`parse_mix`), damit seine Noten (Tasten = Noten 1–27) nie den Synth
  anspielen.
- **GUI-Thread:** besitzt die Config. Nach jedem Frame wird verglichen (`cfg != sent`); hat
  sich etwas geändert, geht eine komplette Kopie als `Cmd::Config` an die Engine.
- **Gleiche Regeln an zwei Stellen:** Knob-CCs und MIDImix-Regler werden in Engine *und* GUI
  mit derselben Funktion angewendet (`Config::apply_knob`, `Config::apply_mix`), damit beide
  Kopien gleich bleiben, ohne dass die GUI dazwischen hängt. Dasselbe gilt für den „Fokus“
  (welcher Sound gerade von den Knobs gesteuert wird): beide setzen ihn bei Note-On auf den Sound der Taste.
- **Audio-Thread:** liest am Anfang jedes Puffers alle wartenden `Cmd`s (`try_recv`), rechnet
  dann den Puffer. Keine Locks, keine Datei-Zugriffe.
- **Rückkanäle ohne Locks:** Oszilloskop (`Scope`: 4096 × `AtomicU32`) und Spur-Status
  (`DeckStatus`: läuft? Position?) sind atomare Werte, die die GUI nur liest.
- **Lieder laden:** pro Lied ein eigener Thread (`song::load`), Ergebnis per Channel zur GUI,
  die es als `Arc<Song>` an die Engine schickt. Alte Lieder kommen in einen „Friedhof“ und
  werden erst freigegeben, wenn die Engine sie losgelassen hat (`Arc::strong_count == 1`).
  So wird nie großer Speicher im Audio-Thread freigegeben (das könnte knacksen).

## Beat-Sequenzer (`engine.rs`: `clock_tick`, `beat_step_play`)

```
GUI:   ▶ / Leertaste ──Cmd::BeatToggle──► Engine
Engine (pro 32-Sample-Block): six_wait < Blocklänge? → (auf der „1“: bar_start) → Schritt spielen, six_wait += 1/16-Länge
       Schritt spielen = für jede Zeile des Stils: 'x' laut / 'o' leise / '.' nichts → trigger_drum()
       ──► DeckStatus.beat_step (atomar, -1 = aus) ──► GUI zeichnet die 16 Lichter
```

- **Stile** sind Konstanten in `model.rs` (`BEAT_STYLES`): Name, Hilfetext und Spuren
  `tr(DrumKind, decay, tune, muster)`. Muster: `x` laut, `o` mittel, `g` leise, `.` Pause; Länge 16, 32 oder
  64 Schritte (1/2/4 Takte, mehrtaktige mit `concat!`). Der Schrittzähler läuft bis `BEAT_LOOP` = 64,
  jede Spur liest `muster[schritt % länge]`. So kommen Impact/Riser nur einmal pro 4 Takte.
  Neuen Stil = neuen Eintrag anlegen (der Test prüft Länge und Zeichen).
- **Beat-Tasten:** `Config.beat_keys[128]` (-1 = keiner, -2 = Stopp, ≥0 = Stil). Engine und GUI wenden
  bei Note-On dieselbe Regel an (`Config::apply_beat_key`: gleicher Stil läuft → stopp, sonst wechseln/
  starten). Start/Stopp macht nur die Engine (`set_beat`); beim Wechsel läuft der Schrittzähler weiter,
  der Groove bleibt also im Takt. Beat-Tasten spielen keinen Synth-Ton und landen nicht im MIDI.
- **Tempo** `Config.beat.bpm` (60–180, Standard `DEFAULT_BPM` = 122). Gilt für den Beat, das Echo
  (`Delay::set_bpm`: punktierte Achtel; Puffer ist für 60 BPM angelegt, es ändert sich nur die
  benutzte Länge → keine Allokation) und die MIDI-Datei (`rec::save(…, bpm)`). Neues Tempo greift
  ab dem nächsten Schritt. Genauigkeit: ein Block (≈ 0,7 ms). **Tap**: Mittelwert der letzten bis zu
  5 Klicks, Pause > 2 s fängt neu an.
- Die Beat-Drums laufen über dieselbe Funktion wie die Pads (`trigger_drum`, mit `Pad::new(kind)`
  als Einstellung) → sie haben denselben Klang, kommen in den Hall und werden vom Rekorder als
  Kanal-10-Noten mitgeschrieben. Keine Allokation im Audio-Thread.
- **Klang-Regler** `Config.beat.{bright, drive, tune, length, reverb}` (0..1, Grundstellung 0,5 bzw.
  Härte 0) gelten nur für Beat-Schläge (`trigger_drum` mit `i == usize::MAX`): Tonhöhe und Länge
  verschieben `tune`/`decay` der Spur, Hall skaliert den Standard-Hall des Sounds (`reverb_for`).
  Helligkeit und Härte rechnet `Drum::set_color` einmal beim Anschlag: links SVF-Tiefpass
  20 kHz→150 Hz, rechts Hochpass-Anteil ab 2,5 kHz dazu (bis ×2); Härte = `tanh(x·d)/d^0,3`
  mit d = 1…10 (laut gequetscht, leise hochgezogen, wird etwas lauter). Test `beat_sound_knobs`.
- Gespeichert wird Stil, Lautstärke, Tempo und Klang (`Config.beat`), nicht ob der Beat läuft.
  Panik (■) stoppt den Beat.
- **Takt-Uhr:** `six` (Sechzehntel-Zähler) und `six_wait` (Frames bis zum nächsten) laufen immer,
  auch ohne Beat. Bei `six % 16 == 0` ist eine „1“ (`bar_start`). Der Beat startet immer auf einer
  „1“: Läuft nichts im Takt (kein Beat, kein Loop), wird die Uhr zurückgesetzt und er startet
  sofort, sonst wartet er (`beat_pending`) auf die nächste „1“, damit er zu den Loops passt.

## Looper (`engine.rs`: `LoopBuf`, `LoopState`, `render_decks`)

```
render_chunk: Synth-Stimmen + Pad-Drums ──► cl/cr (trocken), crv/cdy (Hall-/Echo-Send, mono)
              (Beat-Drums: Drum.pad == usize::MAX → nicht mitgeschnitten)
render_decks: Loop-Spur liest LoopBuf[lpos] ─► EQ/Filter/Fader wie eine Song-Spur ─► Mix
              Rec: LoopBuf[lpos] = Mitschnitt · Dub: LoopBuf[lpos] += Mitschnitt
              Hall-/Echo-Anteil aus dem Puffer geht in den gemeinsamen Hall/Echo (Fahnen laufen live)
bar_start:    Armed → Rec (Länge = Takte × Taktlänge, fest) · StartArmed → Play
```

- **Spur-Art** `Deck.kind` (`Song`/`Loop`) und `Deck.loop_bars` (1/2/4/8) stehen in der Config.
  Wechselt eine Spur zu Loop, legt die **GUI** einen `LoopBuf` an (`App::set_deck_kind`) und
  schickt ihn per `Cmd::LoopBuf` als `Arc` an die Engine. Alte Puffer kommen wie alte Lieder in
  einen Friedhof (`loop_graveyard`) und werden erst freigegeben, wenn die Engine sie losgelassen hat.
- **LoopBuf:** 4 × `AtomicU32` pro Frame (L, R, Hall-Send, Echo-Send), Platz für 8 Takte bei
  60 BPM (≈ 24,6 MB je Loop-Spur bei 48 kHz). Lock-frei wie der Rekorder. Löschen setzt nur die
  Länge auf 0; die erste Aufnahme überschreibt, deshalb muss nichts genullt werden.
- **Zustände** (`LoopState`): `Empty → Armed → Rec → Play ⇄ Dub`, `Stop → Stopped → StartArmed → Play`.
  REC ARM am MIDImix (`MixEv::Rec`) geht bei Loop-Spuren an `loop_press`, SOLO + MUTE
  (`MixEv::SoloMute`, Noten 2, 5, 8 …) an `loop_clear`. Panik stoppt alle Loops (Inhalt bleibt).
- **Status für die GUI** in `DeckStatus`: `loop_state`, `loop_len`, `pos` (Position im Loop),
  `sixteenth` (für „noch 3 Schläge bis zur 1“). LEDs: REC ARM blinkt bei Armed/StartArmed,
  leuchtet bei Rec/Dub.
- Loop-Lautstärke `vol_gain(fader)` ohne den Song-Faktor 0,56: Standard-Fader ≈ 0 dB, der Loop
  klingt so laut wie live gespielt.
- **SOLO** speichert jetzt beim *Loslassen* (`MixEv::SoloUp`), damit SOLO + MUTE nicht auch eine
  Aufnahme anlegt. Sendet das Gerät kein Note-Off für SOLO, speichert die GUI nach 1,2 s.

## Noten-Loops (`DeckKind::Notes`, `engine.rs`: `note_loops_tick`, `main.rs`: `looper`, `note_roll`)

```
Live-Taste/Pad ──► note_on / hit_pad ──► loop_rec_on (Anschlag merken, `held[taste]`)
                                      └► loop_rec_off (Länge steht fest) ──► LoopNoteEv ──bounded──► GUI
GUI: cfg.decks[i].notes.push(…) ──► nächste Cmd::Config ──► Engine liest die Noten aus ihrer Config
Engine (pro Block): note_loops_tick: fällige Noten → voice_on / trigger_drum mit src = Spur+1
render_chunk: Stimmen/Drums mit src = Spur → nb[Spur] (L, R, Hall-, Echo-Send) ──► render_decks: EQ/Filter/Fader/Mute der Spur
```

- **Besitz:** Die Noten (`Deck.notes: Vec<LoopNote>`) gehören der **GUI** (in der Config, werden mit
  gespeichert; leere Liste wird nicht geschrieben). Die Engine schreibt nie hinein (keine Allokation im
  Audio-Thread), sie schickt aufgenommene Noten per `LoopNoteEv` (bounded, `try_send`) an die GUI,
  die sie anhängt und mit der nächsten Config zurückschickt (≈ 1 Frame später, reicht für den
  nächsten Durchgang).
- **Zeit in Sechzehnteln**, nicht in Frames: `start`/`len` zählen ab dem Loop-Anfang. Position =
  `clock_now() − lstart` modulo `loop_bars × 16`; `clock_now() = six − six_wait / step_len`. Daher
  folgt der Loop jedem Tempo, und die Länge (1/2/4/8 Takte) lässt sich jederzeit ändern.
  Eine Note klingt, wenn ihr nächster Zeitpunkt `q = start + L·⌈(p0 − start)/L⌉` im Block `[p0, p1)` liegt.
- **Quelle je Stimme** (`Voice.src`, `Drum.src`): 0 = live, 1..=8 = Noten-Loop der Spur, 9 = Probehören
  (`Cmd::Preview`, Klick im Raster). Live-Note-Off, Sustain und Mono-Stapel betreffen nur `src = 0`;
  Loop-Stimmen lassen nach `Voice.left` Sechzehnteln los. Nur `src = 0` geht in Klang-Loops (`cl/cr`)
  und ins MIDI des Rekorders.
- **Zustände** wie beim Klang-Loop. Zusätzlich gleicht `note_loops_sync` (nach jeder Config und beim
  Start) ab: `Empty` mit Noten → `Stopped`, `Stopped` ohne Noten → `Empty`. REC ARM bei vorhandenen
  Noten startet den Loop (`StartArmed`) statt neu aufzunehmen. Stop behält die Noten.
- **Was gemerkt wird:** Taste (wie gespielt, ohne Oktave des Sounds) + Sound-Slot aus der Keymap beim
  Anschlag, bzw. Pad-Nummer (`sound = NOTE_PAD`, Länge 1/16). Oktave und Klang kommen beim Abspielen
  aus dem aktuellen Sound.
- **GUI:** `♫ Looper` in der Kopfzeile (`Config.show_looper`) zeigt eine eigene Karte (`App::looper`)
  mit allen Loop-Spuren und **+ Neuer Loop** (erste freie Spur). Das Raster (`note_roll`): Zeilen =
  sichtbarer MPK-Bereich ∪ benutzte Tasten, darunter Pads 1–8 (+ benutzte aus Bank B). Klick setzt
  / löscht, Ziehen verschiebt (ganze Sechzehntel, Abstand zum Raster bleibt), rechter Rand ändert die
  Länge. **Gerade rücken** = `quantize_notes`. **Rückgängig** (`App::undo`, max. 100, Strg+Z): Stand vor
  jeder Änderung und vor jeder Aufnahme-Runde (`prev_loop_state`).

## Würfel und Hilfetexte

- **🎲 Sound** (`App::dice_sound`): zufälliger Werks-Sound (außer *Init* und dem aktuellen),
  dann 7 Regler (Helligkeit, Schwebung, Hall, Echo, Wabbeln, Wah-Länge, Breite) um bis zu ±0,12
  verschoben. Name bekommt ein „ 🎲“ angehängt. Zufall: kleiner xorshift in `App::rand`.
- **🎲 Pad / Beat**: zufälliger anderer Drum-Sound bzw. anderer Stil.
- **Alltagsnamen:** `ParamInfo` hat `name` (Alltagswort, steht am Regler), `tech` (Fachbegriff)
  und `help` (ein Satz). Dazu `Wave::hint`, `DrumKind::hint`, `preset_hint(name)`.
  Alle erscheinen per `on_hover_text`.
- **Leertaste** wird in `tick()` mit `consume_key` abgefangen, bevor die Widgets laufen, damit
  ein fokussierter Knopf nicht zusätzlich ausgelöst wird.
- Schmale Fenster: Knob-Beschriftungen im MPK-Bild verkleinern sich passend zum Abstand,
  Beat-Leiste und Anleitung brechen um, Oszilloskop/Master verschwinden in der Kopfzeile, wenn kein Platz ist.

## Sprache (`lang.rs`)

- Ein globaler Schalter (`AtomicBool`), gesetzt beim Start und beim Klick auf **DE/EN**
  aus `Config.english` (Standard: `true` = Englisch, auch für alte Configs ohne das Feld). Global, weil Texte auch in `model.rs` (Reglernamen, Hilfen), `rec.rs`
  und `song.rs` (Fehlermeldungen, laufen in eigenen Threads) gebraucht werden.
- `l("Deutsch", "English")` gibt den Text der aktuellen Sprache zurück (beides `&'static str`).
- `lf!("Spur {}", "Track {}", n)` ist dasselbe für `format!` (Platzhalter in beiden gleich).
- Im Datenmodell haben Texte zwei Felder bzw. Methoden: `ParamInfo::name()/help()`,
  `BeatStyle::name()/hint()`, `DrumKind::name()/hint()`, `Wave`, `Fx`, `Group`, `preset_hint`.
  Fachbegriffe (`tech`) und Sound-Namen der Presets sind in beiden Sprachen gleich.
- Neuer Text = immer `l(…)` bzw. `lf!(…)` benutzen. Da egui jeden Frame neu zeichnet, wechselt
  die Sprache sofort ohne Neustart.

## Rückwärts-Rekorder (`rec.rs`)

```
Audio-Thread:  jedes Ausgangs-Sample ──► Recorder (Ringpuffer 3 min, 2 × AtomicU32/Frame)
               jede Note / jeder Pad-Schlag ──► RecEv{frame, kanal, note, anschlag} ──► bounded Channel
GUI-Thread:    sammelt RecEv in einer VecDeque, wirft alles weg, was älter als 3 min ist
„Behalten“:    Thread kopiert Ringpuffer + Ereignisse ──► jam-….wav + jam-….mid
```

- **Gemeinsame Uhr:** Der Zeitstempel einer Note ist die Zahl der bis dahin geschriebenen
  Audio-Frames (`Recorder::written`). Dadurch passen WAV und MIDI exakt zusammen
  (Genauigkeit: ein Audio-Puffer, ≈ 5 ms).
- **Echtzeit-sicher:** Der Audio-Thread schreibt nur in vorher angelegten Speicher
  (`AtomicU32`) und nutzt `try_send` auf einem *bounded* Channel. Er allokiert nie und wartet nie.
- **Was als Note gilt:** Die Engine merkt sich beim Anschlag pro Taste (Kanal, echte Tonhöhe inkl.
  Oktave des Sounds) in `rec_notes`, damit das Note-Off immer zur richtigen Note passt, auch
  wenn sich der Tastenbereich zwischendurch ändert. Kanal = Sound-Slot (0–8, Kanal 10 übersprungen).
- **Speichern:** Stille vorne/hinten abschneiden (Schwelle ≈ −56 dB), WAV 16 Bit Stereo,
  MIDI **Format 1** mit Tempo-Spur (eingestelltes Tempo, 4/4, 480 PPQ) + einer Spur je benutztem Kanal
  (Spurname = Soundname). Drum-Noten bekommen eine Länge von 1/16. Noten, die beim Speichern
  noch gehalten werden, werden am Ende beendet. Selbst geschrieben, ohne Bibliothek.
- Speicherbedarf: 48 000 × 180 s × 2 Kanäle × 4 Byte ≈ 69 MB.

## Datenmodell (`model.rs`)

```rust
Config {
    sounds:      [Sound; 8],     // Synth-Patches
    keymap:      [i8; 128],      // MIDI-Note → Sound-Index (-1 = stumm)
    pads:        [Pad; 16],      // Drum-Sound, Tune, Länge, Level, Hall, Delay
    pad_notes:   [u8; 16],       // eingelernte Note je Pad
    pad_channel: u8,             // MIDI-Kanal der Pads (eingelernt, Standard 10)
    knobs:       [usize; 8],     // K1–K8 → Parameter-Index
    decks:       [Deck; 8],      // MIDImix-Spuren: Lied, Klang- oder Noten-Loop (kind, loop_bars, notes), Pfad, Lautstärke, Mute, 3× (Fx, Wert)
    master, user_presets, song_dir, pad_layout
}
```

- **Sounds** speichern alle Regler normiert als `0..1` (`params: Vec<f32>`, 23 Einträge).
  Erst die Engine rechnet um, z. B. `cutoff_hz(x) = 20 · 1000^x` (20 Hz–20 kHz),
  `time_s(x) = 0,001 + 12·x³` (1 ms–12 s), `osc2_semis(x) = round((x−0,5)·48)`.
  `display()` erzeugt den Anzeigetext. Vorteil: Knobs, MIDI-CC und Speichern behandeln
  alle Parameter gleich.
- **Tastenbereiche** (`assign_range`): Ein Bereich bekommt eine *Kopie* des Presets in einem
  freien Sound-Slot. Hat der Bereich schon genau einen Sound, der nirgends sonst liegt, wird
  der Slot direkt ersetzt. Sind alle 8 Slots belegt, wird der Sound mit den wenigsten Tasten ersetzt.
- **Robustes Laden** (`Config::fix`): fehlende Felder bekommen Standardwerte (`#[serde(default)]`),
  Listen werden auf die richtige Länge gebracht, Werte begrenzt. Alte Config-Dateien
  funktionieren so weiter. `pad_layout` war eine einmalige Umstellung, nachdem die Pad-Reihen
  in der Ansicht vertauscht waren.
- Speichern atomar: erst `config.toml.tmp` schreiben, dann umbenennen.

## Audio-Engine (`engine.rs`)

Gerechnet wird in Blöcken von **32 Samples** (`CHUNK`). Pro Block werden teure Dinge
(Tonhöhe, Filterkoeffizient, Hüllkurven-Koeffizienten, LFO) einmal berechnet, pro Sample nur
das Nötigste.

**Synth-Stimme** (40 Stimmen gesamt, Stimmenklau: erst losgelassene, dann älteste):

```
Osc 1a ─┐ (−Detune, links)
Osc 1b ─┤ (+Detune, rechts)  ──► Drive (tanh) ──► SVF-Tiefpass L/R ──► × Amp-Hüllkurve × Vol
Osc 2  ─┤ (±24 Halbtöne)          ▲ Cutoff = Regler + Filter-Hüllkurve + LFO
Sub    ─┤ (−1 Oktave, Sinus)        + Modwheel + Key-Tracking + Anschlag
Noise  ─┘
```

- **Oszillatoren:** Säge und Rechteck mit **PolyBLEP** (weniger Aliasing), Dreieck, Sinus.
- **Filter:** State-Variable-Filter nach Andrew Simper (TPT, „zero-delay feedback“),
  liefert Tief-, Band- und Hochpass gleichzeitig, stabil bei schneller Modulation.
  Resonanz: `k = 2 − 1,95·Reso`.
- **Hüllkurven:** ADSR, Attack linear, Decay/Release exponentiell (`coef = e^(−4,6 / (t·sr))`,
  d. h. nach der eingestellten Zeit auf 1 %). Filter-Hüllkurve = AD (Sustain 0).
- **Mono/Glide:** pro Sound ein Notenstapel. Neue Taste → gleiche Stimme gleitet zur neuen
  Tonhöhe (Legato), Loslassen → zurück zur vorherigen gehaltenen Taste.
- **Sustain-Pedal** (CC 64), **Pitch Bend** ±2, **Modwheel** (CC 1) → Vibrato + Filter.

**Drums** (24 Stimmen, alles synthetisiert, keine Samples):

| Sound | Aufbau |
|---|---|
| Kick | Sinus mit Pitch-Hüllkurve 178→48 Hz + Klick-Rauschen, tanh |
| Rumble | tiefer Sinus, verzerrt, durch Tiefpass 220 Hz, lang (mit viel Hall gedacht) |
| Snare | 185-Hz-Ton + Hochpass-Rauschen |
| Clap | Bandpass-Rauschen mit 3 kurzen Stößen (0/10/20 ms) + Ausklang |
| Hats / Crash / Shaker | Hochpass-Rauschen mit verschiedenen Längen. Hat zu würgt Hat offen ab |
| Tom, Rim, Zap | Sinus mit Pitch-Hüllkurven, Rim + Bandpass-Klick |
| Tekk Kick | Sinus 500→52 Hz (schneller Fall, tiefer Ton bleibt) + Klick, `tanh(×9)`, hart begrenzt, Tiefpass 4,5 kHz |
| Impact | Sub-Drop 110→30 Hz + Tiefpass-Rauschen, 6 s |
| Riser / Drop | Bandpass-Rauschen, Frequenz steigt (200 Hz × 40) bzw. fällt, mit Lautstärkekurve |

Tune multipliziert alle Frequenzen (`2^(tune/12)`), Länge multipliziert alle Zeiten (`0,25 · 16^decay`).

**Song-Spuren:** Lieder liegen komplett im Speicher als Stereo-`i16` (halber Speicher
gegenüber f32, ca. 50 MB je 5 Minuten). Abspielposition ist `f64`; Umrechnung der
Abtastrate durch lineare Interpolation (`step = song_sr / out_sr`). Pro Spur:

```
Lied ──► 3-Band-EQ ──► DJ-Filter ──► × Lautstärke (sanft geglättet) ──► Mix
         (Tiefpass 220 Hz / Rest / Hochpass 3,2 kHz,      └──► Hall-Send, Echo-Send
          je Band eigene Verstärkung)
```

Der DJ-Filter hat in der Mitte eine Totzone (0,47–0,53 = aus), links SVF-Tiefpass 20 kHz→80 Hz,
rechts Hochpass 20 Hz→4 kHz. Beim Start blendet die Spur in wenigen ms ein (kein Knacksen).

**Effekte (gemeinsam für alles):**

- **Delay:** Ping-Pong, punktierte Achtel im eingestellten Tempo (bei 122 BPM 0,369 s), Rückkopplung
  mit Tiefpass-Dämpfung. Speist zusätzlich etwas in den Hall.
- **Hall:** Feedback-Delay-Network mit **8 Verzögerungsleitungen** (≈ 40–55 ms) und
  Householder-Matrix, davor 4 Allpässe zur Diffusion, Dämpfung pro Leitung.
  Rückkopplung 0,91 → Nachhall ca. 3 s (filmisch lang).
- **Master:** Summe × `vol_gain(Master)` → `tanh` (weiche Begrenzung, nie hartes Clipping).
- **Alle Lautstärke-Regler** (Master, Beat, Spur-Fader, Pad-Lautstärke, Sound-„Lautstärke“) nutzen
  dieselbe Audio-Kurve `vol_gain(x) = 2·x³`: 0,25 ≈ −30 dB, 0,5 ≈ −12 dB, 0,79 = 0 dB, 1 = +6 dB.
  So verteilt sich die Lautstärke gleichmäßig über den Regelweg (vorher linear/quadratisch → alles
  passierte unten). Die Vorfaktoren sind so gewählt, dass die Standardstellungen gleich laut bleiben
  (Test `volume_taper_is_even`). Tooltips zeigen den Wert in dB (`vol_db_text`).

## MIDI-Belegung

**MPK Mini MK3** (eigene Werte über Einlernen):

| Element | Nachricht |
|---|---|
| Tasten | Note On/Off, jeder Kanal außer dem Pad-Kanal |
| Pads | Note On auf Kanal 10, Noten eingelernt (`pad_notes`) |
| K1–K8 | CC 70–77 (absolut) – mit Aufnahme geprüft für K7/K8 |
| Joystick | Pitch Bend / CC 1 |

**MIDImix** (Akai-Werksbelegung, `model.rs`: `midimix_cc`, `midimix_note`):

| Element | Spur 1 · 2 · 3 · 4 · 5 · 6 · 7 · 8 |
|---|---|
| Knob oben / Mitte / unten | CC 16-17-18 · 20-22 · 24-26 · 28-30 · 46-48 · 50-52 · 54-56 · 58-60 |
| Fader | CC 19 · 23 · 27 · 31 · 49 · 53 · 57 · 61 |
| Master | CC 62 |
| MUTE | Note 1 · 4 · 7 · 10 · 13 · 16 · 19 · 22 |
| REC ARM | Note 3 · 6 · 9 · 12 · 15 · 18 · 21 · 24 |
| SOLO + MUTE | Note 2 · 5 · 8 · 11 · 14 · 17 · 20 · 23 (Loop löschen) |
| BANK L / R, SOLO | Note 25 / 26, 27 (SOLO-Loslassen: Note-Off 27) |

LEDs: Die App sendet Note On mit Anschlag 127/0 auf dieselben Noten zurück (`Midi::led`,
nur bei Änderung). **Hinweis:** Die MIDImix-Belegung wurde noch nicht am echten Gerät
geprüft. Wenn etwas nicht reagiert, mit `aseqdump -p "MIDI Mix"` nachsehen und die Tabellen
in `model.rs` anpassen.

## Oberfläche (`main.rs`)

- **Immediate Mode:** Jeder Frame zeichnet alles neu aus dem Zustand (`App`). Die Geräte-Bilder
  werden mit dem `Painter` aus Rechtecken, Kreisen und Linien gezeichnet. Positionen sind
  relativ zur Breite (z. B. `r(0.19, 0.06, 0.585, 0.50)`), dadurch skaliert alles mit dem Fenster.
  Klickflächen über `ui.interact(rect, id, Sense)`.
- **Auswahl** `Sel = None | Pad | Keys{lo,hi} | Knob | Joy | Deck`. Der Editor wird unter dem
  Gerät angezeigt, zu dem die Auswahl gehört, und automatisch ins Bild gescrollt.
- **Eigene Widgets:** `knob()` (Drehregler mit Bogen), `chip()` (Auswahl-Kachel),
  `draw_knob()`, `card()`.
- **Theme:** `theme.rs` liest `~/.local/state/omarchy/current/theme/colors.toml`, prüft jede
  Sekunde, ob die Datei geändert wurde (Theme-Wechsel → App färbt sich sofort um).
  Jede Sound-Spur hat eine Theme-Farbe (`sound_color`). Schrift siehe `paths.rs`.
- Neuzeichnen: alle 33 ms (Oszilloskop) und sofort bei jedem MIDI-Ereignis.

## Bauen, Installieren, Testen

```bash
cd cinesynth
cargo build --release                 # Binary: target/release/cinesynth
cargo test  --release -- --nocapture  # Tests mit Pegel-Ausgabe

# installieren (cp+mv, damit es auch geht, während die App läuft)
cp target/release/cinesynth ~/.local/bin/cinesynth.new
mv -f ~/.local/bin/cinesynth.new ~/.local/bin/cinesynth
```

Launcher-Eintrag: `~/.local/share/applications/cinesynth.desktop`.

**Pakete:**

- **Arch:** `packaging/arch/PKGBUILD`. Ohne Variable lädt es das Release-Archiv des Tags
  `v$pkgver` von GitHub; mit `CINESYNTH_SRC=/pfad/zum/checkout makepkg -si` baut es den lokalen
  Stand. Installiert `/usr/bin/cinesynth`, Desktop-Eintrag, SVG-Icon und die READMEs.
- **Windows:** wird auf GitHub gebaut (`windows-latest`, MSVC). Lokal prüfen:
  `rustup target add x86_64-pc-windows-gnu && cargo check --target x86_64-pc-windows-gnu`.
  `#![windows_subsystem = "windows"]` verhindert das Konsolenfenster.
- **Release (Checkliste):**
  1. Version erhöhen in `Cargo.toml`, `packaging/arch/PKGBUILD`, `packaging/aur/PKGBUILD`
     (`pkgrel=1`) und den drei Dateien in `packaging/winget/`, dann `cargo build` (aktualisiert `Cargo.lock`).
  2. Committen, pushen, `git tag vX.Y.Z && git push origin vX.Y.Z`.
  3. `release.yml` baut die Windows-ZIP und das Arch-Paket, hängt beide an das Release `vX.Y.Z`
     und aktualisiert das pacman-Repo (Release `repo`). Unter *Actions* prüfen, dass alles grün ist.
  4. Von Hand: AUR und winget aktualisieren (siehe unten).
  Der Tag `v0.2.0` zeigt auf einen Stand ohne `THIRD_PARTY_LICENSES`; Pakete gibt es ab `v0.2.1`.
- **pacman-Repo:** Job `pacman-repo` in `release.yml` signiert das Arch-Paket mit dem Secret
  `GPG_PRIVATE_KEY` (optional `GPG_PASSPHRASE`), baut mit `packaging/pacman-repo/build-repo.sh`
  die Datenbank `cinesynth.db` und ersetzt damit die Dateien im festen Release `repo`.
  Ohne Secret wird der Job mit einer Warnung übersprungen. Signierschlüssel:
  `A10B870FE8DD23BC844E4BD5215068BDC0E1B434` (steht auch in den READMEs; bei einem neuen Schlüssel
  dort ändern). Lokal testen: Pakete in einen Ordner legen, `packaging/pacman-repo/build-repo.sh <ordner>`.
- **AUR:** (Registrierung war im November 2026 vorübergehend geschlossen.)
  `packaging/aur/PKGBUILD` ist die Version fürs AUR (nur Release-Archiv). Nach einem
  Release: `pkgver` anpassen, `updpkgsums`, `makepkg --printsrcinfo > .SRCINFO`, beides ins
  AUR-Repo `ssh://aur@aur.archlinux.org/cinesynth.git` committen und pushen.
- **winget:** `packaging/winget/` enthält die drei Manifeste (Kennung `tritondm.cinesynth`, ZIP mit
  portabler exe). Eingereicht wird per Pull Request an `microsoft/winget-pkgs`, am einfachsten mit
  `komac new` bzw. für neue Versionen `komac update tritondm.cinesynth --version X --urls <zip-url> --submit`.

**Lizenzen der Bibliotheken:** `THIRD_PARTY_LICENSES` wird mit
`cargo install cargo-about --features cli && cargo about generate about.hbs -o THIRD_PARTY_LICENSES`
erzeugt (Einstellungen in `about.toml`). Nach jeder Änderung an den Abhängigkeiten neu erzeugen;
die Datei liegt in der Windows-ZIP und im Arch-Paket.

**Windows-.exe lokal bauen** (ohne Windows, mit zig als Linker):
`cargo install cargo-zigbuild && rustup target add x86_64-pc-windows-gnu && cargo zigbuild --release --target x86_64-pc-windows-gnu`.

**Plattformen (`paths.rs`):** Einstellungen in `$XDG_CONFIG_HOME/cinesynth` bzw. `~/.config/cinesynth`
(Windows: `%APPDATA%\cinesynth`), Lieder und Aufnahmen unter `~/Music` (Windows: `%USERPROFILE%\Music`).
Schrift: erste vorhandene aus JetBrains Mono (Linux) bzw. Cascadia Mono / Consolas (Windows),
sonst die eingebaute egui-Schrift. Zeitstempel für Aufnahmen über `date`, unter Windows UTC.

**Tests (`cargo test`):**

- `presets_and_pads_sound` – rendert jedes Preset (Akkord, 1,5 s) und jeden Pad-Sound,
  prüft: keine NaN/Inf, nicht stumm, gibt Peak/RMS aus (damit wurden die Lautstärken angeglichen)
- `deck_plays_files` – lädt echte Dateien und spielt sie über eine Spur mit Hall/Filter ab:
  `CINESYNTH_TEST_SONGS="a.wav:b.mp3:c.flac" cargo test --release deck -- --nocapture`
- `save_take_roundtrip` (rec.rs) und `engine_records_take` (engine.rs) – Engine spielt Pad + zwei
  Sounds, Rekorder speichert; prüft Länge, Notenzahl, gültige WAV/MIDI-Header
- `beat_plays_in_time` – alle Muster gültig; ein Takt Techno ergibt genau 4 Kicks auf den
  Schlägen (±1 Block) und die richtige Zahl Schläge; Panik stoppt den Beat; Beat-Tasten wechseln,
  stoppen (gleiche Taste / Stopp-Taste) und spielen keinen Synth-Ton
- `beats_sound` (engine.rs) – jeder Beat-Stil 4 Takte: hörbar, keine NaN, gibt Peak/RMS aus;
  `CINESYNTH_BEAT_WAV=<ordner> cargo test --release beats_sound` schreibt jeden Stil als WAV zum Anhören
- `loop_tests` (engine.rs) – Loop nimmt sofort bzw. auf der „1“ auf, spielt nach der Länge ab,
  MUTE macht still, SOLO + MUTE löscht; Beat-Drums landen nicht im Loop; Overdub fügt hinzu;
  Panik stoppt, REC ARM startet wieder; ein während eines Loops gestarteter Beat kommt genau auf der „1“
- `note_loop_records_notes_and_plays_them`, `note_loop_drawn_without_playing`, `quantize_snaps_to_grid`
  (engine.rs) – Noten-Loop nimmt Taste (Start, Länge, Anschlag) und Pad auf, spielt sie in der nächsten
  Runde über die Spur, lässt nach der Länge los; Live-Note-Off lässt Loop-Stimmen in Ruhe; MUTE, Stop,
  REC ARM startet ohne neu aufzunehmen; gezeichnete Noten = startbereit; Probehören; Gerade rücken
- `note_loop_is_saved` (model.rs) – Noten überstehen Speichern/Laden der Config
- `migrate_user_config` – prüft das Laden/Umstellen einer echten Config:
  `CINESYNTH_TEST_CFG=~/.config/cinesynth/config.toml cargo test --release migrate -- --nocapture`

**Fehlersuche MIDI:**

```bash
aconnect -l                    # wer ist mit wem verbunden
aseqdump -p "MPK mini 3"       # was sendet der MPK wirklich
aseqdump -p "MIDI Mix"         # was sendet der MIDImix
```

## Bekannte Grenzen / Ideen

- Tempo gilt global; Lieder auf dem MIDImix werden nicht automatisch angepasst (Tempo per Tap angleichen)
- Klang-Loops: Länge wird beim Aufnehmen festgelegt, Tempo-Änderung danach dehnt sie nicht; kein Undo
  für Overdubs; werden nicht gespeichert (Noten-Loops: alles davon geht). Noten-Loops merken keine
  Knob-Bewegungen, und was sie abspielen, steht nicht im MIDI von „Behalten“; Noten kurz vor der „1“
  (noch im Zustand Armed) gehen verloren; SOLO + MUTE und SOLO-Loslassen sind noch nicht
  am echten MIDImix geprüft
- Beat-Stile sind fest eingebaut (noch kein eigener Step-Editor); Beat-Wechsel per Taste sofort, nicht erst am Taktende
- Lieder werden komplett in den Speicher geladen (8 lange Lieder ≈ 400 MB)
- Rekorder: Knob-Bewegungen werden nicht ins MIDI geschrieben (nur Noten)
- Noch keine automatische `.xrns`-Erzeugung (MIDI-Datei in Renoise ziehen geht)
- Hardware-Knobs springen sofort auf ihren Wert (kein „Pickup“)
- Läuft Renoise parallel mit einem aktiven Instrument, klingt der MPK doppelt

## Entstehung (Kurzprotokoll)

1. Surge XT, ZynAddSubFX und Yoshimi ausprobiert. Unter Hyprland waren sie schlecht bedienbar
   bzw. sahen nicht gut aus → eigener Synth.
2. Wunsch: super einfach, Controller sichtbar, EDIT-Taste → EDIT-Modus mit Geräte-Bild gebaut.
3. Pads lagen falsch: Mitschnitt mit `aseqdump` zeigte, dass das MPK-Programm „FLStudio20“
   verstreute Noten sendet → Einlern-Modus + Schutz gegen Doppel-Anschläge.
4. Foto vom Gerät: PAD 1–4 = untere Reihe → Ansicht korrigiert, eingelernte Daten automatisch umgestellt.
5. MIDImix als 8-Spur-Song-Mixer mit LEDs ergänzt.
6. Rückwärts-Rekorder („● Behalten“) eingebaut, Oberfläche aufgeräumt, MIDImix ein-/ausblendbar.
7. Einsteigerfreundlicher gemacht: Beat-Leiste (Leertaste), 🎲 Würfel, Alltagsnamen + Hilfe beim Drüberfahren, „Los geht's in 4 Schritten“.
8. Mehr Beats (Cinematic, Deep Techno, 4-Takt-Muster), Tempo einstellbar (inkl. Tap), Beats auf MIDI-Tasten, Oberfläche Deutsch/Englisch.
9. Englisch als Standard, englische README mit Screenshots, Lautstärke-Kurve (Audio-Taper), Windows-Version und Arch-Paket (`paths.rs`, `packaging/`, Release-Workflow).
10. Looper: jede MIDImix-Spur kann Lied oder Loop sein; Takt-Uhr für Beat und Loops, Aufnahme ab der „1“, Overdub, Löschen per SOLO + MUTE.
11. Noten-Loops mit Raster (Piano Roll): sehen, ändern, ohne Spielen zusammenklicken, Gerade rücken, Rückgängig; eigener Looper-Bereich (♫ Looper) unabhängig vom MIDImix-Bild.
