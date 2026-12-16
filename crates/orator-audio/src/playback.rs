use crate::error::AudioError;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Reproduce un tono suave de prueba (dos notas armónicas con fade-in/out) en el dispositivo de salida activo.
pub fn play_test_tone(device_name: Option<&str>) -> Result<(), AudioError> {
    let host = cpal::default_host();
    let device = if let Some(target_name) = device_name {
        host.output_devices()
            .ok()
            .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(target_name)))
            .or_else(|| host.default_output_device())
            .ok_or(AudioError::NoInputDevice)?
    } else {
        host.default_output_device().ok_or(AudioError::NoInputDevice)?
    };

    let config = device.default_output_config()?;
    let sample_rate = config.sample_rate().0 as f32;
    let channels = config.channels() as usize;
    let sample_format = config.sample_format();

    let total_samples = (sample_rate * 0.42) as usize;
    let half_samples = (sample_rate * 0.18) as usize;
    let cursor = Arc::new(Mutex::new(0usize));

    let next_sample = {
        let cursor = cursor.clone();
        move || -> f32 {
            let mut idx = cursor.lock().unwrap();
            let i = *idx;
            if i >= total_samples {
                return 0.0;
            }
            *idx += 1;

            let freq = if i < half_samples { 523.25 } else { 659.25 }; // C5 -> E5 suave
            let t = i as f32 / sample_rate;
            let env = if i < 800 {
                i as f32 / 800.0
            } else if i > total_samples.saturating_sub(2400) {
                (total_samples - i) as f32 / 2400.0
            } else {
                1.0
            };
            (2.0 * PI * freq * t).sin() * 0.14 * env
        }
    };

    let err_fn = |_| {};
    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(channels) {
                    let s = next_sample();
                    for out in frame.iter_mut() {
                        *out = s;
                    }
                }
            },
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_output_stream(
            &config.into(),
            move |data: &mut [i16], _| {
                for frame in data.chunks_mut(channels) {
                    let s = (next_sample() * i16::MAX as f32) as i16;
                    for out in frame.iter_mut() {
                        *out = s;
                    }
                }
            },
            err_fn,
            None,
        )?,
        _ => return Err(AudioError::UnsupportedSampleFormat),
    };

    stream.play()?;
    std::thread::sleep(Duration::from_millis(480));
    Ok(())
}
