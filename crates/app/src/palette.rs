//! Colours for the light theme and the person's own theme. Text, icons and status colours
//! are worked out from the chosen ones, so they stay readable whatever was picked.

/// Window background, panels and accent of the light theme.
pub const LIGHT: (u32, u32, u32) = (0xf4f6f9, 0xffffff, 0x0d9488);

/// WCAG AA for normal text.
const TEXT_MIN: f64 = 4.5;
/// Higher for the accent and status colours: they also sit on a faint tint of themselves.
const TINTED_MIN: f64 = 5.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Light text on dark colours.
    pub dark: bool,
    pub bg: u32,
    pub panel: u32,
    pub raised: u32,
    pub dock: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub on_accent: u32,
    pub primary_hover: u32,
    pub on_primary: u32,
    pub warn: u32,
    pub danger: u32,
    pub on_danger: u32,
    pub ok: u32,
}

fn luminance(rgb: u32) -> f64 {
    let c = |shift: u32| {
        let v = f64::from((rgb >> shift) & 0xff) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0)
}

/// WCAG contrast ratio, 1 to 21.
pub fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    a.max(b) / a.min(b)
}

fn mix(a: u32, b: u32, amount: f64) -> u32 {
    let c = |shift: u32| {
        let (a, b) = (f64::from((a >> shift) & 0xff), f64::from((b >> shift) & 0xff));
        ((a + (b - a) * amount).round() as u32) << shift
    };
    c(16) | c(8) | c(0)
}

/// `color`, moved towards `end` only as far as it takes to reach `min` contrast with all of `against`.
fn pull(color: u32, end: u32, against: &[u32], min: f64) -> u32 {
    (0..20)
        .map(|step| mix(color, end, f64::from(step) / 20.0))
        .find(|c| against.iter().all(|a| contrast(*c, *a) >= min))
        .unwrap_or(end)
}

/// Black or white, whichever reads better on `rgb`. Never below 4.5.
fn ink_on(rgb: u32) -> u32 {
    if contrast(0x000000, rgb) >= contrast(0xffffff, rgb) { 0x000000 } else { 0xffffff }
}

pub fn build(bg: u32, panel: u32, accent: u32, dock_tint: Option<u32>) -> Palette {
    let ink = ink_on(bg);
    let dark = ink == 0xffffff;
    // The background is kept as picked. Other surfaces move away from the text colour if they
    // must, so one text colour works on all of them.
    let surface = |c: u32| pull(c, ink ^ 0xffffff, &[ink], TINTED_MIN);
    let panel = surface(panel);
    let raised = surface(mix(panel, ink, if dark { 0.1 } else { 0.07 }));
    let dock = dock_tint.map_or(panel, |t| surface(mix(panel, t, if dark { 0.3 } else { 0.24 })));

    let all = [bg, panel, raised, dock];
    let readable = |c: u32, min: f64| pull(c, ink, &all, min);
    let text = readable(if dark { 0xeef0f5 } else { 0x0f172a }, 7.0);
    let accent = readable(accent, TINTED_MIN);
    let danger = readable(0xe5484d, TINTED_MIN);
    Palette {
        dark,
        bg,
        panel,
        raised,
        dock,
        text,
        muted: readable(mix(text, bg, 0.3), TINTED_MIN),
        faint: readable(mix(text, bg, 0.45), TEXT_MIN),
        accent,
        accent_hover: mix(accent, ink, 0.15),
        on_accent: ink_on(accent),
        primary_hover: mix(text, bg, 0.12),
        on_primary: ink ^ 0xffffff,
        warn: readable(0xe5a93c, TINTED_MIN),
        danger,
        on_danger: ink_on(danger),
        ok: readable(if dark { 0x4cc38a } else { 0x15803d }, TINTED_MIN),
    }
}

/// `#1a2b3c` or `1a2b3c`.
pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim();
    let digits = s.strip_prefix('#').unwrap_or(s);
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_readable(p: &Palette) {
        for surface in [p.bg, p.panel, p.raised, p.dock] {
            for (name, c) in [
                ("text", p.text),
                ("muted", p.muted),
                ("faint", p.faint),
                ("accent", p.accent),
                ("warn", p.warn),
                ("danger", p.danger),
                ("ok", p.ok),
            ] {
                let ratio = contrast(c, surface);
                assert!(ratio >= TEXT_MIN, "{name} {c:06x} on {surface:06x} is {ratio:.2}: {p:06x?}");
            }
        }
        for (on, under) in [(p.on_accent, p.accent), (p.on_danger, p.danger), (p.on_primary, p.text), (p.on_primary, p.primary_hover)] {
            assert!(contrast(on, under) >= TEXT_MIN, "{on:06x} on {under:06x}: {p:06x?}");
        }
    }

    #[test]
    fn light_theme_is_readable_with_every_dock_colour() {
        let tints = crate::view::TINTS.iter().map(|t| Some(t.2)).chain([None]);
        for tint in tints {
            let p = build(LIGHT.0, LIGHT.1, LIGHT.2, tint);
            assert!(!p.dark);
            assert_eq!((p.bg, p.panel), (LIGHT.0, LIGHT.1));
            assert_readable(&p);
            // Status pills put the colour on a 12% tint of itself.
            for c in [p.accent, p.warn, p.danger, p.ok, p.muted] {
                assert!(contrast(c, mix(p.panel, c, 0.12)) >= TEXT_MIN, "{c:06x} pill");
            }
        }
    }

    #[test]
    fn any_colours_the_person_picks_are_readable() {
        const LEVELS: [u32; 6] = [0x00, 0x40, 0x75, 0x80, 0xc0, 0xff];
        let grid: Vec<u32> = (0..216).map(|i| LEVELS[i / 36] << 16 | LEVELS[i / 6 % 6] << 8 | LEVELS[i % 6]).collect();
        for &bg in &grid {
            for &other in grid.iter().step_by(7) {
                assert_readable(&build(bg, other, other ^ 0x00ff00, Some(other)));
            }
        }
    }

    #[test]
    fn hex_colours() {
        assert_eq!(parse_hex("#F3efe6"), Some(0xf3efe6));
        assert_eq!(parse_hex(" 0b0e15 "), Some(0x0b0e15));
        for bad in ["", "#fff", "#12345", "#1234567", "+12345", "zzzzzz", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
