//! Unpremultiplied eight-bit sRGB channels; conversion belongs to the renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}
impl Rgba {
    pub const TRANSPARENT: Self = Self::from_argb(0, 0, 0, 0);
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn from_argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a }
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a clamped amount keeps the mix between two channels, within 0 to 255"
    )]
    pub fn mix(start: Self, end: Self, amount: f32) -> Self {
        let amount = amount.clamp(0., 1.);
        let mix =
            |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
        Self::from_argb(
            mix(start.a, end.a),
            mix(start.r, end.r),
            mix(start.g, end.g),
            mix(start.b, end.b),
        )
    }
    /// WCAG relative luminance of the opaque colour.
    pub fn luminance(self) -> f64 {
        let linear = |channel: u8| {
            let v = f64::from(channel) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }
    /// WCAG contrast ratio between two opaque colours.
    pub fn contrast(a: Self, b: Self) -> f64 {
        let (a, b) = (a.luminance(), b.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn monochrome(self) -> Self {
        let luminance = self.luminance();
        let value = if luminance <= 0.0031308 {
            luminance * 12.92
        } else {
            1.055 * luminance.powf(1. / 2.4) - 0.055
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "sRGB encoding keeps a luminance from 0 to 1 within that range"
        )]
        let gray = (value * 255.).round() as u8;
        Self::from_argb(self.a, gray, gray, gray)
    }
}
