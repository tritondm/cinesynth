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

Aufbau, Threads, Audio-Engine, Datenmodell, MIDI-Belegung, Bauen & Testen: siehe **[FUNCTION.md](FUNCTION.md)**.
