# cinesynth

Ein eigener Synthesizer + Song-Mixer für **Akai MPK Mini MK3** und **Akai MIDImix**,
als native Linux-Desktop-App in Rust. Läuft ohne DAW, sieht aus wie Omarchy/Hyprland
(Farben kommen live aus dem aktuellen Omarchy-Theme).

- **MPK Mini** → spielt Synth-Sounds (Tasten) und Drums/FX (Pads)
- **MIDImix** → 8 Spuren, auf jeder liegt ein Lied (MP3/WAV/FLAC/OGG/M4A), dazu Lautstärke, Start/Stop und 3 Klang-Knobs
- Beide Controller sind in der Oberfläche **als Bild** zu sehen und leuchten mit
- **EDIT-Modus**: am echten Gerät anfassen, was man ändern will → direkt programmieren
- **● Behalten**: die App hört immer mit – ein Klick speichert die letzten 3 Minuten als WAV + MIDI

---

## Teil 1 – Bedienung

### Starten

- App-Launcher (`Super + Space`) → **cinesynth**
- oder im Terminal: `~/.local/bin/cinesynth`

Die App verbindet automatisch jeden MIDI-Eingang, der `MPK` oder `MIDI Mix` im Namen hat
(auch wenn er später angesteckt wird, alle 2 s wird neu gesucht). Weitere Eingänge kann man
oben im Menü **● MPK mini 3, MIDI Mix** an- und abhaken.

### Grundprinzip: EDIT

| Modus | Was passiert |
|---|---|
| **Spielmodus** (EDIT aus) | Controller spielen nur, nichts ändert sich |
| **EDIT an** (gelber Rahmen) | Was du am echten Gerät anfasst, wird ausgewählt und unten im Editor angezeigt |

EDIT schaltet man mit dem Button **EDIT** im MPK-Bild oder mit der Taste **E**.
**Esc** hebt die Auswahl auf. Klicken in der Oberfläche wählt immer aus, egal ob EDIT an ist.

Alles wird **automatisch gespeichert** (1,5 s nach der letzten Änderung und beim Beenden).

### ● Behalten – Aufnehmen, ohne vorher an Aufnahme zu denken

Die App nimmt **immer** die letzten **3 Minuten** im Speicher mit (Klang *und* jede Note).
Hast du einen guten Rhythmus gefunden, drückst du danach:

- **● Behalten** (rot, oben rechts) **oder Taste R** **oder SOLO am MIDImix**

Gespeichert wird in `~/Music/cinesynth-aufnahmen/`:

| Datei | Inhalt | Wofür |
|---|---|---|
| `jam-DATUM_ZEIT.wav` | genau so, wie es klang (inkl. Liedern vom MIDImix, Hall, Echo) | anhören, als Sample in Renoise, auf eine MIDImix-Spur legen |
| `jam-DATUM_ZEIT.mid` | jede Note: eine Spur pro Sound (mit Namen) + Drums auf Kanal 10 | in **Renoise** ziehen → Noten bearbeiten, andere Instrumente drauf |

- Stille am Anfang wird abgeschnitten (hast du erst vor 40 s angefangen, ist die Datei 40 s lang),
  am Ende bleibt 1 s Hall-Ausklang.
- Die MIDI-Datei hat **122 BPM** und beginnt genau mit der ersten Note (= Schlag 1 in Renoise).
- Pads werden als General-MIDI-Drums gespeichert (Kick 36, Snare 38, Clap 39, Hat 42/46 …).
- Nach dem Speichern erscheint oben eine Meldung mit **Ordner öffnen**. Die Aufnahmen tauchen
  auch in der Liederliste des MIDImix auf (liegen ja in `~/Music`).

### Oberfläche ein-/ausblenden

- **MIDImix an/aus** (oben): blendet das Mischpult mit den 8 Lied-Spuren ein. Standard: aus.
  Wird der MIDImix im EDIT-Modus angefasst, blendet er sich automatisch ein.
- Der Editor erscheint immer direkt unter dem Gerät, zu dem die Auswahl gehört.

### MPK Mini – Tasten (Sounds)

1. EDIT an, eine Taste drücken, innerhalb von 3 s eine zweite Taste → das ist der **Bereich**
   (in der Oberfläche: Klick, dann Shift+Klick).
2. Einen Sound antippen: *Dark Pad, Rumble Bass, Acid Bass, Sub Bass, Pluck Arp, Glass Lead,
   Strings, Drone, Init* oder eigene Presets. *— stumm —* macht den Bereich still.
3. Darunter den Sound bearbeiten: Name, Oktave, Mono/Glide, Wellenformen und 23 Regler
   in den Gruppen Oszillator / Filter / Lautstärke / Bewegung / Effekte.
4. **Als eigenes Preset speichern** → taucht danach in der Sound-Liste auf.

Die farbige Leiste über der Tastatur zeigt, welcher Sound wo liegt. Bis zu 8 verschiedene
Sounds gleichzeitig. Standard: unter C4 *Rumble Bass*, ab C4 *Dark Pad*.

Regler: ziehen (hoch/rechts = mehr), Mausrad, **Shift** = fein, **Doppelklick** = Standardwert.

### MPK Mini – Pads (Drums & FX)

- EDIT an, Pad anschlagen → Sound antippen: Kick, Rumble, Snare, Clap, Hat zu, Hat offen,
  Crash, Tom, Rim, Shaker, Impact, Riser, Drop, Zap oder *aus*
- Pro Pad: Tune (±24 Halbtöne), Länge, Lautstärke, Hall, Delay
- Bank A / Bank B = 16 Pads

**Pads einlernen:** Weil der MPK je nach Programm andere Noten sendet (bei „FLStudio20“ z. B.
37, 36, 42, 54 …), lernt die App die Pads ein: oben **⟳ Pads einlernen** → immer das gelb
blinkende Pad anschlagen (Pad 1–8, dann am MPK BANK B drücken, Pad 1–8). Einzelnes Pad
korrigieren: Pad auswählen → **🎯 Note neu einlernen**.

### MPK Mini – Knobs K1–K8

- EDIT an, Knob drehen → festlegen, welchen Parameter er steuert
- Die Knobs wirken immer auf den **Sound, den du zuletzt gespielt hast**
- Standard: Cutoff, Resonanz, Env Menge, Attack, Release, Detune, Delay, Hall

### MPK Mini – Joystick

- links/rechts: Pitch Bend ±2 Halbtöne
- hoch: Modulation (Vibrato + Filter-Bewegung über den LFO des Sounds)

### MIDImix – 8 Song-Spuren

| MIDImix | Funktion |
|---|---|
| **REC ARM** (rot) | Lied der Spur **starten / stoppen** (Stop = zurück an den Anfang). LED leuchtet beim Abspielen |
| **MUTE** | Spur stumm, Lied läuft weiter. LED leuchtet, wenn stumm |
| **Fader 1–8** | Lautstärke der Spur |
| **MASTER** | Gesamtlautstärke (auch Synth und Pads) |
| **3 Knobs pro Spur** | Klang. Standard: oben **Hall**, Mitte **Echo**, unten **Filter** |
| **BANK ◀ / ▶** | voriges / nächstes Lied auf der *ausgewählten* Spur |
| **SOLO** | **● Behalten** (letzte 3 Minuten speichern) |

**Lied auf eine Spur legen:** EDIT an → an der Spur am MIDImix etwas bewegen (oder Spur im Bild
anklicken) → Lied aus der Liste antippen. Oder: Audiodatei ins Fenster ziehen.

Die Liste kommt aus dem Ordner `~/Music` (2 Unterordner-Ebenen tief, Ordner im Editor änderbar).

**Knob-Funktionen pro Spur** (im Spur-Editor umstellbar):

| Funktion | Bedeutung |
|---|---|
| Filter | Mitte = aus · links = dumpf (Tiefpass) · rechts = dünn (Hochpass) – DJ-Filter |
| Hall | links = trocken · rechts = großer Raum |
| Echo | links = aus · rechts = viel Echo |
| Bässe / Mitten / Höhen | Mitte = normal · ganz links = weg · rechts = bis +6 dB |

Außerdem im Spur-Editor: Start/Stop, **Endlos wiederholen**, Stumm, Fortschrittsbalken zum
Springen, *Spur leeren*.

### Kopfzeile

- **● Controller** – verbundene Geräte. Klick: Eingänge wählen, **Pads einlernen**, Audio-Status
- **MIDImix an/aus**
- **Oszilloskop** – zeigt das Ausgangssignal
- **Master** – Gesamtlautstärke
- **● Behalten** – letzte 3 Minuten speichern
- **■** – Panik: alle Synth-Töne und Pads sofort aus

**Tastatur-Kürzel:** `E` = EDIT · `R` = Behalten · `Esc` = Auswahl / Einlernen abbrechen

---

## Teil 2 – Wie es programmiert ist

### Technik

| Baustein | Crate | Zweck |
|---|---|---|
| Oberfläche | `eframe`/`egui` 0.37 | Immediate-Mode-GUI, nativ auf Wayland (`app_id = cinesynth`) |
| Audio-Ausgang | `cpal` 0.18 | ALSA → PipeWire, Puffer 256 Frames (Fallback: Standard) |
| MIDI | `midir` 0.11 | ALSA-Sequencer, läuft parallel zu Renoise |
| Lieder dekodieren | `symphonia` 0.6 | MP3, WAV, FLAC, OGG/Vorbis, AAC/M4A, ALAC … |
| Threads | `crossbeam-channel` | lock-freie Nachrichten zwischen den Threads |
| Speichern | `serde` + `toml` | `~/.config/cinesynth/config.toml` |

Keine DSP-Bibliothek: Oszillatoren, Filter, Hüllkurven, Drums, Delay und Hall sind selbst geschrieben.

### Dateien

```
cinesynth/
├── Cargo.toml
└── src/
    ├── main.rs    Oberfläche: App-Zustand, MPK-Bild, MIDImix-Bild, Editoren, Widgets
    ├── engine.rs  Audio-Engine: Synth-Stimmen, Drums, Song-Spuren, Delay, Hall, Tests
    ├── model.rs   Datenmodell + Config: Parameter, Presets, Pads, Spuren, MIDImix-Belegung
    ├── io.rs      MIDI-Eingang/-LEDs (midir) und Audio-Stream (cpal)
    ├── song.rs    Lieder laden (symphonia) und Ordner durchsuchen
    ├── rec.rs     Rückwärts-Rekorder: Ringpuffer, WAV- und MIDI-Datei schreiben
    └── theme.rs   Omarchy-Farben laden, egui-Stil, JetBrains-Mono-Schrift
```

### Threads und Datenfluss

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

### Rückwärts-Rekorder (`rec.rs`)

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
  MIDI **Format 1** mit Tempo-Spur (122 BPM, 4/4, 480 PPQ) + einer Spur je benutztem Kanal
  (Spurname = Soundname). Drum-Noten bekommen eine Länge von 1/16. Noten, die beim Speichern
  noch gehalten werden, werden am Ende beendet. Selbst geschrieben, ohne Bibliothek.
- Speicherbedarf: 48 000 × 180 s × 2 Kanäle × 4 Byte ≈ 69 MB.

### Datenmodell (`model.rs`)

```rust
Config {
    sounds:      [Sound; 8],     // Synth-Patches
    keymap:      [i8; 128],      // MIDI-Note → Sound-Index (-1 = stumm)
    pads:        [Pad; 16],      // Drum-Sound, Tune, Länge, Level, Hall, Delay
    pad_notes:   [u8; 16],       // eingelernte Note je Pad
    pad_channel: u8,             // MIDI-Kanal der Pads (eingelernt, Standard 10)
    knobs:       [usize; 8],     // K1–K8 → Parameter-Index
    decks:       [Deck; 8],      // Song-Spuren: Pfad, Lautstärke, Mute, Loop, 3× (Fx, Wert)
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

### Audio-Engine (`engine.rs`)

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

- **Delay:** Ping-Pong, fest auf punktierte Achtel bei **122 BPM** (0,369 s), Rückkopplung
  mit Tiefpass-Dämpfung. Speist zusätzlich etwas in den Hall.
- **Hall:** Feedback-Delay-Network mit **8 Verzögerungsleitungen** (≈ 40–55 ms) und
  Householder-Matrix, davor 4 Allpässe zur Diffusion, Dämpfung pro Leitung.
  Rückkopplung 0,91 → Nachhall ca. 3 s (filmisch lang).
- **Master:** Summe × Master² × 1,5 → `tanh` (weiche Begrenzung, nie hartes Clipping).

### MIDI-Belegung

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
| BANK L / R, SOLO | Note 25 / 26, 27 |

LEDs: Die App sendet Note On mit Anschlag 127/0 auf dieselben Noten zurück (`Midi::led`,
nur bei Änderung). **Hinweis:** Die MIDImix-Belegung wurde noch nicht am echten Gerät
geprüft. Wenn etwas nicht reagiert, mit `aseqdump -p "MIDI Mix"` nachsehen und die Tabellen
in `model.rs` anpassen.

### Oberfläche (`main.rs`)

- **Immediate Mode:** Jeder Frame zeichnet alles neu aus dem Zustand (`App`). Die Geräte-Bilder
  werden mit dem `Painter` aus Rechtecken, Kreisen und Linien gezeichnet. Positionen sind
  relativ zur Breite (z. B. `r(0.19, 0.06, 0.585, 0.50)`), dadurch skaliert alles mit dem Fenster.
  Klickflächen über `ui.interact(rect, id, Sense)`.
- **Auswahl** `Sel = None | Pad | Keys{lo,hi} | Knob | Joy | Deck`. Der Editor wird unter dem
  Gerät angezeigt, zu dem die Auswahl gehört, und automatisch ins Bild gescrollt.
- **Eigene Widgets:** `knob()` (Drehregler mit Bogen), `chip()` (Auswahl-Kachel),
  `draw_knob()`, `card()`.
- **Theme:** `theme.rs` liest `~/.local/state/omarchy/current/theme/colors.toml`, prüft jede
  Sekunde, ob die Datei geändert wurde (Theme-Wechsel in Omarchy → App färbt sich sofort um).
  Jede Sound-Spur hat eine Theme-Farbe (`sound_color`). Schrift: JetBrains Mono Nerd Font.
- Neuzeichnen: alle 33 ms (Oszilloskop) und sofort bei jedem MIDI-Ereignis.

### Bauen, Installieren, Testen

```bash
cd ~/Work/musik/cineAlp/cinesynth
cargo build --release                 # Binary: target/release/cinesynth
cargo test  --release -- --nocapture  # Tests mit Pegel-Ausgabe

# installieren (cp+mv, damit es auch geht, während die App läuft)
cp target/release/cinesynth ~/.local/bin/cinesynth.new
mv -f ~/.local/bin/cinesynth.new ~/.local/bin/cinesynth
```

Launcher-Eintrag: `~/.local/share/applications/cinesynth.desktop`.

**Tests (`cargo test`):**

- `presets_and_pads_sound` – rendert jedes Preset (Akkord, 1,5 s) und jeden Pad-Sound,
  prüft: keine NaN/Inf, nicht stumm, gibt Peak/RMS aus (damit wurden die Lautstärken angeglichen)
- `deck_plays_files` – lädt echte Dateien und spielt sie über eine Spur mit Hall/Filter ab:
  `CINESYNTH_TEST_SONGS="a.wav:b.mp3:c.flac" cargo test --release deck -- --nocapture`
- `save_take_roundtrip` (rec.rs) und `engine_records_take` (engine.rs) – Engine spielt Pad + zwei
  Sounds, Rekorder speichert; prüft Länge, Notenzahl, gültige WAV/MIDI-Header
- `migrate_user_config` – prüft das Laden/Umstellen einer echten Config:
  `CINESYNTH_TEST_CFG=~/.config/cinesynth/config.toml cargo test --release migrate -- --nocapture`

**Fehlersuche MIDI:**

```bash
aconnect -l                    # wer ist mit wem verbunden
aseqdump -p "MPK mini 3"       # was sendet der MPK wirklich
aseqdump -p "MIDI Mix"         # was sendet der MIDImix
```

### Bekannte Grenzen / Ideen

- Delay-Tempo fest 122 BPM, kein Tap-Tempo/Sync zum Lied
- Lieder werden komplett in den Speicher geladen (8 lange Lieder ≈ 400 MB)
- Rekorder: Knob-Bewegungen werden nicht ins MIDI geschrieben (nur Noten); Tempo der MIDI-Datei fest 122 BPM
- Noch keine automatische `.xrns`-Erzeugung (MIDI-Datei in Renoise ziehen geht)
- Hardware-Knobs springen sofort auf ihren Wert (kein „Pickup“)
- Läuft Renoise parallel mit einem aktiven Instrument, klingt der MPK doppelt

### Entstehung (Kurzprotokoll)

1. Surge XT, ZynAddSubFX und Yoshimi ausprobiert. Unter Hyprland waren sie schlecht bedienbar
   bzw. sahen nicht gut aus → eigener Synth.
2. Wunsch: super einfach, Controller sichtbar, EDIT-Taste → EDIT-Modus mit Geräte-Bild gebaut.
3. Pads lagen falsch: Mitschnitt mit `aseqdump` zeigte, dass das MPK-Programm „FLStudio20“
   verstreute Noten sendet → Einlern-Modus + Schutz gegen Doppel-Anschläge.
4. Foto vom Gerät: PAD 1–4 = untere Reihe → Ansicht korrigiert, eingelernte Daten automatisch umgestellt.
5. MIDImix als 8-Spur-Song-Mixer mit LEDs ergänzt.
6. Rückwärts-Rekorder („● Behalten“) eingebaut, Oberfläche aufgeräumt, MIDImix ein-/ausblendbar.
