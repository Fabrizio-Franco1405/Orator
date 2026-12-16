use reqwest::multipart;
use std::time::Duration;

fn encode_wav_16khz_mono(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let file_len = 36 + data_len;
    let mut buf = Vec::with_capacity(44 + data_len as usize);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&file_len.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&16000u32.to_le_bytes());
    buf.extend_from_slice(&32000u32.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let i16_sample = (clamped * i16::MAX as f32) as i16;
        buf.extend_from_slice(&i16_sample.to_le_bytes());
    }
    buf
}

fn clean_transcript(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || (trimmed.starts_with("[") && trimmed.ends_with("]"))
        || (trimmed.starts_with("(") && trimmed.ends_with(")"))
    {
        return String::new();
    }
    trimmed.replace("[BLANK_AUDIO]", "").trim().to_string()
}

pub async fn transcribe_pcm_16k(samples: &[f32]) -> Result<String, String> {
    let wav = encode_wav_16khz_mono(samples);
    let part = multipart::Part::bytes(wav)
        .file_name("speech.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;

    let form = multipart::Form::new()
        .part("file", part)
        .text("response_format", "json");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post("http://127.0.0.1:8081/inference")
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Whisper STT unreachable on port 8081: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Whisper STT HTTP {}", resp.status()));
    }

    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let raw = json["text"].as_str().unwrap_or("");
    Ok(clean_transcript(raw))
}
