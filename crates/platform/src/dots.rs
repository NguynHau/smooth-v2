//! Products of rows of bytes, many at once. Translating on this computer consists of little else.
use smooth_core::nmt::{self, Dots};

/// The fastest way this processor knows.
pub fn best() -> Dots {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        return |x, rows, out| {
            assert!(rows.len() >= x.len() * out.len());
            // SAFETY: the processor has AVX2, and there are as many rows as that.
            unsafe { wide(x, rows, out) }
        };
    }
    nmt::dots
}

/// 32 numbers at a time.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn wide(x: &[i8], rows: &[u8], out: &mut [i32]) {
    use std::arch::x86_64::*;
    let (n, ones) = (x.len(), _mm256_set1_epi16(1));
    let whole = n / 32 * 32;
    for (i, o) in out.iter_mut().enumerate() {
        let row = rows.as_ptr().add(i * n);
        let mut sum = _mm256_setzero_si256();
        for j in (0..whole).step_by(32) {
            let a = _mm256_loadu_si256(x.as_ptr().add(j) as _);
            let b = _mm256_loadu_si256(row.add(j) as _);
            // One side has to be without a sign, so the other one takes it. Two products of at most 127 · 127 fit into 16 bits.
            let two = _mm256_maddubs_epi16(_mm256_abs_epi8(a), _mm256_sign_epi8(b, a));
            sum = _mm256_add_epi32(sum, _mm256_madd_epi16(two, ones));
        }
        let half = _mm_add_epi32(_mm256_castsi256_si128(sum), _mm256_extracti128_si256(sum, 1));
        let half = _mm_add_epi32(half, _mm_shuffle_epi32(half, 0b01_00_11_10));
        let rest: i32 = (whole..n).map(|j| x[j] as i32 * *row.add(j) as i8 as i32).sum();
        *o = _mm_cvtsi128_si32(_mm_add_epi32(half, _mm_shuffle_epi32(half, 0b10_11_00_01))) + rest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_say_the_same() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 16) % 255) as i32 as u8 as i32 - 127
        };
        for n in [1, 31, 32, 48, 384] {
            let x: Vec<i8> = (0..n).map(|_| next() as i8).collect();
            let rows: Vec<u8> = (0..n * 5).map(|_| next() as i8 as u8).collect();
            let (mut a, mut b) = ([0; 5], [0; 5]);
            best()(&x, &rows, &mut a);
            nmt::dots(&x, &rows, &mut b);
            assert_eq!(a, b, "{n}");
            let (x, rows) = (vec![-127i8; n], vec![0x81u8; n * 5]);
            best()(&x, &rows, &mut a);
            assert_eq!(a, [n as i32 * 127 * 127; 5]);
        }
    }

    /// Needs the files of the model in the folder `SMOOTH_MODEL`.
    #[test]
    #[ignore]
    fn translates() {
        let dir = std::path::PathBuf::from(std::env::var("SMOOTH_MODEL").unwrap());
        let t = std::time::Instant::now();
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
        let m = nmt::Model::new(read("model.envi.intgemm.alphas.bin"), &read("vocab.envi.spm"), best()).unwrap();
        println!("load {:?}", t.elapsed());
        let text = std::env::var("SMOOTH_TEXT").unwrap_or("Hello. He is running out of time.".into());
        for s in nmt::sentences(&text) {
            let t = std::time::Instant::now();
            let said = m.translate(s, &|| false).unwrap();
            println!("{:>7.1} ms  {s}\n            {said}", t.elapsed().as_secs_f32() * 1000.0);
        }
    }
}
