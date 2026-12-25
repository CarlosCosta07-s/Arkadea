/// Small deterministic value-noise utilities used by terrain, climate,
/// drainage, and vegetation. All samples are independent of generation order.
pub(super) fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let z0 = z.floor() as i32;
    let tx = smoothstep(x - x.floor());
    let tz = smoothstep(z - z.floor());

    let a = hash_signed(x0, z0, seed);
    let b = hash_signed(x0 + 1, z0, seed);
    let c = hash_signed(x0, z0 + 1, seed);
    let d = hash_signed(x0 + 1, z0 + 1, seed);

    lerp(lerp(a, b, tx), lerp(c, d, tx), tz)
}

pub(super) fn fbm(x: f32, z: f32, seed: u32) -> f32 {
    let mut amplitude = 0.5;
    let mut frequency = 1.0;
    let mut total = 0.0;
    let mut normalization = 0.0;

    for octave in 0_u32..5 {
        let octave_seed = seed ^ octave.wrapping_mul(0x9E37_79B9);
        total += value_noise(x * frequency, z * frequency, octave_seed) * amplitude;
        normalization += amplitude;
        amplitude *= 0.5;
        frequency *= 2.03;
    }

    total / normalization
}

pub(super) fn hash01(x: i32, z: i32, seed: u32) -> f32 {
    (hash_signed(x, z, seed) + 1.0) * 0.5
}

fn hash_signed(x: i32, z: i32, seed: u32) -> f32 {
    let mut value = (x as u32)
        .wrapping_mul(0x8DA6_B343)
        .wrapping_add((z as u32).wrapping_mul(0xD816_3841))
        .wrapping_add(seed);

    value = (value ^ (value >> 13)).wrapping_mul(0x85EB_CA6B);
    value ^= value >> 16;
    (value as f64 / u32::MAX as f64) as f32 * 2.0 - 1.0
}

#[inline]
fn smoothstep(value: f32) -> f32 {
    value * value * (3.0 - 2.0 * value)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::{fbm, value_noise};

    #[test]
    fn samples_are_deterministic() {
        assert_eq!(value_noise(-12.25, 4.75, 123), value_noise(-12.25, 4.75, 123));
        assert_eq!(fbm(8.0, -3.0, 456), fbm(8.0, -3.0, 456));
    }

    #[test]
    fn octave_seed_mixing_wraps_deterministically_across_many_seeds() {
        for seed in [0, 1, 42, 0xA17A_DEA1, u32::MAX] {
            for z in -8..=8 {
                for x in -8..=8 {
                    let sample = fbm(x as f32 * 0.25, z as f32 * 0.25, seed);
                    assert!(sample.is_finite());
                    assert!((-1.0..=1.0).contains(&sample));
                    assert_eq!(
                        sample,
                        fbm(x as f32 * 0.25, z as f32 * 0.25, seed)
                    );
                }
            }
        }
    }

    #[test]
    fn noise_remains_bounded() {
        for z in -20..20 {
            for x in -20..20 {
                let value = fbm(x as f32 * 0.13, z as f32 * 0.17, 42);
                assert!((-1.0..=1.0).contains(&value));
            }
        }
    }
}
