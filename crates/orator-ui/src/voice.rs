use orator_audio::NeuralDenoiser;
use std::collections::VecDeque;

const PRE_ROLL_FRAMES: usize = 25;         // 250 ms antes de detectar voz
const SILENCE_LIMIT_FRAMES: usize = 65;    // 650 ms de silencio para cerrar frase
const MIN_SPEECH_FRAMES: usize = 20;       // 200 ms mínimo de voz real
const MAX_SPEECH_FRAMES: usize = 1500;     // 15 s máximo por turno
const BARGE_IN_TRIGGER_FRAMES: usize = 18; // 180 ms de voz firme para interrumpir al tutor

pub enum VadUpdate {
    Listening(f32),
    Speaking(f32),
    BargeIn(f32),
    UtteranceReady(Vec<f32>),
}

pub struct NeuralVoiceDetector {
    denoiser: NeuralDenoiser,
    barge_in_enabled: bool,
    pre_roll: VecDeque<Vec<f32>>,
    in_speech: bool,
    speech_frames: usize,
    silence_frames: usize,
    barge_in_streak: usize,
    buffer_16k: Vec<f32>,
}

impl NeuralVoiceDetector {
    pub fn new(noise_suppression: bool, barge_in_enabled: bool) -> Self {
        Self {
            denoiser: NeuralDenoiser::new(noise_suppression),
            barge_in_enabled,
            pre_roll: VecDeque::with_capacity(PRE_ROLL_FRAMES + 1),
            in_speech: false,
            speech_frames: 0,
            silence_frames: 0,
            barge_in_streak: 0,
            buffer_16k: Vec::new(),
        }
    }

    pub fn set_options(&mut self, noise_suppression: bool, barge_in_enabled: bool) {
        self.denoiser.set_enabled(noise_suppression);
        self.barge_in_enabled = barge_in_enabled;
    }

    pub fn reset(&mut self) {
        self.in_speech = false;
        self.speech_frames = 0;
        self.silence_frames = 0;
        self.barge_in_streak = 0;
        self.buffer_16k.clear();
        self.pre_roll.clear();
    }

    fn push_pre_roll(&mut self, samples: Vec<f32>) {
        if self.pre_roll.len() >= PRE_ROLL_FRAMES {
            self.pre_roll.pop_front();
        }
        self.pre_roll.push_back(samples);
    }

    fn flush_pre_roll_into_buffer(&mut self) {
        while let Some(prev) = self.pre_roll.pop_front() {
            self.buffer_16k.extend_from_slice(&prev);
        }
    }

    pub fn push_48k(&mut self, frame_48k: &[f32], tutor_speaking: bool) -> Vec<VadUpdate> {
        let denoised = self.denoiser.process_48k(frame_48k);
        let mut events = Vec::with_capacity(denoised.len());

        for frame in denoised {
            let ui_level = (frame.rms * 14.0).clamp(0.0, 1.0);

            if tutor_speaking {
                if !self.barge_in_enabled {
                    self.reset();
                    events.push(VadUpdate::Listening(0.0));
                    continue;
                }

                self.push_pre_roll(frame.samples_16k);
                let strong_voice = frame.vad_prob > 0.78 && frame.rms > 0.014;
                if strong_voice {
                    self.barge_in_streak += 1;
                } else {
                    self.barge_in_streak = self.barge_in_streak.saturating_sub(1);
                }

                if self.barge_in_streak >= BARGE_IN_TRIGGER_FRAMES {
                    self.barge_in_streak = 0;
                    self.in_speech = true;
                    self.speech_frames = self.pre_roll.len();
                    self.silence_frames = 0;
                    self.buffer_16k.clear();
                    self.flush_pre_roll_into_buffer();
                    events.push(VadUpdate::BargeIn(ui_level));
                } else {
                    events.push(VadUpdate::Listening(ui_level));
                }
                continue;
            }

            self.barge_in_streak = 0;
            let is_speech = frame.vad_prob > 0.60 && frame.rms > 0.007;

            if is_speech {
                if !self.in_speech {
                    self.in_speech = true;
                    self.speech_frames = 0;
                    self.silence_frames = 0;
                    self.buffer_16k.clear();
                    self.flush_pre_roll_into_buffer();
                }
                self.speech_frames += 1;
                self.silence_frames = 0;
                self.buffer_16k.extend_from_slice(&frame.samples_16k);

                if self.buffer_16k.len() >= MAX_SPEECH_FRAMES * 160 {
                    let utterance = std::mem::take(&mut self.buffer_16k);
                    self.in_speech = false;
                    self.speech_frames = 0;
                    self.silence_frames = 0;
                    events.push(VadUpdate::UtteranceReady(utterance));
                } else {
                    events.push(VadUpdate::Speaking(ui_level));
                }
            } else if self.in_speech {
                self.silence_frames += 1;
                self.buffer_16k.extend_from_slice(&frame.samples_16k);

                if self.silence_frames >= SILENCE_LIMIT_FRAMES {
                    let utterance = std::mem::take(&mut self.buffer_16k);
                    let valid = self.speech_frames >= MIN_SPEECH_FRAMES;
                    self.in_speech = false;
                    self.speech_frames = 0;
                    self.silence_frames = 0;

                    if valid {
                        events.push(VadUpdate::UtteranceReady(utterance));
                    } else {
                        events.push(VadUpdate::Listening(ui_level));
                    }
                } else {
                    events.push(VadUpdate::Speaking(ui_level));
                }
            } else {
                self.push_pre_roll(frame.samples_16k);
                events.push(VadUpdate::Listening(ui_level));
            }
        }

        events
    }
}
