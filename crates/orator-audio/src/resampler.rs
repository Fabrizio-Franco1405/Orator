pub fn to_mono_and_resample(
    interleaved: &[f32],
    channels: usize,
    source_rate: u32,
    target_rate: u32,
) -> Vec<f32> {
    if interleaved.is_empty() || channels == 0 || source_rate == 0 || target_rate == 0 {
        return Vec::new();
    }

    let frame_count = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frame_count);

    for frame in interleaved.chunks_exact(channels) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push(sum / channels as f32);
    }

    if source_rate == target_rate {
        return mono;
    }

    let ratio = source_rate as f64 / target_rate as f64;
    let out_len = ((mono.len() as f64) / ratio).floor() as usize;
    let mut resampled = Vec::with_capacity(out_len);

    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;

        let s0 = mono[idx];
        let s1 = if idx + 1 < mono.len() { mono[idx + 1] } else { s0 };
        resampled.push(s0 + (s1 - s0) * frac);
    }

    resampled
}
