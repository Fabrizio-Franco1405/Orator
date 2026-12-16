use orator_memory::{FsrsScheduler, FsrsState, MemoryStore, Rating, ReviewCard};

#[test]
fn persists_profile_and_conversation_history() {
    let store = MemoryStore::open_in_memory().expect("Debe abrir SQLite en memoria");
    store.upsert_profile("en", "en-GB", "A1").unwrap();

    let profile = store.get_profile().unwrap().expect("Debe existir perfil");
    assert_eq!(profile.accent, "en-GB");
    assert_eq!(profile.cefr_level, "A1");

    let session_id = store.create_session().unwrap();
    store.append_message(session_id, "user", "Hello tutor").unwrap();
    store.append_message(session_id, "assistant", "Hello! How are you?").unwrap();

    let history = store.recent_messages(10).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].role, "user");
    assert_eq!(history[1].role, "assistant");
}

#[test]
fn fsrs_increases_interval_on_good_and_resets_on_again() {
    let scheduler = FsrsScheduler::new(0.90);
    let initial = FsrsState {
        stability: 0.0,
        difficulty: 5.0,
        reps: 0,
        lapses: 0,
    };

    let first = scheduler.review(initial, Rating::Good, 0.0);
    assert!(first.interval_days > 1.0);

    let second = scheduler.review(first.next_state, Rating::Good, first.interval_days);
    assert!(second.interval_days > first.interval_days);

    let lapsed = scheduler.review(second.next_state, Rating::Again, 2.0);
    assert!(lapsed.interval_days < second.interval_days);
    assert_eq!(lapsed.next_state.lapses, 1);
}

#[test]
fn returns_only_due_cards() {
    let store = MemoryStore::open_in_memory().unwrap();
    store
        .upsert_card(&ReviewCard {
            id: 0,
            concept: "preposition_at".into(),
            prompt: "Use at for exact times".into(),
            stability: 2.0,
            difficulty: 4.5,
            reps: 1,
            lapses: 0,
            due_at: "2026-01-01T00:00:00Z".into(),
        })
        .unwrap();

    let due = store.due_cards("2026-12-15T00:00:00Z", 10).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].concept, "preposition_at");
}
