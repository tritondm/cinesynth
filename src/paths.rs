//! Plattform-Unterschiede an einer Stelle: Ordner, Schriften, Ordner öffnen, Zeitstempel.
//! Linux ist das Hauptsystem, Windows wird mitgebaut.

use std::path::PathBuf;

/// Benutzerordner: $HOME (Linux) bzw. %USERPROFILE% (Windows)
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Ordner für die Einstellungen: ~/.config/cinesynth bzw. %APPDATA%\cinesynth
pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(a) = std::env::var_os("APPDATA") {
        return PathBuf::from(a).join("cinesynth");
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
        .join("cinesynth")
}

/// Musik-Ordner (Lieder für den MIDImix, Aufnahmen)
pub fn music_dir() -> PathBuf {
    home().join("Music")
}

/// Theme-Farben des Desktops (fehlt die Datei, gelten die Standardfarben)
pub fn theme_colors() -> PathBuf {
    home().join(".local/state/omarchy/current/theme/colors.toml")
}

/// Schrift-Kandidaten (normal, fett): die erste vorhandene wird genommen
pub fn font_candidates() -> &'static [(&'static str, &'static str)] {
    #[cfg(windows)]
    {
        &[
            ("C:\\Windows\\Fonts\\CascadiaMono.ttf", "C:\\Windows\\Fonts\\CascadiaMono.ttf"),
            ("C:\\Windows\\Fonts\\consola.ttf", "C:\\Windows\\Fonts\\consolab.ttf"),
        ]
    }
    #[cfg(not(windows))]
    {
        &[
            ("/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf", "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Bold.ttf"),
            ("/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf", "/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf"),
            ("/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf", "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Bold.ttf"),
        ]
    }
}

/// Ordner im Dateimanager öffnen
pub fn open_folder(p: &std::path::Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(p).spawn();
}

/// Zeitstempel für Dateinamen: 2026-11-29_09-56-00
pub fn timestamp() -> String {
    #[cfg(unix)]
    {
        // lokale Zeit über `date`, damit keine Zeit-Bibliothek nötig ist
        if let Some(s) = std::process::Command::new("date")
            .arg("+%Y-%m-%d_%H-%M-%S")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            return s;
        }
    }
    utc_timestamp()
}

/// Ersatz ohne `date` (Windows): UTC aus der Systemzeit
fn utc_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // Tage seit 1970 → Datum (Algorithmus von H. Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn utc_timestamp_format() {
        let s = super::utc_timestamp();
        assert_eq!(s.len(), 19, "{s}");
        assert!(s.starts_with("20"), "{s}");
    }
}
