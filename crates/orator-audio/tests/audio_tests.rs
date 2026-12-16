use orator_audio::{
    to_mono_and_resample, EnergyVad, SegmenterConfig, SpeechSegmenter,
};

#[test]
fn downmix_and_resample_48k_to_16k() {
    let stereo_48k = vec![0.5_f32; 960]; // 480 frames stereo
    let mono_16k = to_mono_and_resample(&stereo_48k, 2, 48000, 16000);
    assert_eq!(mono_16k.len(), 160);
    assert!((mono_16k[0] - 0.5).abs() < 1e-5);
}

#[test]
fn segmenter_emits_utterance_after_silence() {
    let vad = EnergyVad::new(0.05);
    let mut segmenter = SpeechSegmenter::new(
        vad,
        SegmenterConfig {
            sample_rate: 16000,
            silence_ms: 200,
            min_speech_ms: 100,
        },
    );

    let speech_frame = vec![0.2_f32; 1600]; // 100 ms de voz
    let silence_frame = vec![0.0_f32; 1600]; // 100 ms de silencio

    assert!(segmenter.push_frame(&speech_frame).is_none());
    assert!(segmenter.push_frame(&speech_frame).is_none());
    assert!(segmenter.push_frame(&silence_frame).is_none());

    let utterance = segmenter.push_frame(&silence_frame);
    assert!(utterance.is_some());
    assert_eq!(utterance.unwrap().len(), 6400);
}
