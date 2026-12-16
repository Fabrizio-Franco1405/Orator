use orator_stt::{encode_pcm16_wav, WhisperServerClient};

#[test]
fn wav_encoder_builds_valid_header_and_payload() {
    let samples = vec![0.0_f32, 0.5, -0.5, 1.0];
    let wav = encode_pcm16_wav(&samples, 16000).expect("Debe codificar WAV válido");

    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(wav.len(), 44 + samples.len() * 2);
}

#[test]
fn wav_encoder_rejects_empty_audio() {
    assert!(encode_pcm16_wav(&[], 16000).is_err());
}

#[test]
fn client_rejects_empty_base_url() {
    assert!(WhisperServerClient::new("   ".into(), 5000).is_err());
}
