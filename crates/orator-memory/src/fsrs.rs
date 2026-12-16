/// Calificación de desempeño en una práctica o repaso (escala FSRS-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

#[derive(Debug, Clone, Copy)]
pub struct FsrsState {
    pub stability: f64,
    pub difficulty: f64,
    pub reps: u32,
    pub lapses: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct FsrsSchedule {
    pub next_state: FsrsState,
    pub interval_days: f64,
}

/// Planificador FSRS-5 ligero para calcular retención real sin rachas.
pub struct FsrsScheduler {
    desired_retention: f64,
}

impl FsrsScheduler {
    pub fn new(desired_retention: f64) -> Self {
        Self {
            desired_retention: desired_retention.clamp(0.70, 0.97),
        }
    }

    pub fn review(&self, state: FsrsState, rating: Rating, elapsed_days: f64) -> FsrsSchedule {
        let g = rating as u8 as f64;

        let (new_stability, new_difficulty, new_reps, new_lapses) = if state.reps == 0 {
            let init_s = match rating {
                Rating::Again => 0.4,
                Rating::Hard => 1.2,
                Rating::Good => 3.0,
                Rating::Easy => 7.0,
            };
            let init_d = (5.0 - (g - 3.0) * 1.1).clamp(1.0, 10.0);
            let lapses = if rating == Rating::Again { 1 } else { 0 };
            (init_s, init_d, 1, lapses)
        } else {
            let r = (1.0 + elapsed_days / (9.0 * state.stability.max(0.1))).powf(-1.0);
            let next_d = (state.difficulty - 0.6 * (g - 3.0)).clamp(1.0, 10.0);

            if rating == Rating::Again {
                let next_s = (state.stability * 0.35).max(0.4);
                (next_s, next_d, state.reps + 1, state.lapses + 1)
            } else {
                let modifier = match rating {
                    Rating::Hard => 0.8,
                    Rating::Good => 1.0,
                    Rating::Easy => 1.35,
                    Rating::Again => 0.35,
                };
                let growth = 1.0 + (11.0 - next_d) * 0.12 * (1.0 - r + 0.5) * modifier;
                let next_s = (state.stability * growth).max(state.stability + 0.5);
                (next_s, next_d, state.reps + 1, state.lapses)
            }
        };

        let factor = (self.desired_retention.powf(-1.0) - 1.0) * 9.0;
        let interval_days = (new_stability * factor).max(0.25);

        FsrsSchedule {
            next_state: FsrsState {
                stability: new_stability,
                difficulty: new_difficulty,
                reps: new_reps,
                lapses: new_lapses,
            },
            interval_days,
        }
    }
}
