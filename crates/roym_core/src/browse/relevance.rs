//! The exchange's relevance key: text score, distance and freshness.
//! Integer points keep the cursor an `i64` like the other sorts.

/// Inputs of one row's relevance key. The weights are fixed constants here.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RelevanceInput {
    /// This row's text score, or `None` with no text query.
    pub text_score: Option<f64>,
    /// The best text score in this answer.
    pub best_text_score: f64,
    /// Metres from the query area's centre to the nearest stated area's
    /// centre; geometric queries only.
    pub distance_m: Option<u64>,
    /// The query area's radius in metres; a bbox uses half its diagonal.
    pub radius_m: u64,
    pub age_secs: u64,
    /// Always `None` here; the slot exists for a later semantic score.
    pub semantic: Option<i64>,
}

/// A higher key is a better match. Weights: text 1000, distance 300,
/// freshness 200, semantic 0 to 1000.
pub fn relevance_key(input: &RelevanceInput) -> i64 {
    let text = text_points(input);
    let distance = distance_points(input.distance_m, input.radius_m);
    let freshness = freshness_points(input.age_secs);
    let semantic = input.semantic.unwrap_or(0).clamp(0, 1000);
    text + distance + freshness + semantic
}

fn text_points(input: &RelevanceInput) -> i64 {
    if input.best_text_score <= 0.0 {
        return 0;
    }
    let Some(score) = input.text_score else { return 0 };
    if score < 0.0 {
        return 0;
    }
    let raw = 1000.0 * score / input.best_text_score;
    raw.clamp(0.0, 1000.0).round() as i64
}

fn distance_points(distance_m: Option<u64>, radius_m: u64) -> i64 {
    let Some(distance) = distance_m else { return 0 };
    if radius_m == 0 {
        return 0;
    }
    let remaining = radius_m.saturating_sub(distance.min(radius_m));
    (300u64.saturating_mul(remaining) / radius_m) as i64
}

fn freshness_points(age_secs: u64) -> i64 {
    let age_days = age_secs / 86_400;
    let kept = 90u64.saturating_sub(age_days.min(90));
    (200u64.saturating_mul(kept) / 90) as i64
}
