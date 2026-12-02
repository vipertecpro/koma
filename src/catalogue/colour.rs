//! A series' theme colour, picked from its poster: the most common vivid hue, normalised so it
//! reads as an accent on Koma's dark surfaces. Greyscale posters have no theme colour.

use image::imageops::FilterType;

pub fn from_image(bytes: &[u8]) -> Option<String> {
    // A remote thumbnail is as untrusted as an upload, so it decodes with the same limits.
    let image = crate::actions::avatars::decode(bytes)
        .ok()?
        .resize_exact(24, 36, FilterType::Triangle)
        .to_rgb8();
    let mut buckets = [(0.0f64, 0.0f64, 0.0f64, 0.0f64); 18];

    for pixel in image.pixels() {
        let [r, g, b] = pixel.0.map(|channel| f64::from(channel) / 255.0);
        let (hue, saturation, lightness) = hsl(r, g, b);
        // Vivid mid-tones say the most about a poster; near-black, near-white and grey say little.
        let weight = saturation * (1.0 - (lightness - 0.5).abs() * 2.0).max(0.0);
        if weight < 0.08 {
            continue;
        }
        let bucket = &mut buckets[((hue / 20.0) as usize).min(17)];
        bucket.0 += weight;
        bucket.1 += hue * weight;
        bucket.2 += saturation * weight;
        bucket.3 += 1.0;
    }

    let (weight, hue_sum, saturation_sum, pixels) = buckets.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    if weight < 1.5 || pixels < 12.0 {
        return None;
    }
    let hue = hue_sum / weight;
    let saturation = (saturation_sum / weight).clamp(0.5, 0.85);

    Some(hex(hue, saturation, 0.64))
}

/// A stand-in theme colour for a series without a usable poster, picked from its id.
pub fn from_id(id: u64) -> String {
    const HUES: [f64; 8] = [345.0, 12.0, 32.0, 152.0, 182.0, 204.0, 228.0, 262.0];
    let hue = HUES[(id.wrapping_mul(2_654_435_761) >> 7) as usize % HUES.len()];
    hex(hue, 0.7, 0.64)
}

fn hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta < 1e-6 {
        return (0.0, 0.0, lightness);
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == r {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (hue, saturation.min(1.0), lightness)
}

fn hex(hue: f64, saturation: f64, lightness: f64) -> String {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let x = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = lightness - chroma / 2.0;
    let (r, g, b) = match hue as u32 / 60 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let channel = |value: f64| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", channel(r), channel(g), channel(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_colour_is_stable_and_valid() {
        assert_eq!(from_id(42), from_id(42));
        assert_eq!(from_id(42).len(), 7);
    }

    #[test]
    fn hex_round_trips_primary_hues() {
        assert_eq!(hex(0.0, 1.0, 0.5), "#ff0000");
        assert_eq!(hex(120.0, 1.0, 0.5), "#00ff00");
        assert_eq!(hex(240.0, 1.0, 0.5), "#0000ff");
    }
}
