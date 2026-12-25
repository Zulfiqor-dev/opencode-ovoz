//! Reads PCM16 and float WAV of any rate as 16 kHz mono.

pub fn read(b: &[u8]) -> Result<Vec<f32>, &'static str> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("wav: not a WAV file");
    }
    let u16at = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    let u32at = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let (mut i, mut fmt) = (12, None);
    while let (Some(id), Some(n)) = (b.get(i..i + 4), u32at(i + 4)) {
        let at = i + 8;
        if id == b"fmt " && n >= 16 {
            let mut kind = u16at(at);
            if kind == Some(0xfffe) {
                kind = u16at(at + 24); // extensible: the real format
            }
            fmt = Some((kind, u16at(at + 2), u32at(at + 4), u16at(at + 14)));
        } else if id == b"data" {
            let Some((Some(kind), Some(ch @ 1..=8), Some(rate @ 4000..=192_000), Some(bits))) = fmt else { return Err("wav: unsupported format") };
            // a recording cut off mid-way says it holds nothing, or more than there is
            let end = if n == 0 { b.len() } else { (at + n as usize).min(b.len()) };
            let d = &b[at.min(end)..end];
            let all: Vec<f32> = match (kind, bits) {
                (1, 16) => crate::mic::from_pcm16(d),
                (3, 32) => d.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).map(|x| if x.is_finite() { x } else { 0.0 }).collect(),
                _ => return Err("wav: unsupported format"),
            };
            let mono: Vec<f32> = all.chunks_exact(ch as usize).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
            let out = tinyasr::lid::resample(&mono, rate, 16_000);
            return if out.is_empty() && !mono.is_empty() { Err("wav: unsupported rate") } else { Ok(out) };
        }
        i = at + n as usize + (n % 2) as usize;
    }
    Err("wav: no sound in the file")
}

#[cfg(test)]
mod tests {
    use super::read;

    fn wav(rate: u32, ch: u16, said: u32, pcm: &[i16]) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        b.extend(ch.to_le_bytes());
        b.extend(rate.to_le_bytes());
        b.extend([0; 6]);
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend(said.to_le_bytes());
        b.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
        b
    }

    #[test]
    fn reads() {
        assert_eq!(read(&wav(16000, 1, 4, &[16384, -16384])).unwrap(), [0.5, -0.5]);
        assert_eq!(read(&wav(16000, 2, 0, &[16384, 0])).unwrap(), [0.25]);
        let n = read(&wav(48000, 1, 9600, &[100; 4800])).unwrap().len();
        assert!((1595..=1605).contains(&n), "{n}");
    }

    #[test]
    fn damaged_files_are_errors_not_panics() {
        let good = wav(16000, 1, 4, &[1, 2]);
        for n in 0..good.len() {
            let _ = read(&good[..n]);
        }
        assert!(read(&wav(0, 1, 4, &[1])).is_err());
        assert!(read(&wav(16000, 0, 4, &[1])).is_err());
    }
}
