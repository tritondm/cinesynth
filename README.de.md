# cinesynth

🇬🇧 [English](README.md) · 🇩🇪 **Deutsch**

Ein eigener Synthesizer + Song-Mixer für **zwei günstige Akai-Controller: MPK Mini MK3 und MIDImix**,
als native Desktop-App in Rust für Linux und Windows. Läuft ohne DAW,
die Farben kommen live aus dem Desktop-Theme.

![cinesynth mit laufendem Beat](docs/screenshots/main.png)

> ### ⚠️ Nur für diese zwei Controller gebaut
>
> cinesynth ist **ausschließlich** für den **Akai MPK Mini MK3** und den **Akai MIDImix** gemacht,
> zwei kleine, günstige Controller. Die App zeichnet genau diese Geräte, und Belegung, LEDs und
> Aufbau folgen deren Werkseinstellungen. Andere MIDI-Keyboards kann man im Geräte-Menü
> einschalten, sie spielen dann Noten, aber Pads, Knobs und Mischpult passen sehr wahrscheinlich nicht.

- **MPK Mini** → spielt Synth-Sounds (Tasten) und Drums/FX (Pads)
- **MIDImix** → 8 Spuren, auf jeder liegt ein Lied (MP3/WAV/FLAC/OGG/M4A) oder ein live aufgenommener **Loop**, dazu Lautstärke, Start/Stop und 3 Klang-Knobs
- **Looper**: 1–8 Takte vom MPK im Takt zum Beat aufnehmen, Overdub, Loops auf mehreren Spuren stapeln.
  **Noten-Loops** zeigen im Raster, was du gespielt hast: Noten ändern oder einen Loop ganz ohne Spielen zusammenklicken
- Beide Controller sind in der Oberfläche **als Bild** zu sehen und leuchten mit
- **EDIT-Modus**: am echten Gerät anfassen, was man ändern will → direkt programmieren
- **● Behalten**: die App hört immer mit – ein Klick speichert die letzten 3 Minuten als WAV + MIDI
- **▶ Beat**: fertiger Rhythmus auf Knopfdruck (Leertaste), einfach dazu spielen
- **EN / DE**: Oberfläche auf Englisch (Standard) oder Deutsch (Knopf neben dem App-Namen)
- **🎲 Würfel** für Sounds, Pads und Beats · alle Regler mit Alltagsnamen und Erklärung beim Drüberfahren

---

## Teil 1 – Bedienung

### Installieren

Downloads gibt es auf der [Releases-Seite](https://github.com/tritondm/cinesynth/releases).

- **Arch Linux:** über das signierte pacman-Repo, Updates kommen dann mit `pacman -Syu`:

  ```sh
  curl -sL https://github.com/tritondm/cinesynth/releases/download/repo/cinesynth.asc | sudo pacman-key --add -
  sudo pacman-key --lsign-key A10B870FE8DD23BC844E4BD5215068BDC0E1B434
  printf '\n[cinesynth]\nServer = https://github.com/tritondm/cinesynth/releases/download/repo\n' | sudo tee -a /etc/pacman.conf
  sudo pacman -Sy cinesynth
  ```

  Fingerabdruck des Schlüssels: `A10B870FE8DD23BC844E4BD5215068BDC0E1B434`. Vor dem Vertrauen prüfen,
  dass `pacman-key --finger A10B870FE8DD23BC844E4BD5215068BDC0E1B434` genau diesen anzeigt.
  Oder das Paket von der Releases-Seite laden: `sudo pacman -U cinesynth-*-x86_64.pkg.tar.zst`.
  Oder selbst bauen: `cd packaging/arch && CINESYNTH_SRC="$PWD/../.." makepkg -si`
- **Windows 10/11** (64 Bit): `cinesynth-*-windows-x86_64.zip` entpacken und `cinesynth.exe` starten.
  Einstellungen liegen in `%APPDATA%\cinesynth`, Aufnahmen in `Musik\cinesynth-aufnahmen`.
  Andere Musik-Programme vorher schließen: Unter Windows kann immer nur ein Programm ein MIDI-Gerät öffnen.
  Windows warnt beim ersten Start eventuell vor einem „unbekannten Herausgeber“, weil die exe nicht
  signiert ist: *Weitere Informationen → Trotzdem ausführen*.
- **Aus dem Quellcode:** `cargo build --release`, dann `./target/release/cinesynth`
- **Deinstallieren:** Arch: `sudo pacman -R cinesynth` (danach bei Bedarf die `[cinesynth]`-Zeilen aus
  `/etc/pacman.conf` löschen). Windows: Ordner löschen. Einstellungen bleiben in `~/.config/cinesynth`
  bzw. `%APPDATA%\cinesynth`, Aufnahmen in `cinesynth-aufnahmen`.

### Starten

- App-Launcher → **cinesynth**
- oder im Terminal: `cinesynth`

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

![EDIT-Modus: Tastenbereich gewählt, Sound aussuchen](docs/screenshots/edit-keys.png)

### ▶ Beat – einfach dazu spielen

Unter dem MPK-Bild liegt die **Beat-Leiste**:

- **▶ Beat starten** oder **Leertaste** → ein fertiger Rhythmus läuft
- Stil antippen – oder **🎲** für einen zufälligen. Antippen startet den Beat auch gleich:

| Stil | Takte | Charakter |
|---|---|---|
| **Deep Techno** | 1 | warm, rollendes Rumble zwischen den Kicks (120–126 BPM) |
| **Rolling** | 1 | Rumble rollt nach jedem Kick zweimal nach, treibend (124–130) |
| **Cinematic** | 4 | Impact + Crash am Anfang, Riser baut auf, Tom-Wirbel am Ende (118–124) |
| **Hypnotisch** | 4 | Hats und Rims verändern sich langsam von Takt zu Takt (122–128) |
| **Trailer** | 4 | halbes Tempo, riesige Schläge wie im Kino-Trailer (100–120) |
| **Dunkler Puls** | 1 | nur schwerer Puls + leise Hats, für ruhige Stellen |
| **Breakdown** | 4 | ohne Kick, Riser + Snare-Wirbel → danach umschalten = Drop |
| Techno · Minimal · Breakbeat · Nur Kick | 1 | einfache Grund-Beats |
| **Tekk** | 4 | Hardtekk: harte Kick mit Bumm-Schwanz, Offbeat-Bass + offene Hats, Snare-Wirbel und Kick-Roll in jeden 4. Takt. Tempo auf 150–165 BPM stellen |
| **Tekk 2** | 4 | härter: verzerrte *Tekk Kick*, deren Bass bis zum nächsten Schlag durchknallt, Offbeat-Bass, Snare + Clap auf 2 und 4, Wirbel und Pause vor dem Drop. 170–180 BPM |

- Bei mehrtaktigen Beats zeigt „Takt 2/4“, wo man gerade ist.
- Mit den **Klang**-Reglern (zweite Zeile der Beat-Leiste) stellst du den Beat ein, egal welcher
  Stil läuft. Doppelklick auf einen Regler = Grundstellung, **Zurücksetzen** = alle zurück. Die Pads
  bleiben, wie sie sind.

  | Regler | links · Mitte · rechts |
  |---|---|
  | **Helligkeit** | dumpf und weich · normal · mehr Höhen, mehr Zisch |
  | **Härte** | sauber · … · harte, dreckige Verzerrung (für Tekk aufdrehen) |
  | **Tonhöhe** | alle Drums tiefer / höher, ±12 Halbtöne (tiefer = mehr Bass in der Kick) |
  | **Länge** | kurz und knackig · normal · lang und dröhnend |
  | **Hall** | trocken · wie der Stil gebaut ist · großer Raum |

  Für richtig harten Tekk: **Tekk 2**, 175 BPM, Härte auf ¾, Helligkeit etwas rechts, Länge etwas rechts.
- **Tempo** (60–180 BPM, Standard 122): mit **−/+**, Zahl ziehen/eintippen oder **Tap** (mehrmals im Takt
  klicken, z. B. passend zu einem Lied). Das Tempo gilt für Beat, Echo und die MIDI-Datei von „Behalten“.
- Die 16 Lichter zeigen, wo der Beat gerade ist (große Punkte = Schläge, grün = Kick)
- **Lautstärke**-Regler nur für den Beat. **■** oben (Panik) stoppt auch den Beat.
- **Beats auf Tasten legen:** EDIT an → Taste am MPK drücken → oben im Editor unter
  „Beat auf diese Taste legen“ einen Beat antippen (oder **■ Stopp**). Danach startet die Taste den Beat;
  läuft schon ein anderer, wird im Takt umgeschaltet; nochmal drücken = stoppen.
  **„Alle Beats + Stopp ab … verteilen“** legt jeden Beat auf eine eigene weiße Taste ab der gewählten Taste.
  Beat-Tasten sind grün, der laufende Beat leuchtet. **✕ kein Beat** macht wieder eine Sound-Taste daraus.
- Der Beat wird von **● Behalten** mit aufgenommen (im WAV und als Drums im MIDI).

### Hilfe beim Drüberfahren

Fährt man mit der Maus über einen Knopf, Regler, ein Pad oder die Tastatur, erscheint ein Satz,
was es macht. Die Regler heißen in Alltagssprache (in der Hilfe steht der Fachbegriff dabei):

| Name | Fachbegriff | | Name | Fachbegriff |
|---|---|---|---|---|
| Helligkeit | Cutoff | | Einblenden | Attack |
| Schärfe | Resonanz | | Abklingen | Decay |
| Dreck | Drive | | Halten | Sustain |
| Wah / Wah-Start / Wah-Länge | Filter-Hüllkurve | | Ausklingen | Release |
| 2. Stimme / 2. Höhe | Osc 2 Mix / Halbtöne | | Wabbeln / Wabbel-Tempo | LFO → Filter / LFO-Rate |
| Schwebung | Detune | | Gleiten | Glide |
| Tiefe | Sub-Oszillator | | Echo | Delay |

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
- Die MIDI-Datei hat das eingestellte **Tempo** (Standard 122 BPM) und beginnt genau mit der ersten Note (= Schlag 1 in Renoise).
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
2. Einen Sound antippen (oder **🎲 Zufall** = zufälliger, leicht abgewandelter Sound): *Dark Pad, Rumble Bass, Acid Bass, Sub Bass, Pluck Arp, Glass Lead,
   Strings, Drone, Init* oder eigene Presets. *— stumm —* macht den Bereich still.
3. Darunter den Sound bearbeiten: Name, Oktave, Mono/Glide, Wellenformen und 23 Regler
   in den Gruppen Oszillator / Filter / Lautstärke / Bewegung / Effekte.
4. **Als eigenes Preset speichern** → taucht danach in der Sound-Liste auf.

Die farbige Leiste über der Tastatur zeigt, welcher Sound wo liegt. Bis zu 8 verschiedene
Sounds gleichzeitig. Standard: unter C4 *Rumble Bass*, ab C4 *Dark Pad*.

Regler: ziehen (hoch/rechts = mehr), Mausrad, **Shift** = fein, **Doppelklick** = Standardwert.

### MPK Mini – Pads (Drums & FX)

![Pad-Editor](docs/screenshots/pads.png)

- EDIT an, Pad anschlagen → Sound antippen (oder **🎲 Zufall**): Kick, Rumble, Snare, Clap, Hat zu, Hat offen,
  Crash, Tom, Rim, Shaker, Impact, Riser, Drop, Zap, Tekk Kick oder *aus*
- Pro Pad: Tune (±24 Halbtöne), Länge, Lautstärke, Hall, Delay, **Härte** (Verzerrung, z. B. für eine Tekk Kick)
- Bank A / Bank B = 16 Pads

**Pads einlernen:** Weil der MPK je nach Programm andere Noten sendet (bei „FLStudio20“ z. B.
37, 36, 42, 54 …), lernt die App die Pads ein: oben **⟳ Pads einlernen** → immer das gelb
blinkende Pad anschlagen (Pad 1–8, dann am MPK BANK B drücken, Pad 1–8). Einzelnes Pad
korrigieren: Pad auswählen → **🎯 Note neu einlernen**.

### MPK Mini – Knobs K1–K8

- EDIT an, Knob drehen → festlegen, welchen Parameter er steuert
- Die Knobs wirken immer auf den **Sound, den du zuletzt gespielt hast**
- Standard: Helligkeit, Schärfe, Wah, Einblenden, Ausklingen, Schwebung, Echo, Hall

### MPK Mini – Joystick

- links/rechts: Pitch Bend ±2 Halbtöne
- hoch: Modulation (Vibrato + Filter-Bewegung über den LFO des Sounds)

### MIDImix – 8 Song-Spuren

![MIDImix mit Liedern auf den Spuren](docs/screenshots/midimix.png)

| MIDImix | Funktion |
|---|---|
| **REC ARM** (rot) | Lied der Spur **starten / stoppen** (Stop = zurück an den Anfang). LED leuchtet beim Abspielen |
| **MUTE** | Spur stumm, Lied läuft weiter. LED leuchtet, wenn stumm |
| **Fader 1–8** | Lautstärke der Spur |
| **MASTER** | Gesamtlautstärke (auch Synth und Pads) |
| **3 Knobs pro Spur** | Klang. Standard: oben **Hall**, Mitte **Echo**, unten **Filter** |
| **BANK ◀ / ▶** | voriges / nächstes Lied auf der *ausgewählten* Spur |
| **SOLO** | **● Behalten** (letzte 3 Minuten speichern, beim Loslassen von SOLO) · **SOLO halten + MUTE** löscht einen Loop |

Eine Spur kann auch eine **Loop-Spur** sein, siehe [Looper](#looper--loops-auf-den-midimix-spuren).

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

### Looper – Loops auf den MIDImix-Spuren

Jede MIDImix-Spur kann statt eines Lieds eine **Loop-Spur** sein. Was du am MPK spielst, wird
1, 2, 4 oder 8 Takte lang aufgenommen und wiederholt sich dann im Takt zum Beat. Danach kannst
du etwas dazu aufnehmen (**Overdub**) und mehrere Loops auf mehreren Spuren übereinanderlegen.

Es gibt zwei Arten Loops:

- **♫ Noten-Loop** (empfohlen): merkt sich, **welche Tasten und Pads** du spielst. Du siehst die
  Noten in einem Raster und kannst sie ändern oder einen Loop ganz ohne Spielen zusammenklicken.
- **∞ Klang-Loop**: nimmt den **Klang** auf wie ein Tonband, auch Knob-Drehungen. Die Noten kann
  man danach nicht mehr ändern.

#### Der ♫ Looper (Noten-Loops)

Oben in der Kopfzeile **♫ Looper** anklicken. Der Looper erscheint als eigene Karte, das
MIDImix-Bild braucht man dafür nicht. **+ Neuer Loop** legt einen Noten-Loop auf die nächste freie
Spur. Jeder Loop liegt trotzdem auf einer MIDImix-Spur (`Loop 3` = Spur 3). Fader, MUTE und
REC ARM gehen also weiter.

![Looper mit einem Noten-Loop: oben die Tasten, unten die Pads](docs/screenshots/loop-notes.png)

Das Raster: **Zeilen** = Tasten (oben hoch, unten tief), darunter die **Pads**. **Spalten** =
Sechzehntel. Die kräftigen Linien sind Takte (`1`, `2` …), die dünneren Schläge (`1.2`, `1.3` …).
Während der Loop läuft, wandert ein Strich mit.

| Im Raster | Was passiert |
|---|---|
| **Klick** auf eine freie Stelle | Note setzen (ein Sechzehntel oder so lang wie die zuletzt gezogene) |
| **Klick** auf eine Note (oder Rechtsklick) | Note weg |
| Note **ziehen** | verschieben (zeitlich und auf eine andere Taste / ein anderes Pad) |
| **Rechten Rand** einer Note ziehen | länger oder kürzer machen |
| Auf freier Stelle **ziehen** | Note setzen und gleich auf Länge ziehen |
| **Klick auf einen Namen** links | Taste / Pad anhören |
| **⊞ Gerade rücken** | schief gespielte Noten genau auf das Raster schieben |
| **↶ Rückgängig** / **Strg+Z** | letzte Änderung zurück (auch eine ganze Aufnahme-Runde) |

Aufnehmen geht wie unten beschrieben (● Aufnehmen oder REC ARM, auf die Eins warten, spielen).
Die Noten erscheinen dann im Raster. Gut zu wissen bei Noten-Loops:

- Sie folgen dem **Tempo**: BPM ändern, und der Loop bleibt im Takt.
- **Sound wechseln** (für einen Tastenbereich), und der Loop spielt sofort mit dem neuen Sound.
- **Knob-Drehungen werden nicht gemerkt**, nur Tasten und Pads (dafür gibt es den Klang-Loop).
- **■ Stop** behält die schon aufgenommenen Noten. **Löschen** (oder SOLO + MUTE) lässt sich mit ↶ zurückholen.
- Die **Länge** (1/2/4/8 Takte) lässt sich jederzeit ändern. Noten hinter dem Ende werden nur
  ausgeblendet, nicht gelöscht.
- Noten-Loops werden **gespeichert** und sind beim nächsten Start wieder da.

#### Loops aufnehmen (beide Arten)

![Looper: Spur 5 und 7 laufen, Spur 6 nimmt gerade auf](docs/screenshots/loop-record.png)

**Loop-Spur einrichten (einmal):** Spur auswählen (im MIDImix-Bild anklicken oder EDIT an →
Fader der Spur bewegen) → im Spur-Editor unter *Auf dieser Spur* **♫ Noten-Loop** oder
**∞ Klang-Loop** wählen (oder einfach **+ Neuer Loop** im ♫ Looper). Die
**Länge** (1, 2, 4 oder 8 Takte) daneben einstellen. Das wird gespeichert, z. B. Spur 1–4 bleiben
Lieder, Spur 5–8 sind Loops.

**Loop aufnehmen – Schritt für Schritt**

1. **▶ Beat starten** (Leertaste). Er ist dein Metronom, und nach seinem Tempo richtet sich die
   Loop-Länge. Ohne Beat geht es auch, dann startet die Aufnahme sofort.
2. **REC ARM** der Loop-Spur drücken. Die LED **blinkt**, im Bild steht `● … 3`: Die Aufnahme
   wartet auf die nächste **Eins** (Taktanfang) und zählt die Schläge herunter.
3. Auf der Eins **leuchtet** die LED: **jetzt spielen** (Tasten und Pads). Nach der eingestellten
   Länge hört die Aufnahme von selbst auf und der Loop läuft (`∞ PLAY`, grün).
4. **REC ARM** nochmal → **Overdub** (`⊕ DUB`, orange): Was du jetzt spielst, kommt Runde für
   Runde dazu. Wenn es passt, **REC ARM** noch einmal drücken.
5. Weitere Loops auf anderen Spuren aufnehmen. Jeder startet auf einer Eins, deshalb passen alle
   zusammen.

![Overdub auf Spur 6](docs/screenshots/loop-overdub.png)

| MIDImix (Loop-Spur) | Funktion |
|---|---|
| **REC ARM** | leer → aufnehmen (ab der nächsten Eins) · läuft → Overdub an/aus · gestoppt → auf der nächsten Eins wieder starten |
| **MUTE** | Loop stumm. Er läuft im Takt weiter, beim Einschalten ist er also sofort wieder im Takt |
| **Fader** | Lautstärke des Loops |
| **3 Knobs** | Klang wie bei Lied-Spuren (Hall, Echo, Filter, Bässe, Mitten, Höhen) |
| **SOLO halten + MUTE** | Loop **löschen** |
| **LED REC ARM** | blinkt = wartet auf die Eins · an = Aufnahme / Overdub · aus = läuft oder leer |

Im Spur-Editor gibt es dasselbe als Knöpfe, dazu **■ Stop** und **Löschen**, die Länge und einen
Fortschrittsbalken mit Taktstrichen.

**Gut zu wissen**

- Aufgenommen wird nur, was **du am MPK spielst** (Tasten + Pads), **nicht der Beat** und keine
  Lieder. Du kannst den Beat also stoppen oder wechseln, die Loops bleiben sauber.
- Jeder Sound behält **seinen Hall und sein Echo**: Die laufen live über den Loop, Fahnen werden
  am Loop-Ende nicht abgeschnitten.
- Wird der Beat gestartet, während Loops laufen, wartet er auf die nächste Eins und kommt im
  Takt dazu.
- Klang-Loops: Die Länge steht beim Aufnehmen fest. Ändert man danach das Tempo, werden sie nicht
  gedehnt (sie laufen dann neben dem Beat her). Also erst das Tempo einstellen. Noten-Loops
  folgen dem Tempo einfach.
- **■ (Panik)** stoppt alle Loops und den Beat. Der Inhalt bleibt, REC ARM startet sie wieder.
- **Klang-Loops** werden beim Beenden **nicht gespeichert** (Noten-Loops schon). **● Behalten**
  nimmt alles auf, was du hörst, auch die Loops, als WAV + MIDI (die Noten, die ein Noten-Loop
  abspielt, stehen nicht in der MIDI-Datei).

### Kopfzeile

- **EN / DE** – Sprache umschalten (English ↔ Deutsch, Standard: English), wird gespeichert
- **● Controller** – verbundene Geräte. Klick: Eingänge wählen, **Pads einlernen**, Audio-Status
- **♫ Looper an/aus** – eigener Looper-Bereich mit dem Noten-Raster, wird gespeichert
- **MIDImix an/aus**
- **Oszilloskop** – zeigt das Ausgangssignal
- **Master** – Gesamtlautstärke
- **● Behalten** – letzte 3 Minuten speichern
- **■** – Panik: alle Synth-Töne und Pads sofort aus

**Tastatur-Kürzel:** `Leertaste` = Beat an/aus · `E` = EDIT · `R` = Behalten · `Esc` = Auswahl / Einlernen abbrechen

---

## Teil 2 – Wie es programmiert ist

Aufbau, Threads, Audio-Engine, Datenmodell, MIDI-Belegung, Bauen & Testen: siehe **[FUNCTION.md](FUNCTION.md)**.

## Lizenz

[MIT](LICENSE)
