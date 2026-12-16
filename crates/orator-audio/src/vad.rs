pub trait VoiceActivityDetector: Send {
    fn is_speech(&mut self, frame: &[f32]) -> bool;
}

pub struct EnergyVad {
    rms_threshold: f32,
}

impl EnergyVad {
    pub fn new(rms_threshold: f32) -> Self {
        Self { rms_threshold }
    }
}

impl VoiceActivityDetector for EnergyVad {
    fn is_speech(&mut self, frame: &[f32]) -> bool {
        if frame.is_empty() {
            return false;
        }
        let sum_sq: f32 = frame.iter().map(|s| s * s).sum();
        let rms = (sum_sq / frame.len() as f32).sqrt();
        rms >= self.rms_threshold
    }
}

pub struct SegmenterConfig {
    pub sample_rate: u32,
    pub silence_ms: u64,
    pub min_speech_ms: u64,
}

pub struct SpeechSegmenter<V: VoiceActivityDetector> {
    vad: V,
    silence_samples_limit: usize,
    min_speech_samples: usize,
    in_speech: bool,
    silence_counter: usize,
    buffer: Vec<f32>,
}

impl<V: VoiceActivityDetector> SpeechSegmenter<V> {
    pub fn new(vad: V, config: SegmenterConfig) -> Self {
        let samples_per_ms = (config.sample_rate as usize) / 1000;
        Self {
            vad,
            silence_samples_limit: (config.silence_ms as usize) * samples_per_ms,
            min_speech_samples: (config.min_speech_ms as usize) * samples_per_ms,
            in_speech: false,
            silence_counter: 0,
            buffer: Vec::new(),
        }
    }

    /// Procesa un bloque de audio mono y devuelve la frase completa cuando detecta fin de voz.
    pub fn push_frame(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let speech_detected = self.vad.is_speech(frame);

        if speech_detected {
            self.in_speech = true;
            self.silence_counter = 0;
            self.buffer.extend_from_slice(frame);
            return None;
        }

        if self.in_speech {
            self.buffer.extend_from_slice(frame);
            self.silence_counter += frame.len();

            if self.silence_counter >= self.silence_samples_limit {
                self.in_speech = false;
                self.silence_counter = 0;
                let utterance = std::mem::take(&mut self.buffer);

                if utterance.len() >= self.min_speech_samples {
                    return Some(utterance);
                }
            }
        }

        None
    }
}
