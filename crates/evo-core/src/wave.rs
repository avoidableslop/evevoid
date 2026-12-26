//! The ascii wave on every module card of eve.xcy.cx (`src/lib/wave.ts`): a deterministic line of `_ ‾ / \` seeded from a string, so a
//! module's wave is a fingerprint that never changes between renders, sessions or machines. A port, checked against eve's own code.

/// `n` glyphs of the wave of `seed`: flat low `_`, flat high `‾`, rising `/`, falling `\`, so the line is continuous
pub fn wave(seed: &str, n: usize) -> String {
    // FNV-1a over the UTF-16 units of the seed, the way `charCodeAt` walks it
    let mut h: u32 = 2_166_136_261;
    for unit in seed.encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(16_777_619);
    }
    if h == 0 {
        h = 1;
    }
    // xorshift32
    let mut rnd = move || {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        f64::from(h) / 4_294_967_296.0
    };
    let mut high = rnd() > 0.5;
    let mut out = String::with_capacity(n * 3);
    for _ in 0..n {
        if rnd() < 0.36 {
            out.push(if high { '\\' } else { '/' });
            high = !high;
        } else {
            out.push(if high { '‾' } else { '_' });
        }
    }
    out
}
