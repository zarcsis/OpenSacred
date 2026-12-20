use std::collections::HashMap;

use serde_json::json;

use super::*;

fn clip(name: &str, slots: &[u16], length: f32) -> motions::Clip {
    motions::Clip {
        name: name.to_owned(),
        slots: slots.to_vec(),
        length,
    }
}

/// A warrior's three clips and one without a slot, the bow's shot with a factor of its own.
fn warrior() -> Listing {
    Listing::of(
        76,
        "models/models/0001-warrior.glb".to_owned(),
        vec![
            clip("W_SHOT", &[95], 1.25),
            clip("W_SPARE", &[], 0.5),
            clip("W_RUN", &[40], 0.75),
            clip("W_IDLE", &[14, 1], 2.0),
        ],
        &HashMap::from([("W_SHOT".to_owned(), 1.5)]),
    )
}

#[test]
fn the_clips_go_by_their_lowest_slot_and_take_their_motions_factors() {
    let listing = warrior();
    let names: Vec<&str> = listing
        .clips
        .iter()
        .map(|listed| listed.clip.name.as_str())
        .collect();
    assert_eq!(names, ["W_IDLE", "W_RUN", "W_SHOT", "W_SPARE"]);
    let factors: Vec<f32> = listing.clips.iter().map(|listed| listed.factor).collect();
    assert_eq!(factors, [1.0, 1.0, 1.5, 1.0]);
}

#[test]
fn the_listing_prints_a_line_a_clip_and_gives_the_same_as_json() {
    let listing = warrior();
    assert_eq!(
        listing.lines(),
        [
            "creature 76: models/models/0001-warrior.glb, 4 clips",
            "  W_IDLE  slots 14 1  2.00 s",
            "  W_RUN  slots 40  0.75 s",
            "  W_SHOT  slots 95  1.25 s  factor 1.50",
            "  W_SPARE  slots none  0.50 s",
        ]
    );
    assert_eq!(
        listing.json(),
        json!({
            "creature": 76,
            "model": "models/models/0001-warrior.glb",
            "clips": [
                {"name": "W_IDLE", "slots": [14, 1], "length": 2.0, "factor": 1.0},
                {"name": "W_RUN", "slots": [40], "length": 0.75, "factor": 1.0},
                {"name": "W_SHOT", "slots": [95], "length": 1.25, "factor": 1.5},
                {"name": "W_SPARE", "slots": [], "length": 0.5, "factor": 1.0},
            ],
        })
    );
}
