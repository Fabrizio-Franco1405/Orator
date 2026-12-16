use orator_core::analysis::{parse_session_report, persist_session_report};
use orator_memory::MemoryStore;

#[test]
fn parses_and_persists_session_report_into_fsrs() {
    let raw = r#"```json
    {
      "summary": "Good introductory practice.",
      "mistakes": [
        {
          "spoken": "I am agree",
          "corrected": "I agree",
          "category": "verb_usage",
          "explanation": "Agree is a verb, do not use am before it."
        }
      ],
      "recommendations": ["Practice simple present verbs."],
      "next_activities": ["5-minute daily routine speaking drill."]
    }
    ```"#;

    let report = parse_session_report(raw).expect("Debe parsear JSON válido");
    assert_eq!(report.mistakes.len(), 1);

    let store = MemoryStore::open_in_memory().unwrap();
    let session_id = store.create_session().unwrap();
    persist_session_report(&store, session_id, &report).unwrap();

    let due = store.due_cards("2099-01-01T00:00:00Z", 10).unwrap();
    assert_eq!(due.len(), 1);
    assert!(due[0].concept.contains("I agree"));
}
