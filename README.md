# cinesynth

🇬🇧 **English** · 🇩🇪 [Deutsch](README.de.md)

A standalone synthesizer, drum machine and song mixer for **two cheap Akai MIDI controllers**,
written in Rust as a native desktop app for Linux and Windows. No DAW needed.
Colours follow the desktop theme live.

![cinesynth with the beat running](docs/screenshots/main.png)

> ### ⚠️ Made for exactly these two controllers
>
> cinesynth is built **only** for the **Akai MPK Mini MK3** (25 keys, 8 pads, 8 knobs, joystick)
> and the **Akai MIDImix** (8 faders, 24 knobs, buttons): two small, inexpensive controllers.
> The app draws these devices, lights up what you touch, and its mappings, LEDs and layout
> follow their factory defaults.
> Other MIDI keyboards can be switched on in the device menu and will play notes, but pads,
> knobs and the mixer will most likely not line up. There are no plans to support other hardware.

- **MPK Mini** → plays synth sounds (keys) and drums/FX (pads)
- **MIDImix** → 8 tracks, each holding a song (MP3/WAV/FLAC/OGG/M4A) or a **loop** you record live, with volume, start/stop and 3 tone knobs
- **Looper**: record 1–8 bars from the MPK in time with the beat, overdub, stack loops on several tracks.
  **Note loops** show what you played in a grid: change notes, or click a loop together without playing
- Both controllers are **drawn on screen** and light up as you play
- **EDIT mode**: touch what you want to change on the real device, then set it up right away
- **● Keep**: the app is always listening. One click saves the last 3 minutes as WAV + MIDI
- **▶ Beat**: a ready-made rhythm at the push of a button (space bar). Just play along
- **🎲 Dice** for sounds, pads and beats · every knob has an everyday name and a hover explanation
- **EN / DE**: English (default) or German interface (button next to the app name)

---

## Install

Downloads are on the [Releases page](https://github.com/tritondm/cinesynth/releases).

**Arch Linux** (and Arch-based distros) – signed pacman repository, updates come with `pacman -Syu`:

```sh
curl -sL https://github.com/tritondm/cinesynth/releases/download/repo/cinesynth.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key A10B870FE8DD23BC844E4BD5215068BDC0E1B434
printf '\n[cinesynth]\nServer = https://github.com/tritondm/cinesynth/releases/download/repo\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Sy cinesynth
```

The signing key's fingerprint is `A10B870FE8DD23BC844E4BD5215068BDC0E1B434`. Check that
`pacman-key --finger A10B870FE8DD23BC844E4BD5215068BDC0E1B434` shows exactly this before you trust it.

Or download the package from the Releases page and run `sudo pacman -U cinesynth-*-x86_64.pkg.tar.zst`.

Or build the package yourself from a checkout:

```sh
cd packaging/arch && CINESYNTH_SRC="$PWD/../.." makepkg -si
```

**Windows 10/11** (64-bit): unzip `cinesynth-*-windows-x86_64.zip` and start `cinesynth.exe`.
Settings are stored in `%APPDATA%\cinesynth`, recordings in `Music\cinesynth-aufnahmen`.
Close other music apps that use the controllers first: on Windows only one app at a time
can open a MIDI device. Windows may warn about an "unknown publisher" on first start, because the
exe is not code-signed: click *More info → Run anyway*.

**From source** (any platform with Rust):

```sh
cargo build --release
./target/release/cinesynth
```

**Uninstall:** Arch: `sudo pacman -R cinesynth` (then remove the `[cinesynth]` lines from
`/etc/pacman.conf` if you like). Windows: delete the folder. Your settings stay in
`~/.config/cinesynth` or `%APPDATA%\cinesynth`, your recordings in `cinesynth-aufnahmen`.

## Getting started

- Start **cinesynth** from your app launcher, or run `cinesynth` in a terminal

The app automatically connects every MIDI input with `MPK` or `MIDI Mix` in its name.
It rescans every 2 s, so devices plugged in later also connect. You can tick other inputs
on and off in the **● MPK mini 3, MIDI Mix** menu at the top.

When nothing is selected, the editor shows a short "LET'S GO – IN 4 STEPS" guide:
start the beat, play along on keys and pads, then **● Keep** what sounded good.

### The basic idea: EDIT

| Mode | What happens |
|---|---|
| **Play mode** (EDIT off) | the controllers only play, nothing changes |
| **EDIT on** (yellow frame) | whatever you touch on the real device is selected and shown in the editor below |

Toggle EDIT with the **EDIT** button in the MPK picture or the **E** key.
**Esc** clears the selection. Clicking in the window always selects, EDIT on or not.

Everything is **saved automatically** (1.5 s after the last change and when you quit).

![EDIT mode: a key range is selected, choose a sound](docs/screenshots/edit-keys.png)

---

## ▶ Beat – just play along

The **beat bar** sits below the MPK picture:

- **▶ Start beat** or the **space bar** → a ready-made rhythm plays
- Tap a style, or **🎲** for a random one. Tapping a style also starts the beat:

| Style | Bars | Character |
|---|---|---|
| **Deep Techno** | 1 | warm, rolling rumble between the kicks (120–126 BPM) |
| **Rolling** | 1 | the rumble rolls twice after every kick, driving (124–130) |
| **Cinematic** | 4 | impact + crash at the start, a riser builds up, tom roll at the end (118–124) |
| **Hypnotic** | 4 | hats and rims change slowly from bar to bar (122–128) |
| **Trailer** | 4 | half time, huge hits like a movie trailer (100–120) |
| **Dark Pulse** | 1 | just a heavy pulse + quiet hats, for calm parts |
| **Breakdown** | 4 | no kick, riser + snare roll → switch afterwards = drop |
| Techno · Minimal · Breakbeat · Kick Only | 1 | simple basic beats |
| **Tekk** | 4 | hardtekk: hard kick with a booming tail, offbeat bass + open hats, snare roll and kick roll into every 4th bar. Set the tempo to 150–165 BPM |
| **Tekk 2** | 4 | harder: distorted *Tekk Kick* whose bass slams through to the next hit, offbeat bass, snare + clap on 2 and 4, roll and a gap before the drop. 170–180 BPM |

- On multi-bar beats, "Bar 2/4" shows where you are.
- **Sound** knobs (second row of the beat bar) shape the beat, whatever style is playing.
  Double-click a knob for its default, **Reset** sets all of them back. The pads are not affected.

  | Knob | Left · centre · right |
  |---|---|
  | **Brightness** | muffled and soft · normal · more highs, more sizzle |
  | **Hardness** | clean · … · hard and dirty distortion (crank it for Tekk) |
  | **Pitch** | all drums lower / higher, ±12 semitones (lower = more bass in the kick) |
  | **Length** | short and tight · normal · long and booming |
  | **Reverb** | dry · as the style is built · big room |

  For a really hard Tekk: **Tekk 2**, 175 BPM, Hardness ¾, Brightness slightly right, Length slightly right.
- **Tempo** (60–180 BPM, default 122): use **−/+**, drag or type the number, or **Tap**
  (click several times in time, e.g. along with a song). The tempo applies to the beat,
  the echo and the MIDI file saved by "Keep".
- The 16 lights show where the beat is (big dots = beats, green = kick).
- The **volume** slider is for the beat only. **■** at the top (panic) stops the beat too.
- **Beats on keys:** EDIT on → press a key on the MPK → in the editor under
  "PUT A BEAT ON THIS KEY", tap a beat (or **■ Stop**). From then on the key starts that beat.
  If another one is running it switches over in time, and pressing again stops it.
  **"Spread all beats + stop onto the white keys from …"** puts every beat on its own white key.
  Beat keys are green and the running beat lights up. **✕ no beat** turns it back into a sound key.
- The beat is recorded by **● Keep** (in the WAV, and as drums in the MIDI file).

## Hover help

Hover over a button, knob, pad or the keyboard to see one sentence about what it does.
The knobs have everyday names, and the help shows the technical term too:

| Name | Technical term | | Name | Technical term |
|---|---|---|---|---|
| Brightness | Cutoff | | Fade In | Attack |
| Edge | Resonance | | Fade Down | Decay |
| Dirt | Drive | | Hold | Sustain |
| Wah / Wah Start / Wah Length | Filter envelope | | Fade Out | Release |
| 2nd Voice / 2nd Pitch | Osc 2 mix / semitones | | Wobble / Wobble Speed | LFO → filter / LFO rate |
| Shimmer | Detune | | Glide | Portamento |
| Depth | Sub oscillator | | Echo | Delay |

All volume controls (master, beat, MIDImix faders, pad and sound volume) use an audio taper
like a mixing desk: ¼ ≈ −30 dB, middle ≈ −12 dB, ¾ ≈ −1.5 dB, top = +6 dB. Tooltips show the dB value.

## ● Keep – record without thinking about recording first

The app **always** keeps the last **3 minutes** in memory (the sound *and* every note).
Found a good groove? Afterwards press:

- **● Keep** (red, top right) **or the R key** **or SOLO on the MIDImix**

Files are saved to `~/Music/cinesynth-aufnahmen/`:

| File | Contents | Use it for |
|---|---|---|
| `jam-DATE_TIME.wav` | exactly what you heard (incl. MIDImix songs, reverb, echo) | listening, as a sample in Renoise, on a MIDImix track |
| `jam-DATE_TIME.mid` | every note: one track per sound (named) + drums on channel 10 | drag into **Renoise** → edit notes, try other instruments |

- Silence at the start is cut off (if you started 40 s ago, the file is 40 s long), and
  1 s of reverb tail is kept at the end.
- The MIDI file uses the current **tempo** (default 122 BPM) and starts exactly on the first note (= beat 1 in Renoise).
- Pads are saved as General MIDI drums (kick 36, snare 38, clap 39, hat 42/46 …).
- After saving, a message with **Open folder** appears. The recordings also show up in the
  MIDImix song list (they live in `~/Music`).

---

## MPK Mini MK3

### Keys (sounds)

1. EDIT on, press a key, then a second key within 3 s → that is the **range**
   (in the window: click, then Shift+click).
2. Tap a sound (or **🎲 Random** for a random, slightly varied sound): *Dark Pad, Rumble Bass,
   Acid Bass, Sub Bass, Pluck Arp, Glass Lead, Strings, Drone, Init* or your own presets.
   *— muted —* silences the range.
3. Below that, edit the sound: name, octave, mono/glide, waveforms and 23 knobs
   in the groups Oscillator / Filter / Volume / Movement / Effects.
4. **Save as your own sound** → it then appears in the sound list.

The coloured bar above the keyboard shows which sound is where. Up to 8 different sounds
at once. Default: *Rumble Bass* below C4, *Dark Pad* from C4 up.

Knobs: drag (up/right = more), mouse wheel, **Shift** = fine, **double-click** = default value.

### Pads (drums & FX)

![Pad editor](docs/screenshots/pads.png)

- EDIT on, hit a pad → tap a sound (or **🎲 Random**): Kick, Rumble, Snare, Clap, Hat closed,
  Hat open, Crash, Tom, Rim, Shaker, Impact, Riser, Drop, Zap, Tekk Kick or *off*
- Per pad: pitch (±24 semitones), length, volume, reverb, delay, **hardness** (distortion, e.g. for a Tekk Kick)
- Bank A / Bank B = 16 pads

**Learning the pads:** the MPK sends different notes depending on its program (with
"FLStudio20", for example, 37, 36, 42, 54 …), so the app learns the pads: at the top,
**⟳ Learn pads** → always hit the pad that blinks yellow (pads 1–8, then press BANK B on the
MPK, pads 1–8). To fix a single pad: select it → **Re-learn note**.

### Knobs K1–K8

- EDIT on, turn a knob → choose which parameter it controls
- The knobs always affect the **sound you played last**
- Default: Brightness, Edge, Wah, Fade In, Fade Out, Shimmer, Echo, Reverb

### Joystick

- left/right: pitch bend ±2 semitones
- up: modulation (vibrato + filter movement via the sound's LFO)

---

## MIDImix – 8 song tracks

![MIDImix with songs on the tracks](docs/screenshots/midimix.png)

| MIDImix | Function |
|---|---|
| **REC ARM** (red) | **start / stop** the track's song (stop = back to the start). LED lights while playing |
| **MUTE** | mute the track, the song keeps running. LED lights while muted |
| **Faders 1–8** | track volume |
| **MASTER** | overall volume (synth and pads too) |
| **3 knobs per track** | tone. Default: top **Reverb**, middle **Echo**, bottom **Filter** |
| **BANK ◀ / ▶** | previous / next song on the *selected* track |
| **SOLO** | **● Keep** (save the last 3 minutes, when SOLO is released) · **hold SOLO + MUTE** clears a loop |

A track can also be a **loop track**: see [Looper](#looper--record-loops-on-the-midimix-tracks).

**Putting a song on a track:** EDIT on → move something on that track of the MIDImix (or
click the track in the picture) → tap a song in the list. Or drag an audio file into the window.

The list comes from `~/Music` (2 sub-folder levels deep; the folder can be changed in the editor).

**Knob functions per track** (changeable in the track editor):

| Function | Meaning |
|---|---|
| Filter | centre = off · left = muffled (low-pass) · right = thin (high-pass), a DJ filter |
| Reverb | left = dry · right = big room |
| Echo | left = off · right = lots of echo |
| Bass / Mids / Highs | centre = normal · far left = gone · right = up to +6 dB |

The track editor also has start/stop, **Loop forever**, mute, a progress bar for jumping, and
*Clear track*.

---

## Looper – record loops on the MIDImix tracks

Any MIDImix track can be a **loop track** instead of a song track. Play something on the MPK,
it gets recorded for 1, 2, 4 or 8 bars and then repeats in time with the beat. You can then
record more on top (**overdub**), and stack several loops on several tracks.

There are two kinds of loops:

- **♫ Note loop** (recommended): remembers **which keys and pads** you play. You see the notes in
  a grid and can change them, or click a loop together without playing at all.
- **∞ Audio loop**: records the **sound** like a tape, knob turns included. You can't change the
  notes afterwards.

### The ♫ Looper (note loops)

Click **♫ Looper** in the top bar. The looper opens as its own card. You don't need the MIDImix
picture for it. **+ New loop** puts a note loop on the next free track. Each loop still sits on a
MIDImix track (`Loop 3` = track 3), so its fader, MUTE and REC ARM keep working.

![Looper with a note loop: keys at the top, pads at the bottom](docs/screenshots/loop-notes.png)

The grid: **rows** = keys (high at the top, low at the bottom), below them the **pads**.
**Columns** = sixteenths; the bold lines are bars (`1`, `2` …), the thinner ones beats (`1.2`, `1.3` …).
A line runs across while the loop plays.

| In the grid | What happens |
|---|---|
| **Click** an empty spot | add a note (one sixteenth, or as long as the last one you stretched) |
| **Click** a note (or right-click) | remove it |
| **Drag** a note | move it (in time and to another key / pad) |
| **Drag the right edge** of a note | make it longer or shorter |
| **Drag** in an empty spot | add a note and pull it to length straight away |
| **Click a name** on the left | hear that key / pad |
| **⊞ Snap to grid** | moves notes that were played slightly off exactly onto the grid |
| **↶ Undo** / **Ctrl+Z** | take back the last change (also a whole recording pass) |

Recording works as described below (● Record or REC ARM, wait for the one, play). The notes then
show up in the grid. Good to know about note loops:

- They follow the **tempo**: change BPM and the loop stays on the beat.
- **Change the sound** of a key range and the loop plays with the new sound right away.
- **Knob turns are not recorded**, only keys and pads (for that, use an audio loop).
- **■ Stop** keeps the notes already recorded. **Clear** (or SOLO + MUTE) can be undone with ↶.
- **Length** (1/2/4/8 bars) can be changed at any time. Notes beyond the end are hidden, not deleted.
- Note loops are **saved** and are back the next time you start the app.

### Recording loops (both kinds)

![Looper: tracks 5 and 7 are playing, track 6 is recording](docs/screenshots/loop-record.png)

**Set up a loop track (once):** select the track (click it in the MIDImix picture, or EDIT on →
move its fader) → in the track editor under *On this track* choose **♫ Note loop** or
**∞ Audio loop** (or simply use **+ New loop** in the ♫ Looper). Pick the
**length** (1, 2, 4 or 8 bars). The choice is saved; for example, tracks 1–4 can stay songs and
tracks 5–8 can be loops.

**Recording a loop: step by step**

1. **▶ Start the beat** (space bar). It is your metronome, and the loop length follows its tempo.
   Without a beat the loop still works, and recording starts right away.
2. Press **REC ARM** on the loop track. The LED **blinks** and the button shows `● … 3`: the
   recording waits for the next **one** (the start of a bar) and counts the beats.
3. On the one the LED stays **lit**: **play now** (keys and pads). After the set length the
   recording stops by itself and the loop plays (`∞ PLAY`, green).
4. Press **REC ARM** again → **overdub** (`⊕ DUB`, orange): what you play now gets added to the
   loop, pass after pass. Press **REC ARM** once more when you are done.
5. Record more loops on other tracks. Each one starts on a one, so they all stay in time.

![Overdub on track 6](docs/screenshots/loop-overdub.png)

| MIDImix (loop track) | Function |
|---|---|
| **REC ARM** | empty → record (on the next one) · playing → overdub on/off · stopped → start again on the next one |
| **MUTE** | mute the loop. It keeps running in time, so unmuting brings it back on the beat |
| **Fader** | loop volume |
| **3 knobs** | tone, same as on song tracks (reverb, echo, filter, bass, mids, highs) |
| **hold SOLO + MUTE** | **clear** the loop |
| **REC ARM LED** | blinks = waiting for the one · lit = recording / overdub · off = playing or empty |

The track editor has the same functions as buttons, plus **■ Stop** and **Clear**, the length
and a progress bar with bar lines.

**Good to know**

- Only what **you play on the MPK** is recorded (keys + pads), **not the beat** and not songs.
  So you can stop the beat or switch its style, and the loops stay clean.
- Each sound keeps **its reverb and echo**: they run live over the loop, so tails don't get cut
  off at the loop end.
- If the beat is started while loops are playing, it waits for the next one and comes in on the
  beat.
- Audio loops: the length is fixed when you record. Changing the tempo afterwards does not stretch
  them (they drift away from the beat), so set the tempo first. Note loops just follow the tempo.
- **■ (panic)** stops all loops and the beat. The loops keep their content; REC ARM starts
  them again.
- **Audio loops** are **not saved** when you close the app, and their length doesn't follow a
  later tempo change (note loops do both). **● Keep** records everything you hear, loops
  included, as WAV + MIDI (notes of a note loop's playback are not in the MIDI file).

---

## Top bar

- **EN / DE**: switch language (English ↔ Deutsch), saved
- **● Controllers**: connected devices. Click: choose inputs, **Learn pads**, audio status
- **♫ Looper on/off**: the looper's own card with the note grid, saved
- **MIDImix on/off**: shows the mixer with the 8 song tracks (default: off;
  it appears by itself when you touch the MIDImix in EDIT mode)
- **Oscilloscope**: shows the output signal
- **Master**: overall volume
- **● Keep**: save the last 3 minutes
- **■**: panic, all synth notes, pads and the beat off immediately

**Keyboard shortcuts:** `Space` = beat on/off · `E` = EDIT · `R` = Keep · `Esc` = clear selection / cancel learning

---

## How it works

Architecture, threads, audio engine, data model, MIDI mapping, building & testing:
see **[FUNCTION.md](FUNCTION.md)** (in German).

## License

[MIT](LICENSE)
