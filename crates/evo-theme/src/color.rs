// Ported from xcywm-px (oxcyde, MIT): the colour type of `shell/px/src/gfx.rs`, plain 0xAARRGGBB, with the same rounding.

/// 0xAARRGGBB, not premultiplied
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct C(pub u32);

impl C {
    pub const fn hex(rgb: u32) -> C {
        C(0xff000000 | rgb)
    }
    pub fn from_f(r: f32, g: f32, b: f32) -> C {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        C(0xff000000 | q(r) << 16 | q(g) << 8 | q(b))
    }
    pub fn a(self) -> u32 {
        self.0 >> 24
    }
    pub fn rgbf(self) -> (f32, f32, f32) {
        (((self.0 >> 16) & 255) as f32 / 255.0, ((self.0 >> 8) & 255) as f32 / 255.0, (self.0 & 255) as f32 / 255.0)
    }
    pub fn alpha(self, a: f32) -> C {
        C(self.0 & 0xffffff | ((a.clamp(0.0, 1.0) * 255.0 + 0.5) as u32) << 24)
    }
    pub fn fade(self, k: f32) -> C {
        C(self.0 & 0xffffff | ((self.a() as f32 * k.clamp(0.0, 1.0) + 0.5) as u32) << 24)
    }
    pub fn lerp(self, o: C, t: f32) -> C {
        let t = t.clamp(0.0, 1.0);
        let ch = |s: u32| {
            let a = ((self.0 >> s) & 255) as f32;
            let b = ((o.0 >> s) & 255) as f32;
            ((a + (b - a) * t + 0.5) as u32) << s
        };
        C(ch(24) | ch(16) | ch(8) | ch(0))
    }
    pub fn hex_str(self) -> String {
        format!("#{:06x}", self.0 & 0xffffff)
    }
    /// straight (not premultiplied) bytes, red first
    pub fn rgba(self) -> [u8; 4] {
        let [a, r, g, b] = self.0.to_be_bytes();
        [r, g, b, a]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lerp_rounds_to_the_nearest_channel_and_alpha_is_a_channel() {
        assert_eq!(C::hex(0x000000).lerp(C::hex(0xffffff), 0.5), C(0xff808080));
        assert_eq!(C::hex(0xff0000).alpha(0.5).a(), 128);
        assert_eq!(C(0x80ff0000).fade(0.5).a(), 64);
        assert_eq!(C::hex(0x123456).rgba(), [0x12, 0x34, 0x56, 0xff]);
        assert_eq!(C::hex(0xa78bfa).hex_str(), "#a78bfa");
    }
}
