use orator_tts::{ClauseSegmenter, OpenAiCompatTtsClient};

#[test]
fn segmenter_splits_on_sentence_and_flushes_remainder() {
    let mut seg = ClauseSegmenter::new(15);

    assert!(seg.push_token("Hello ").is_empty());
    let first = seg.push_token("there! How are");
    assert_eq!(first, vec!["Hello there!"]);

    assert!(seg.push_token(" you").is_empty());
    let rest = seg.flush();
    assert_eq!(rest.as_deref(), Some("How are you"));
}

#[test]
fn segmenter_respects_min_chars_for_soft_punctuation() {
    let mut seg = ClauseSegmenter::new(20);

    // Coma demasiado temprana: no corta aún
    assert!(seg.push_token("Well, ").is_empty());

    // Al superar min_chars y encontrar coma, corta
    let clauses = seg.push_token("that is a great question, ");
    assert_eq!(clauses, vec!["Well, that is a great question,"]);
}

#[test]
fn client_rejects_empty_base_url() {
    assert!(OpenAiCompatTtsClient::new("   ".into(), 5000, None).is_err());
}
