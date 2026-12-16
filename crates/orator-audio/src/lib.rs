pub mod capture;
pub mod denoise;
pub mod devices;
pub mod error;
pub mod playback;
pub mod resampler;
pub mod vad;

pub use capture::AudioCapture;
pub use denoise::{DenoisedFrame, NeuralDenoiser, RNNOISE_FRAME_SIZE, RNNOISE_SAMPLE_RATE};
pub use devices::{
    list_input_devices, list_output_devices, set_active_input_device, set_active_output_device,
};
pub use error::AudioError;
pub use playback::play_test_tone;
pub use resampler::to_mono_and_resample;
pub use vad::{EnergyVad, SegmenterConfig, SpeechSegmenter, VoiceActivityDetector};
