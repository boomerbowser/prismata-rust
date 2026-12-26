//! Every cue core publishes is read whole, for every system.

#![allow(
    clippy::panic,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use prismata_core::generated::haptics::HAPTICS;
use prismata_core::haptics::{ApplePattern, Beat, Cue, MacPattern, Plays, Weight, repeat_gap};
use prismata_core::json::Json;

fn records() -> &'static [Json] {
    HAPTICS
        .get("cues")
        .and_then(Json::as_array)
        .unwrap_or_default()
}

fn text(record: &'static Json, key: &str) -> Option<&'static str> {
    record.get(key).and_then(Json::as_str)
}

#[test]
fn the_cues_are_core_s_in_core_s_order() {
    let core: Vec<_> = records().iter().filter_map(|c| text(c, "id")).collect();
    let ours: Vec<_> = Cue::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(ours, core);
}

/// A name this library cannot read would come out as "nothing", so each answer
/// is held against core's own text.
#[test]
fn nothing_core_names_is_lost() {
    for (cue, record) in Cue::ALL.iter().zip(records()) {
        let silent = |key: &str| matches!(text(record, key), None | Some("None"));
        assert_eq!(
            cue.iphone() == Plays::Nothing,
            silent("ios"),
            "{cue:?}: iPhone"
        );
        assert_eq!(
            cue.pencil() == Plays::Nothing,
            silent("pencil"),
            "{cue:?}: iPad"
        );
        assert_eq!(
            cue.android_constant() == Plays::Nothing,
            silent("a34"),
            "{cue:?}: Android"
        );
        assert_eq!(
            cue.windows() == Plays::Nothing,
            silent("win"),
            "{cue:?}: Windows"
        );
        // Either core's own pattern, or one tick.
        assert_eq!(
            cue.tick().is_none(),
            text(record, "a30") == Some("*"),
            "{cue:?}: tick"
        );
        let named = text(record, "mac").map_or(0, |t| t.split(", ").count());
        assert_eq!(
            cue.mac().len(),
            if silent("mac") { 0 } else { named },
            "{cue:?}: Mac"
        );
        for (key, read) in [
            ("pattern", cue.pattern().len()),
            ("wave", cue.waveform().len()),
        ] {
            let core = record
                .get(key)
                .and_then(Json::as_array)
                .map_or(0, <[Json]>::len);
            assert!(
                core > 0 && read == core,
                "{cue:?}: {key} has {core}, {read} read"
            );
        }
    }
}

#[test]
fn a_few_are_read_as_core_wrote_them() {
    assert!(repeat_gap() > 0.0);
    assert!(Cue::Select.on_by_default() && !Cue::Tap.on_by_default());
    let [
        (first, MacPattern::Alignment),
        (second, MacPattern::LevelChange),
    ] = Cue::ToggleOn.mac()[..]
    else {
        panic!("{:?}", Cue::ToggleOn.mac());
    };
    assert!(first == 0.0 && second > 0.0);
    assert_eq!(Cue::Detent.iphone(), Plays::System(ApplePattern::Selection));
    assert_eq!(Cue::Tap.iphone(), Plays::Own);
    assert!(matches!(
        Cue::Tap.pencil(),
        Plays::System(ApplePattern::Impact(Weight::Soft, Some(s))) if s > 0.0 && s < 1.0
    ));
    assert!(matches!(
        Cue::Limit.pattern().as_slice(),
        [Beat::Tap { .. }, Beat::Hum { .. }]
    ));
}

/// Two patterns too close together are felt as one.
#[test]
fn a_mac_s_second_pattern_comes_after_core_s_smallest_gap() {
    let mut pairs = 0;
    for cue in Cue::ALL {
        if let [_, (later, _)] = cue.mac()[..] {
            pairs += 1;
            assert!(later >= repeat_gap(), "{cue:?}: {later} ms");
        }
    }
    assert!(pairs > 0);
}
