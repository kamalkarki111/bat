//! Two-color contrast mode and WCAG contrast-ratio helpers.
//!
//! Activated only when `--contrast FG BG` is passed; default bat behavior is unchanged.

use std::str::FromStr;

use syntect::highlighting::Color as SyntectColor;

/// Foreground and background colors for contrast mode (sRGB 0–255).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContrastColors {
    pub foreground: RgbColor,
    pub background: RgbColor,
}

/// Simple sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_syntect(self) -> SyntectColor {
        SyntectColor {
            r: self.r,
            g: self.g,
            b: self.b,
            a: 0xff,
        }
    }

    /// Relative luminance per WCAG 2.x (0.0 – 1.0).
    pub fn relative_luminance(self) -> f64 {
        fn channel(c: u8) -> f64 {
            let s = f64::from(c) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

impl ContrastColors {
    /// WCAG contrast ratio between foreground and background (1.0 – 21.0).
    pub fn contrast_ratio(self) -> f64 {
        let l1 = self.foreground.relative_luminance();
        let l2 = self.background.relative_luminance();
        let (lighter, darker) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Human-readable summary line printed after the file content.
    pub fn summary_line(self) -> String {
        let ratio = self.contrast_ratio();
        let level = if ratio >= 7.0 {
            "AAA (normal text)"
        } else if ratio >= 4.5 {
            "AA (normal text) / AAA (large text)"
        } else if ratio >= 3.0 {
            "AA (large text only)"
        } else {
            "fails WCAG AA"
        };
        format!(
            "Contrast ratio: {ratio:.2}:1 ({level}) — fg {} / bg {}",
            self.foreground, self.background
        )
    }
}

impl std::fmt::Display for RgbColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl FromStr for RgbColor {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_color_name(s)
    }
}

/// Parse a color name or `#RRGGBB` / `RRGGBB` hex value.
pub fn parse_color_name(name: &str) -> Result<RgbColor, String> {
    let key = name.trim().to_ascii_lowercase();
    if key.is_empty() {
        return Err("empty color name".into());
    }

    // Hex: #rgb, #rrggbb, or rrggbb
    if let Some(hex) = key.strip_prefix('#') {
        return parse_hex(hex).ok_or_else(|| format!("invalid hex color: {name}"));
    }
    if key.len() == 6 && key.chars().all(|c| c.is_ascii_hexdigit()) {
        return parse_hex(&key).ok_or_else(|| format!("invalid hex color: {name}"));
    }
    if key.len() == 3 && key.chars().all(|c| c.is_ascii_hexdigit()) {
        return parse_hex(&key).ok_or_else(|| format!("invalid hex color: {name}"));
    }

    match key.as_str() {
        "black" => Ok(RgbColor::new(0, 0, 0)),
        "white" => Ok(RgbColor::new(255, 255, 255)),
        "red" => Ok(RgbColor::new(255, 0, 0)),
        "green" => Ok(RgbColor::new(0, 128, 0)),
        "lime" => Ok(RgbColor::new(0, 255, 0)),
        "blue" => Ok(RgbColor::new(0, 0, 255)),
        "yellow" => Ok(RgbColor::new(255, 255, 0)),
        "cyan" | "aqua" => Ok(RgbColor::new(0, 255, 255)),
        "magenta" | "fuchsia" => Ok(RgbColor::new(255, 0, 255)),
        "gray" | "grey" => Ok(RgbColor::new(128, 128, 128)),
        "silver" => Ok(RgbColor::new(192, 192, 192)),
        "maroon" => Ok(RgbColor::new(128, 0, 0)),
        "olive" => Ok(RgbColor::new(128, 128, 0)),
        "navy" => Ok(RgbColor::new(0, 0, 128)),
        "teal" => Ok(RgbColor::new(0, 128, 128)),
        "purple" => Ok(RgbColor::new(128, 0, 128)),
        "orange" => Ok(RgbColor::new(255, 165, 0)),
        "pink" => Ok(RgbColor::new(255, 192, 203)),
        "brown" => Ok(RgbColor::new(165, 42, 42)),
        "darkgray" | "darkgrey" => Ok(RgbColor::new(64, 64, 64)),
        "lightgray" | "lightgrey" => Ok(RgbColor::new(211, 211, 211)),
        _ => Err(format!(
            "unknown color '{name}'. Use a name (e.g. white, black, red) or #RRGGBB hex"
        )),
    }
}

fn parse_hex(hex: &str) -> Option<RgbColor> {
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
            Some(RgbColor::new(r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(RgbColor::new(r, g, b))
        }
        _ => None,
    }
}

/// Build contrast colors from two CLI arguments (fg, bg).
pub fn contrast_from_names(fg: &str, bg: &str) -> Result<ContrastColors, String> {
    Ok(ContrastColors {
        foreground: parse_color_name(fg)?,
        background: parse_color_name(bg)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21() {
        let c = ContrastColors {
            foreground: RgbColor::new(0, 0, 0),
            background: RgbColor::new(255, 255, 255),
        };
        let ratio = c.contrast_ratio();
        assert!((ratio - 21.0).abs() < 0.01, "ratio was {ratio}");
    }

    #[test]
    fn parse_named_and_hex() {
        assert_eq!(parse_color_name("white").unwrap(), RgbColor::new(255, 255, 255));
        assert_eq!(parse_color_name("#000000").unwrap(), RgbColor::new(0, 0, 0));
        assert_eq!(parse_color_name("ff0000").unwrap(), RgbColor::new(255, 0, 0));
    }
}

