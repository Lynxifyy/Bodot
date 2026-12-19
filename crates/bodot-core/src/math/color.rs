//! `Color` mirroring `core/math/color.*` and the generated named color table.

use super::named_colors::NAMED_COLORS;
use super::{clamp, is_equal_approx, lerp, real};

/// RGBA color with float components in the 0..1 range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: real,
    pub g: real,
    pub b: real,
    pub a: real,
}

impl Default for Color {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 1.0)
    }
}

impl std::hash::Hash for Color {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.r.to_bits().hash(state);
        self.g.to_bits().hash(state);
        self.b.to_bits().hash(state);
        self.a.to_bits().hash(state);
    }
}

impl Color {
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const GREEN: Color = Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 };
    pub const BLUE: Color = Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 };
    pub const YELLOW: Color = Color { r: 1.0, g: 1.0, b: 0.0, a: 1.0 };
    pub const CYAN: Color = Color { r: 0.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const MAGENTA: Color = Color { r: 1.0, g: 0.0, b: 1.0, a: 1.0 };
    pub const TRANSPARENT: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.0 };
    pub const GRAY: Color = Color { r: 0.5, g: 0.5, b: 0.5, a: 1.0 };

    pub const fn new(r: real, g: real, b: real, a: real) -> Self {
        Self { r, g, b, a }
    }

    /// Builds a color from packed `0xRRGGBBAA` (`Color::hex`).
    pub const fn hex(rgba: u32) -> Self {
        Self {
            r: ((rgba >> 24) & 0xFF) as real / 255.0,
            g: ((rgba >> 16) & 0xFF) as real / 255.0,
            b: ((rgba >> 8) & 0xFF) as real / 255.0,
            a: (rgba & 0xFF) as real / 255.0,
        }
    }

    pub fn from_rgba8(r8: i64, g8: i64, b8: i64, a8: i64) -> Self {
        Self::new(r8 as real / 255.0, g8 as real / 255.0, b8 as real / 255.0, a8 as real / 255.0)
    }

    /// `Color::from_rgbe9995`: shared-exponent HDR encoding.
    pub fn from_rgbe9995(rgbe: u32) -> Self {
        let r = (rgbe & 0x1ff) as real;
        let g = ((rgbe >> 9) & 0x1ff) as real;
        let b = ((rgbe >> 18) & 0x1ff) as real;
        let e = ((rgbe >> 27) & 0x1f) as real;
        let m = 2.0f32.powf(e - 15.0 - 9.0);
        Self::new(r * m, g * m, b * m, 1.0)
    }

    pub fn from_hsv(h: real, s: real, v: real, alpha: real) -> Self {
        let mut c = Self::new(0.0, 0.0, 0.0, alpha);
        c.set_hsv(h, s, v, alpha);
        c
    }

    pub fn set_hsv(&mut self, h: real, s: real, v: real, alpha: real) {
        let h = super::fposmod(h as f64, 1.0) as real;
        let s = clamp(s, 0.0, 1.0);
        let v = clamp(v, 0.0, 1.0);
        if s == 0.0 {
            self.r = v;
            self.g = v;
            self.b = v;
        } else {
            let hue = h * 6.0;
            let i = hue as i32;
            let f = hue - i as real;
            let p = v * (1.0 - s);
            let q = v * (1.0 - s * f);
            let t = v * (1.0 - s * (1.0 - f));
            let (r, g, b) = match i {
                0 => (v, t, p),
                1 => (q, v, p),
                2 => (p, v, t),
                3 => (p, q, v),
                4 => (t, p, v),
                5 => (v, p, q),
                _ => (v, t, p),
            };
            self.r = r;
            self.g = g;
            self.b = b;
        }
        self.a = alpha;
    }

    pub fn get_h(&self) -> real {
        let min = self.r.min(self.g).min(self.b);
        let max = self.r.max(self.g).max(self.b);
        let delta = max - min;
        if delta == 0.0 {
            return 0.0;
        }
        let mut h = if self.r == max {
            (self.g - self.b) / delta
        } else if self.g == max {
            2.0 + (self.b - self.r) / delta
        } else {
            4.0 + (self.r - self.g) / delta
        };
        h /= 6.0;
        if h < 0.0 {
            h += 1.0;
        }
        h
    }

    pub fn get_s(&self) -> real {
        let min = self.r.min(self.g).min(self.b);
        let max = self.r.max(self.g).max(self.b);
        if max != 0.0 {
            (max - min) / max
        } else {
            0.0
        }
    }

    pub fn get_v(&self) -> real {
        self.r.max(self.g).max(self.b)
    }

    pub fn get_luminance(&self) -> real {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn srgb_to_linear(&self) -> Self {
        fn f(c: real) -> real {
            if c < 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        Self::new(f(self.r), f(self.g), f(self.b), self.a)
    }

    pub fn linear_to_srgb(&self) -> Self {
        fn f(c: real) -> real {
            if c < 0.0031308 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        }
        Self::new(f(self.r), f(self.g), f(self.b), self.a)
    }

    pub fn blend(&self, over: Color) -> Self {
        let a = over.a + self.a * (1.0 - over.a);
        if a == 0.0 {
            return Self::new(0.0, 0.0, 0.0, 0.0);
        }
        Self::new(
            (over.r * over.a + self.r * self.a * (1.0 - over.a)) / a,
            (over.g * over.a + self.g * self.a * (1.0 - over.a)) / a,
            (over.b * over.a + self.b * self.a * (1.0 - over.a)) / a,
            a,
        )
    }

    pub fn clamp(&self, min: real, max: real) -> Self {
        Self::new(
            clamp(self.r, min, max),
            clamp(self.g, min, max),
            clamp(self.b, min, max),
            clamp(self.a, min, max),
        )
    }

    pub fn darkened(&self, amount: real) -> Self {
        Self::new(self.r * (1.0 - amount), self.g * (1.0 - amount), self.b * (1.0 - amount), self.a)
    }

    pub fn lightened(&self, amount: real) -> Self {
        Self::new(
            self.r + (1.0 - self.r) * amount,
            self.g + (1.0 - self.g) * amount,
            self.b + (1.0 - self.b) * amount,
            self.a,
        )
    }

    pub fn inverted(&self) -> Self {
        Self::new(1.0 - self.r, 1.0 - self.g, 1.0 - self.b, 1.0 - self.a)
    }

    pub fn lerp(&self, to: Color, weight: real) -> Self {
        Self::new(
            lerp(self.r, to.r, weight),
            lerp(self.g, to.g, weight),
            lerp(self.b, to.b, weight),
            lerp(self.a, to.a, weight),
        )
    }

    pub fn is_equal_approx(&self, to: Color) -> bool {
        is_equal_approx(self.r, to.r)
            && is_equal_approx(self.g, to.g)
            && is_equal_approx(self.b, to.b)
            && is_equal_approx(self.a, to.a)
    }

    /// Returns the color as `rrggbb` (or `rrggbbaa`) hex digits, as `Color::to_html`.
    pub fn to_html(&self, with_alpha: bool) -> String {
        fn hex2(v: real) -> String {
            let v = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            format!("{v:02x}")
        }
        let mut s = format!("{}{}{}", hex2(self.r), hex2(self.g), hex2(self.b));
        if with_alpha {
            s.push_str(&hex2(self.a));
        }
        s
    }

    pub fn html_is_valid(color: &str) -> bool {
        let digits = color.strip_prefix('#').unwrap_or(color);
        if !matches!(digits.len(), 3 | 4 | 6 | 8) {
            return false;
        }
        digits.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// Parses `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa` (the `#` is optional).
    pub fn html(color: &str) -> Self {
        let digits = color.strip_prefix('#').unwrap_or(color);
        let parse = |i: usize| -> Option<real> { u8::from_str_radix(&digits[i..i + 1], 16).ok().map(|v| v as real) };
        match digits.len() {
            3 | 4 => {
                let mut comps = [1.0; 4];
                for (i, comp) in comps.iter_mut().take(digits.len()).enumerate() {
                    match parse(i) {
                        Some(v) => *comp = v / 15.0,
                        None => return Self::default(),
                    }
                }
                Self::new(comps[0], comps[1], comps[2], comps[3])
            }
            6 | 8 => {
                let mut comps = [1.0; 4];
                for (i, comp) in comps.iter_mut().take(digits.len() / 2).enumerate() {
                    match u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16) {
                        Ok(v) => *comp = v as real / 255.0,
                        Err(_) => return Self::default(),
                    }
                }
                Self::new(comps[0], comps[1], comps[2], comps[3])
            }
            _ => Self::default(),
        }
    }

    fn find_named_color(name: &str) -> Option<Color> {
        let normalized: String = name
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '_' | '\'' | '.'))
            .flat_map(|c| c.to_uppercase())
            .collect();
        NAMED_COLORS.iter().find_map(|(n, v)| {
            if n.replace('_', "") == normalized {
                Some(Color::hex(*v))
            } else {
                None
            }
        })
    }

    /// `Color::named` with a fallback instead of an error.
    pub fn named(name: &str, default: Color) -> Color {
        Self::find_named_color(name).unwrap_or(default)
    }

    /// `Color::from_string`: HTML code first, then named colors.
    pub fn from_string(s: &str, default: Color) -> Color {
        if Self::html_is_valid(s) {
            Self::html(s)
        } else {
            Self::named(s, default)
        }
    }

    pub fn to_rgba32(&self) -> u32 {
        let r = (self.r * 255.0).round() as u32;
        let g = (self.g * 255.0).round() as u32;
        let b = (self.b * 255.0).round() as u32;
        let a = (self.a * 255.0).round() as u32;
        (r << 24) | (g << 16) | (b << 8) | a
    }

    pub fn to_argb32(&self) -> u32 {
        let r = (self.r * 255.0).round() as u32;
        let g = (self.g * 255.0).round() as u32;
        let b = (self.b * 255.0).round() as u32;
        let a = (self.a * 255.0).round() as u32;
        (a << 24) | (r << 16) | (g << 8) | b
    }

    pub fn to_abgr32(&self) -> u32 {
        let r = (self.r * 255.0).round() as u32;
        let g = (self.g * 255.0).round() as u32;
        let b = (self.b * 255.0).round() as u32;
        let a = (self.a * 255.0).round() as u32;
        (a << 24) | (b << 16) | (g << 8) | r
    }

    pub fn to_rgba64(&self) -> u64 {
        let r = (self.r * 65535.0).round() as u64;
        let g = (self.g * 65535.0).round() as u64;
        let b = (self.b * 65535.0).round() as u64;
        let a = (self.a * 65535.0).round() as u64;
        (r << 48) | (g << 32) | (b << 16) | a
    }

    pub fn to_argb64(&self) -> u64 {
        let r = (self.r * 65535.0).round() as u64;
        let g = (self.g * 65535.0).round() as u64;
        let b = (self.b * 65535.0).round() as u64;
        let a = (self.a * 65535.0).round() as u64;
        (a << 48) | (r << 32) | (g << 16) | b
    }

    pub fn to_abgr64(&self) -> u64 {
        let r = (self.r * 65535.0).round() as u64;
        let g = (self.g * 65535.0).round() as u64;
        let b = (self.b * 65535.0).round() as u64;
        let a = (self.a * 65535.0).round() as u64;
        (a << 48) | (b << 32) | (g << 16) | r
    }
}

/// A named color entry (`Color.RED`, `Color.ALICE_BLUE`, ...).
#[derive(Clone, Copy, Debug)]
pub struct NamedColor {
    pub name: &'static str,
    pub color: Color,
}

/// Iterates the full upstream named color table.
#[allow(dead_code)]
pub fn named_colors() -> impl Iterator<Item = NamedColor> {
    NAMED_COLORS.iter().map(|(name, value)| NamedColor {
        name,
        color: Color::hex(*value),
    })
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "({}, {}, {}, {})",
            super::fmt_num(self.r, 4),
            super::fmt_num(self.g, 4),
            super::fmt_num(self.b, 4),
            super::fmt_num(self.a, 4)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = Color::hex(0x336699FF);
        assert!((c.r - 0x33 as real / 255.0).abs() < 1e-6);
        assert_eq!(c.to_html(true), "336699ff");
        assert_eq!(c.to_html(false), "336699");
    }

    #[test]
    fn html_parsing_variants() {
        assert!(Color::html("#fff").is_equal_approx(Color::WHITE));
        assert!(Color::html("00FF00").is_equal_approx(Color::GREEN));
        assert!(Color::html("#0f08").is_equal_approx(Color::new(0.0, 1.0, 0.0, 8.0 / 15.0)));
        assert!(Color::html_is_valid("#abcdef"));
        assert!(!Color::html_is_valid("#abcde"));
    }

    #[test]
    fn named_colors_normalize_names() {
        assert!(Color::named("alice blue", Color::BLACK).is_equal_approx(Color::hex(0xF0F8FFFF)));
        assert!(Color::named("ALICE_BLUE", Color::BLACK).is_equal_approx(Color::hex(0xF0F8FFFF)));
        assert!(Color::from_string("#ff0000", Color::BLACK).is_equal_approx(Color::RED));
        assert!(Color::from_string("nope", Color::BLUE).is_equal_approx(Color::BLUE));
        assert_eq!(named_colors().count(), 146);
    }

    #[test]
    fn hsv_roundtrip() {
        let c = Color::from_hsv(0.5, 1.0, 1.0, 1.0);
        assert!((c.r - 0.0).abs() < 1e-5 && (c.g - 1.0).abs() < 1e-5 && (c.b - 1.0).abs() < 1e-5);
        assert!((c.get_h() - 0.5).abs() < 1e-5);
    }

    #[test]
    fn blend_and_luminance() {
        let c = Color::RED.blend(Color::new(0.0, 0.0, 1.0, 0.5));
        assert!((c.r - 0.5).abs() < 1e-6 && (c.b - 0.5).abs() < 1e-6);
        assert!((Color::WHITE.get_luminance() - 1.0).abs() < 1e-6);
        assert!((Color::BLACK.get_luminance()).abs() < 1e-6);
    }

    #[test]
    fn srgb_linear_roundtrip() {
        let c = Color::new(0.2, 0.5, 0.9, 1.0);
        assert!(c.srgb_to_linear().linear_to_srgb().is_equal_approx(c));
    }

    #[test]
    fn packed_conversions() {
        let c = Color::new(1.0, 0.0, 0.0, 1.0);
        assert_eq!(c.to_rgba32(), 0xFF0000FF);
        assert_eq!(c.to_argb32(), 0xFFFF0000);
        assert_eq!(c.to_abgr32(), 0xFF0000FF);
    }
}
