use nnnoiseless::DenoiseState;

pub const RNNOISE_SAMPLE_RATE: u32 = 48_000;
pub const RNNOISE_FRAME_SIZE: usize = DenoiseState::FRAME_SIZE;
const PCM_SCALE: f32 = 32_767.0;

#[derive(Debug, Clone)]
pub struct DenoisedFrame {
    pub samples_16k: Vec<f32>,
    pub vad_prob: f32,
    pub rms: f32,
}

pub struct NeuralDenoiser {
    state: Box<DenoiseState<'static>>,
    enabled: bool,
    pending_48k: Vec<f32>,
}

impl NeuralDenoiser {
    pub fn new(enabled: bool) -> Self {
        Self {
            state: DenoiseState::new(),
            enabled,
            pending_48k: Vec::with_capacity(RNNOISE_FRAME_SIZE * 2),
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn reset(&mut self) {
        self.pending_48k.clear();
    }

    /// Recibe audio mono normalizado [-1.0, 1.0] a 48 kHz, aplica RNNoise en frames de 10 ms (480 muestras)
    /// y devuelve frames limpios a 16 kHz (160 muestras) con probabilidad neuronal de voz (VAD).
    pub fn process_48k(&mut self, input: &[f32]) -> Vec<DenoisedFrame> {
        self.pending_48k.extend_from_slice(input);
        let mut results = Vec::new();

        while self.pending_48k.len() >= RNNOISE_FRAME_SIZE {
            let chunk: Vec<f32> = self.pending_48k.drain(..RNNOISE_FRAME_SIZE).collect();

            if self.enabled {
                let mut in_buf = [0.0f32; RNNOISE_FRAME_SIZE];
                for (dst, &src) in in_buf.iter_mut().zip(chunk.iter()) {
                    *dst = src.clamp(-1.0, 1.0) * PCM_SCALE;
                }

                let mut out_buf = [0.0f32; RNNOISE_FRAME_SIZE];
                let vad_prob = self.state.process_frame(&mut out_buf, &in_buf);

                let mut samples_16k = Vec::with_capacity(RNNOISE_FRAME_SIZE / 3);
                for tri in out_buf.as_chunks::<3>().0 {
                    let avg = (tri[0] + tri[1] + tri[2]) / (3.0 * PCM_SCALE);
                    samples_16k.push(avg.clamp(-1.0, 1.0));
                }

                let sum_sq: f32 = samples_16k.iter().map(|s| s * s).sum();
                let rms = (sum_sq / samples_16k.len() as f32).sqrt();

                results.push(DenoisedFrame {
                    samples_16k,
                    vad_prob,
                    rms,
                });
            } else {
                let mut samples_16k = Vec::with_capacity(RNNOISE_FRAME_SIZE / 3);
                for tri in chunk.as_chunks::<3>().0 {
                    let avg = (tri[0] + tri[1] + tri[2]) / 3.0;
                    samples_16k.push(avg.clamp(-1.0, 1.0));
                }

                let sum_sq: f32 = samples_16k.iter().map(|s| s * s).sum();
                let rms = (sum_sq / samples_16k.len() as f32).sqrt();
                let vad_prob = if rms > 0.015 { 0.85 } else { 0.0 };

                results.push(DenoisedFrame {
                    samples_16k,
                    vad_prob,
                    rms,
                });
            }
        }

        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denoiser_outputs_160_samples_per_480_input() {
        let mut denoiser = NeuralDenoiser::new(true);
        let silence = vec![0.0f32; RNNOISE_FRAME_SIZE];
        let frames = denoiser.process_48k(&silence);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].samples_16k.len(), 160);
        assert!(frames[0].vad_prob < 0.25);
    }
}
