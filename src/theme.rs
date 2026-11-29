//! Farben live aus dem aktuellen Desktop-Theme.
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color32,
    pub bg_dark: Color32,
    pub bg_darker: Color32,
    pub bg_light: Color32,
    pub fg: Color32,
    pub fg_dim: Color32,
    pub fg_light: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub muted: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub orange: Color32,
    pub green: Color32,
    pub cyan: Color32,
    pub blue: Color32,
    pub magenta: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        let h = |s| hex(s).unwrap();
        Theme {
            dark: true,
            bg: h("#060B1E"),
            bg_dark: h("#040816"),
            bg_darker: h("#030610"),
            bg_light: h("#131a3a"),
            fg: h("#ffcead"),
            fg_dim: h("#6d7db6"),
            fg_light: h("#c9b8a6"),
            accent: h("#7d82d9"),
            selection: h("#252e56"),
            muted: h("#6d7db6"),
            red: h("#ED5B5A"),
            yellow: h("#E9BB4F"),
            orange: h("#eb8b54"),
            green: h("#92a593"),
            cyan: h("#a3bfd1"),
            blue: h("#7d82d9"),
            magenta: h("#c89dc1"),
        }
    }
}

fn hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() < 6 {
        return None;
    }
    let v = u32::from_str_radix(&s[..6], 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn path() -> PathBuf {
    crate::paths::theme_colors()
}

pub fn mtime() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

pub fn load() -> Theme {
    let mut t = Theme::default();
    let Ok(s) = std::fs::read_to_string(path()) else { return t };
    let Ok(tab) = s.parse::<toml::Table>() else { return t };
    let get = |k: &str| tab.get(k).and_then(|v| v.as_str()).and_then(hex);
    let set = |dst: &mut Color32, k: &str| {
        if let Some(c) = get(k) {
            *dst = c;
        }
    };
    set(&mut t.bg, "background");
    set(&mut t.bg_dark, "dark_background");
    set(&mut t.bg_darker, "darker_background");
    set(&mut t.bg_light, "lighter_background");
    set(&mut t.fg, "foreground");
    set(&mut t.fg_dim, "dark_foreground");
    set(&mut t.fg_light, "light_foreground");
    set(&mut t.accent, "accent");
    set(&mut t.selection, "selection");
    set(&mut t.muted, "muted");
    set(&mut t.red, "red");
    set(&mut t.yellow, "yellow");
    set(&mut t.orange, "orange");
    set(&mut t.green, "green");
    set(&mut t.cyan, "cyan");
    set(&mut t.blue, "blue");
    set(&mut t.magenta, "magenta");
    t.dark = tab.get("mode").and_then(|v| v.as_str()) != Some("light");
    t
}

impl Theme {
    /// Farbe je Sound-Slot.
    pub fn sound_color(&self, i: usize) -> Color32 {
        [self.accent, self.magenta, self.cyan, self.orange, self.green, self.yellow, self.red, self.fg_light][i % 8]
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = self.bg;
        v.window_fill = self.bg_dark;
        v.extreme_bg_color = self.bg_darker;
        v.faint_bg_color = self.bg_light;
        v.override_text_color = Some(self.fg);
        v.selection.bg_fill = self.selection;
        v.selection.stroke = Stroke::new(1.0, self.accent);
        v.hyperlink_color = self.accent;
        let r = CornerRadius::same(6);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = self.bg;
        w.noninteractive.weak_bg_fill = self.bg;
        w.noninteractive.bg_stroke = Stroke::new(1.0, self.bg_light);
        w.noninteractive.fg_stroke = Stroke::new(1.0, self.fg);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = self.bg_light;
        w.inactive.weak_bg_fill = self.bg_light;
        w.inactive.bg_stroke = Stroke::new(1.0, self.bg_light);
        w.inactive.fg_stroke = Stroke::new(1.0, self.fg);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = self.selection;
        w.hovered.weak_bg_fill = self.selection;
        w.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        w.hovered.fg_stroke = Stroke::new(1.0, self.fg);
        w.hovered.corner_radius = r;
        w.active.bg_fill = self.accent;
        w.active.weak_bg_fill = self.accent;
        w.active.bg_stroke = Stroke::new(1.0, self.accent);
        w.active.fg_stroke = Stroke::new(1.0, self.bg);
        w.active.corner_radius = r;
        w.open = w.hovered;
        ctx.set_visuals(v);
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // erste vorhandene Schrift nehmen (Linux: JetBrains Mono, Windows: Cascadia/Consolas),
    // sonst bleibt die eingebaute egui-Schrift
    let mut ok = false;
    for &(reg, bold) in crate::paths::font_candidates() {
        let Ok(bytes) = std::fs::read(reg) else { continue };
        fonts.font_data.insert("jbm".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        if let Ok(b) = std::fs::read(bold) {
            fonts.font_data.insert("jbm-bold".into(), std::sync::Arc::new(egui::FontData::from_owned(b)));
        }
        ok = true;
        break;
    }
    if ok {
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().insert(0, "jbm".into());
        }
        if fonts.font_data.contains_key("jbm-bold") {
            fonts.families.insert(egui::FontFamily::Name("bold".into()), vec!["jbm-bold".into(), "jbm".into()]);
        }
    }
    if !fonts.families.contains_key(&egui::FontFamily::Name("bold".into())) {
        let p = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts.families.insert(egui::FontFamily::Name("bold".into()), p);
    }
    ctx.set_fonts(fonts);
}
