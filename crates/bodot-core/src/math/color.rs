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
    pub const BLACK: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const WHITE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const RED: Color = Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const GREEN: Color = Color {
        r: 0.0,
        g: 1.0,
        b: 0.0,
        a: 1.0,
    };
    pub const BLUE: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    pub const YELLOW: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 0.0,
        a: 1.0,
    };
    pub const CYAN: Color = Color {
        r: 0.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const MAGENTA: Color = Color {
        r: 1.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    pub const TRANSPARENT: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.0,
    };
    pub const GRAY: Color = Color {
        r: 0.5,
        g: 0.5,
        b: 0.5,
        a: 1.0,
    };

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
        Self::new(
            r8 as real / 255.0,
            g8 as real / 255.0,
            b8 as real / 255.0,
            a8 as real / 255.0,
        )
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
        Self::new(
            self.r * (1.0 - amount),
            self.g * (1.0 - amount),
            self.b * (1.0 - amount),
            self.a,
        )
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
        let parse = |i: usize| -> Option<real> {
            u8::from_str_radix(&digits[i..i + 1], 16)
                .ok()
                .map(|v| v as real)
        };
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

    /// Builds a color from packed 64-bit `0xRRGGBBAA` (`Color::hex64`).
    pub const fn hex64(rgba: u64) -> Self {
        Self {
            r: ((rgba >> 48) & 0xFFFF) as real / 65535.0,
            g: ((rgba >> 32) & 0xFFFF) as real / 65535.0,
            b: ((rgba >> 16) & 0xFFFF) as real / 65535.0,
            a: (rgba & 0xFFFF) as real / 65535.0,
        }
    }

    /// OKHSL is a perceptual HSL space (Björn Ottosson's `ok_color`).
    pub fn from_ok_hsl(h: real, s: real, l: real, alpha: real) -> Self {
        let mut color = Self::default();
        color.set_ok_hsl(h, s, l, alpha);
        color
    }

    pub fn set_ok_hsl(&mut self, h: real, s: real, l: real, alpha: real) {
        let (r, g, b) = okhsl_to_srgb(h, s, l);
        let color = Self::new(r, g, b, alpha).clamp(0.0, 1.0);
        *self = color;
    }

    pub fn get_ok_hsl_h(&self) -> real {
        let (h, _, _) = srgb_to_okhsl(*self);
        if h.is_nan() {
            0.0
        } else {
            h.clamp(0.0, 1.0)
        }
    }

    pub fn get_ok_hsl_s(&self) -> real {
        let (_, s, _) = srgb_to_okhsl(*self);
        if s.is_nan() {
            0.0
        } else {
            s.clamp(0.0, 1.0)
        }
    }

    pub fn get_ok_hsl_l(&self) -> real {
        let (_, _, l) = srgb_to_okhsl(*self);
        if l.is_nan() {
            0.0
        } else {
            l.clamp(0.0, 1.0)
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

#[derive(Clone, Copy)]
struct OkLab {
    l: real,
    a: real,
    b: real,
}

#[derive(Clone, Copy)]
struct St {
    s: real,
    t: real,
}

#[derive(Clone, Copy)]
struct Lc {
    l: real,
    c: real,
}

#[derive(Clone, Copy)]
struct Cs {
    c0: real,
    c_mid: real,
    c_max: real,
}

fn srgb_transfer_function(a: real) -> real {
    if a <= 0.0031308 {
        12.92 * a
    } else {
        1.055 * a.powf(0.416_666_66) - 0.055
    }
}

fn srgb_transfer_function_inv(a: real) -> real {
    if a > 0.04045 {
        ((a + 0.055) / 1.055).powf(2.4)
    } else {
        a / 12.92
    }
}

fn linear_srgb_to_oklab(r: real, g: real, b: real) -> OkLab {
    let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l_, m_, s_) = (l.cbrt(), m.cbrt(), s.cbrt());
    OkLab {
        l: 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        a: 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        b: 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    }
}

fn oklab_to_linear_srgb(lab: OkLab) -> (real, real, real) {
    let l_ = lab.l + 0.396_337_78 * lab.a + 0.215_803_76 * lab.b;
    let m_ = lab.l - 0.105_561_346 * lab.a - 0.063_854_17 * lab.b;
    let s_ = lab.l - 0.089_484_18 * lab.a - 1.291_485_5 * lab.b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    (
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    )
}

fn compute_max_saturation(a: real, b: real) -> real {
    let (k0, k1, k2, k3, k4, wl, wm, ws) = if -1.881_703_3 * a - 0.809_364_9 * b > 1.0 {
        (
            1.190_862_8,
            1.765_767_3,
            0.596_626_4,
            0.755_152,
            0.567_712_4,
            4.076_741_7,
            -3.307_711_6,
            0.230_969_93,
        )
    } else if 1.814_441 * a - 1.194_452_8 * b > 1.0 {
        (
            0.739_565_15,
            -0.459_544_04,
            0.082_854_27,
            0.125_410_7,
            0.145_032_04,
            -1.268_438,
            2.609_757_4,
            -0.341_319_4,
        )
    } else {
        (
            1.357_336_5,
            -0.009_157_99,
            -1.151_302_1,
            -0.505_596_06,
            0.006_921_67,
            -0.004_196_086_3,
            -0.703_418_6,
            1.707_614_7,
        )
    };
    let mut s = k0 + k1 * a + k2 * b + k3 * a * a + k4 * a * b;
    let k_l = 0.396_337_78 * a + 0.215_803_76 * b;
    let k_m = -0.105_561_346 * a - 0.063_854_17 * b;
    let k_s = -0.089_484_18 * a - 1.291_485_5 * b;
    let l_ = 1.0 + s * k_l;
    let m_ = 1.0 + s * k_m;
    let s_ = 1.0 + s * k_s;
    let (l, m, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let (l_ds, m_ds, s_ds) = (
        3.0 * k_l * l_ * l_,
        3.0 * k_m * m_ * m_,
        3.0 * k_s * s_ * s_,
    );
    let (l_ds2, m_ds2, s_ds2) = (
        6.0 * k_l * k_l * l_,
        6.0 * k_m * k_m * m_,
        6.0 * k_s * k_s * s_,
    );
    let f = wl * l + wm * m + ws * s3;
    let f1 = wl * l_ds + wm * m_ds + ws * s_ds;
    let f2 = wl * l_ds2 + wm * m_ds2 + ws * s_ds2;
    s -= f * f1 / (f1 * f1 - 0.5 * f * f2);
    s
}

fn find_cusp(a: real, b: real) -> Lc {
    let s_cusp = compute_max_saturation(a, b);
    let (r, g, blue) = oklab_to_linear_srgb(OkLab {
        l: 1.0,
        a: s_cusp * a,
        b: s_cusp * b,
    });
    let l_cusp = (1.0 / r.max(g).max(blue)).cbrt();
    Lc {
        l: l_cusp,
        c: l_cusp * s_cusp,
    }
}

fn find_gamut_intersection(a: real, b: real, l1: real, c1: real, l0: real, cusp: Lc) -> real {
    let mut t;
    if (l1 - l0) * cusp.c - (cusp.l - l0) * c1 <= 0.0 {
        t = cusp.c * l0 / (c1 * cusp.l + cusp.c * (l0 - l1));
    } else {
        t = cusp.c * (l0 - 1.0) / (c1 * (cusp.l - 1.0) + cusp.c * (l0 - l1));
        let d_l = l1 - l0;
        let d_c = c1;
        let k_l = 0.396_337_78 * a + 0.215_803_76 * b;
        let k_m = -0.105_561_346 * a - 0.063_854_17 * b;
        let k_s = -0.089_484_18 * a - 1.291_485_5 * b;
        let l_dt = d_l + d_c * k_l;
        let m_dt = d_l + d_c * k_m;
        let s_dt = d_l + d_c * k_s;
        let l = l0 * (1.0 - t) + t * l1;
        let c = t * c1;
        let l_ = l + c * k_l;
        let m_ = l + c * k_m;
        let s_ = l + c * k_s;
        let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
        let (ldt, mdt, sdt) = (
            3.0 * l_dt * l_ * l_,
            3.0 * m_dt * m_ * m_,
            3.0 * s_dt * s_ * s_,
        );
        let (ldt2, mdt2, sdt2) = (
            6.0 * l_dt * l_dt * l_,
            6.0 * m_dt * m_dt * m_,
            6.0 * s_dt * s_dt * s_,
        );
        let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_93 * s3 - 1.0;
        let r1 = 4.076_741_7 * ldt - 3.307_711_6 * mdt + 0.230_969_93 * sdt;
        let r2 = 4.076_741_7 * ldt2 - 3.307_711_6 * mdt2 + 0.230_969_93 * sdt2;
        let u_r = r1 / (r1 * r1 - 0.5 * r * r2);
        let t_r = if u_r >= 0.0 { -r * u_r } else { real::MAX };
        let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3 - 1.0;
        let g1 = -1.268_438 * ldt + 2.609_757_4 * mdt - 0.341_319_4 * sdt;
        let g2 = -1.268_438 * ldt2 + 2.609_757_4 * mdt2 - 0.341_319_4 * sdt2;
        let u_g = g1 / (g1 * g1 - 0.5 * g * g2);
        let t_g = if u_g >= 0.0 { -g * u_g } else { real::MAX };
        let blue = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3 - 1.0;
        let b1 = -0.004_196_086_3 * ldt - 0.703_418_6 * mdt + 1.707_614_7 * sdt;
        let b2 = -0.004_196_086_3 * ldt2 - 0.703_418_6 * mdt2 + 1.707_614_7 * sdt2;
        let u_b = b1 / (b1 * b1 - 0.5 * blue * b2);
        let t_b = if u_b >= 0.0 { -blue * u_b } else { real::MAX };
        t += t_r.min(t_g).min(t_b);
    }
    t
}

fn toe(x: real) -> real {
    let k1 = 0.206;
    let k2 = 0.03;
    let k3 = (1.0 + k1) / (1.0 + k2);
    let a = k3 * x - k1;
    0.5 * (a + (a * a + 4.0 * k2 * k3 * x).sqrt())
}

fn toe_inv(x: real) -> real {
    let k1 = 0.206;
    let k2 = 0.03;
    let k3 = (1.0 + k1) / (1.0 + k2);
    (x * x + k1 * x) / (k3 * (x + k2))
}

fn get_st_mid(a: real, b: real) -> St {
    let s = 0.115_169_93
        + 1.0
            / (7.447_789_7
                + 4.159_012_4 * b
                + a * (-2.195_573_5
                    + 1.751_984 * b
                    + a * (-2.137_049_5 - 10.023_01 * b
                        + a * (-4.248_945_6 + 5.387_708 * b + 4.698_91 * a))));
    let t = 0.112_396_42
        + 1.0
            / (1.613_203_2 - 0.681_243_8 * b
                + a * (0.403_706_12
                    + 0.901_481_2 * b
                    + a * (-0.270_879_43
                        + 0.612_239_9 * b
                        + a * (0.002_992_15 - 0.453_995_68 * b - 0.146_618_72 * a))));
    St { s, t }
}

fn get_cs(l: real, a: real, b: real) -> Cs {
    let cusp = find_cusp(a, b);
    let c_max = find_gamut_intersection(a, b, l, 1.0, l, cusp);
    let st_max = St {
        s: cusp.c / cusp.l,
        t: cusp.c / (1.0 - cusp.l),
    };
    let k = c_max / (l * st_max.s).min((1.0 - l) * st_max.t);
    let st_mid = get_st_mid(a, b);
    let c_a = l * st_mid.s;
    let c_b = (1.0 - l) * st_mid.t;
    let c_mid = 0.9
        * k
        * (1.0 / (1.0 / (c_a * c_a * c_a * c_a) + 1.0 / (c_b * c_b * c_b * c_b)))
            .sqrt()
            .sqrt();
    let c_a0 = l * 0.4;
    let c_b0 = (1.0 - l) * 0.8;
    let c0 = (1.0 / (1.0 / (c_a0 * c_a0) + 1.0 / (c_b0 * c_b0))).sqrt();
    Cs { c0, c_mid, c_max }
}

fn okhsl_to_srgb(h: real, s: real, l: real) -> (real, real, real) {
    if l >= 1.0 {
        return (1.0, 1.0, 1.0);
    }
    if l <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let a = (2.0 * std::f32::consts::PI * h).cos();
    let b = (2.0 * std::f32::consts::PI * h).sin();
    let lightness = toe_inv(l);
    let cs = get_cs(lightness, a, b);
    let mid = 0.8;
    let mid_inv = 1.25;
    let chroma = if s < mid {
        let t = mid_inv * s;
        let k1 = mid * cs.c0;
        let k2 = 1.0 - k1 / cs.c_mid;
        t * k1 / (1.0 - k2 * t)
    } else {
        let t = (s - mid) / (1.0 - mid);
        let k0 = cs.c_mid;
        let k1 = (1.0 - mid) * cs.c_mid * cs.c_mid * mid_inv * mid_inv / cs.c0;
        let k2 = 1.0 - k1 / (cs.c_max - cs.c_mid);
        k0 + t * k1 / (1.0 - k2 * t)
    };
    let (r, g, b) = oklab_to_linear_srgb(OkLab {
        l: lightness,
        a: chroma * a,
        b: chroma * b,
    });
    (
        srgb_transfer_function(r),
        srgb_transfer_function(g),
        srgb_transfer_function(b),
    )
}

fn srgb_to_okhsl(color: Color) -> (real, real, real) {
    if color.r == 0.0 && color.g == 0.0 && color.b == 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let lab = linear_srgb_to_oklab(
        srgb_transfer_function_inv(color.r),
        srgb_transfer_function_inv(color.g),
        srgb_transfer_function_inv(color.b),
    );
    let chroma = (lab.a * lab.a + lab.b * lab.b).sqrt();
    let l = lab.l;
    if chroma == 0.0 {
        return (0.0, 0.0, toe(l));
    }
    let a = lab.a / chroma;
    let b = lab.b / chroma;
    let h = 0.5 + 0.5 * (-lab.b).atan2(-lab.a) / std::f32::consts::PI;
    let cs = get_cs(l, a, b);
    let mid = 0.8;
    let mid_inv = 1.25;
    let s = if chroma < cs.c_mid {
        let k1 = mid * cs.c0;
        let k2 = 1.0 - k1 / cs.c_mid;
        let t = chroma / (k1 + k2 * chroma);
        t * mid
    } else {
        let k0 = cs.c_mid;
        let k1 = (1.0 - mid) * cs.c_mid * cs.c_mid * mid_inv * mid_inv / cs.c0;
        let k2 = 1.0 - k1 / (cs.c_max - cs.c_mid);
        let t = (chroma - k0) / (k1 + k2 * (chroma - k0));
        mid + (1.0 - mid) * t
    };
    (h, s, toe(l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex64_round_trip() {
        let c = Color::hex64(0x3333_6666_9999_8000);
        assert!((c.r - 0x33 as real / 255.0).abs() < 1e-5);
        assert!((c.a - 0x8000 as real / 65535.0).abs() < 1e-6);
        assert_eq!(c.to_rgba64() >> 16, 0x3333_6666_9999);
    }

    #[test]
    fn okhsl_round_trip_and_gray() {
        let c = Color::from_ok_hsl(0.62, 0.45, 0.55, 1.0);
        assert!((c.get_ok_hsl_h() - 0.62).abs() < 1e-3);
        assert!((c.get_ok_hsl_s() - 0.45).abs() < 1e-3);
        assert!((c.get_ok_hsl_l() - 0.55).abs() < 1e-3);
        let gray = Color::new(0.4, 0.4, 0.4, 1.0);
        assert!(gray.get_ok_hsl_s() < 1e-5);
    }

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
