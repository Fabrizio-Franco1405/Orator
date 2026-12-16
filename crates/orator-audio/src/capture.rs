use crate::error::AudioError;
use crate::resampler::to_mono_and_resample;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use tokio::sync::mpsc;
use tracing::{error, info, warn};

const AUDIO_CHANNEL_CAPACITY: usize = 64;

pub struct AudioCapture {
    _stream: Stream,
    pub rx: mpsc::Receiver<Vec<f32>>,
}

impl AudioCapture {
    pub fn start(target_sample_rate: u32) -> Result<Self, AudioError> {
        Self::start_with_device(None, target_sample_rate)
    }

    pub fn start_with_device(
        device_name: Option<&str>,
        target_sample_rate: u32,
    ) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = if let Some(target_name) = device_name {
            host.input_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target_name)))
                .or_else(|| host.default_input_device())
                .ok_or(AudioError::NoInputDevice)?
        } else {
            host.default_input_device().ok_or(AudioError::NoInputDevice)?
        };

        let active_name = device.name().unwrap_or_else(|_| "Unknown".to_string());
        let config = device.default_input_config()?;
        let source_rate = config.sample_rate().0;
        let channels = config.channels() as usize;
        let sample_format = config.sample_format();

        info!(
            device = %active_name,
            source_rate,
            target_sample_rate,
            channels,
            "Iniciando captura de micrófono"
        );

        let (tx, rx) = mpsc::channel::<Vec<f32>>(AUDIO_CHANNEL_CAPACITY);
        let err_fn = |err| error!(error = %err, "Error en el stream de entrada de audio");

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config.into(),
                move |data: &[f32], _| {
                    let processed = to_mono_and_resample(data, channels, source_rate, target_sample_rate);
                    if tx.try_send(processed).is_err() {
                        warn!("Buffer de audio lleno, descartando frame");
                    }
                },
                err_fn,
                None,
            )?,
            SampleFormat::I16 => device.build_input_stream(
                &config.into(),
                move |data: &[i16], _| {
                    let floats: Vec<f32> = data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                    let processed = to_mono_and_resample(&floats, channels, source_rate, target_sample_rate);
                    if tx.try_send(processed).is_err() {
                        warn!("Buffer de audio lleno, descartando frame");
                    }
                },
                err_fn,
                None,
            )?,
            _ => return Err(AudioError::UnsupportedSampleFormat),
        };

        stream.play()?;

        Ok(Self {
            _stream: stream,
            rx,
        })
    }
}
