use super::*;
use serde_json::json;

fn bar(id: FixtureId) -> PatchedFixtureSummary {
    let control = |attribute: &str, offset: u16, default_value: u16| {
        json!({
            "attribute": attribute, "channel_name": attribute, "geometry": null,
            "offsets": [offset], "resolution": "EightBit", "default_value": default_value,
        })
    };
    serde_json::from_value(json!({
        "id": id, "label": format!("BAR-{id}"), "profile_source_path": "memory://bar",
        "profile_name": "Bar", "manufacturer": "Syndocal", "mode_name": "RGBA",
        "universe": 0, "address": id * 10, "group_ids": ["bar"],
        "position": { "x": id as f32, "y": 0.0, "z": 0.0 },
        "rotation": { "pitch": 0.0, "yaw": 0.0, "roll": 0.0 },
        "geometries": [],
        "controls": [
            control("ColorAdd_R", 1, 0), control("ColorAdd_G", 2, 0),
            control("ColorAdd_B", 3, 0), control("ColorAdd_A", 4, 0),
            control("Dimmer", 5, 0),
        ],
        "attribute_values": [], "highlighted": false, "soloed": false, "parked": false,
    }))
    .expect("bar fixture")
}

fn line(group: &str) -> EffectParamsSnapshot {
    serde_json::from_value(json!({ "Color": {
        "label": "Line", "fixture_ids": [], "target_group_ids": [group],
        "stops": [
            { "position": 0.0, "color": { "red": 0, "green": 0, "blue": 0 } },
            { "position": 1.0, "color": { "red": 65535, "green": 65535, "blue": 65535 } },
        ],
        "algorithm": "Cycle", "interpolation": "Rgb", "period_ms": 435,
        "clock_sync": { "beats": 1.0 }, "phase": 0.0, "fixture_spread": 0.0,
        "blend_mode": "Override",
        "spatial_pattern": { "parameter_model_version": 1, "recipe": { "KnightRider": {
            "size": 22.0, "gradient": 40.0, "fading": true, "go_outside": true, "one_way": true,
        } } },
    } }))
    .expect("line effect")
}

#[test]
fn spatial_colour_runs_across_the_fixtures_over_the_stored_values() {
    let fixtures = (1..=6).map(bar).collect::<Vec<_>>();
    let preview = EffectPreview::new(&fixtures, &[line("missing"), line("bar")]);
    let amber = u16::MAX;
    let base = fixtures
        .iter()
        .map(|fixture| {
            (
                fixture.id,
                HashMap::from([
                    ("ColorAdd_A".to_string(), amber),
                    ("Dimmer".to_string(), 1234),
                ]),
            )
        })
        .collect::<HashMap<_, _>>();
    // 120 bpm: one pass takes 500 ms.
    let brightest = |elapsed_ms: f64| {
        let sample = preview.sample(&base, 120.0, elapsed_ms);
        let red = |id: FixtureId| {
            sample
                .iter()
                .find(|value| value.fixture_id == id && value.attribute == "ColorAdd_R")
                .map_or(0, |value| value.value)
        };
        let levels = (1..=6).map(red).collect::<Vec<_>>();
        let peak = levels.iter().copied().max().unwrap();
        assert!(peak > 0, "the line is on the bars at {elapsed_ms} ms");
        assert!(
            levels.iter().any(|level| *level < peak),
            "the bars differ: {levels:?}"
        );
        assert!(sample.iter().all(|value| value.attribute != "Dimmer"));
        assert_eq!(
            sample
                .iter()
                .filter(|value| value.attribute == "ColorAdd_A" && value.value == 0)
                .count(),
            6,
            "the colour FX turns the stored amber off",
        );
        levels.iter().position(|level| *level == peak).unwrap()
    };
    assert_ne!(brightest(125.0), brightest(375.0), "the line travels");
    assert_eq!(
        brightest(125.0),
        brightest(625.0),
        "and repeats on the beat"
    );
}

#[test]
fn an_effect_without_targets_changes_nothing() {
    let preview = EffectPreview::new(&[bar(1)], &[line("missing")]);
    assert!(preview.sample(&HashMap::new(), 120.0, f64::NAN).is_empty());
}

#[test]
fn plain_colour_covers_every_cell_of_a_bar() {
    let mut fixture = bar(1);
    for cell in 2..=8_u16 {
        for (offset, component) in ["R", "G", "B", "A"].into_iter().enumerate() {
            let mut control = fixture.controls[offset].clone();
            control.attribute = format!("ColorAdd_{component}{cell}");
            control.offsets = vec![cell * 4 + offset as u16];
            fixture.controls.push(control);
        }
    }
    let EffectParamsSnapshot::Color(mut request) = line("bar") else {
        unreachable!("a colour effect");
    };
    request.spatial_pattern = None;
    for stop in &mut request.stops {
        stop.color = ColorEffectColor {
            red: 10_000,
            green: 20_000,
            blue: 30_000,
        };
    }
    let base = HashMap::from([(
        1,
        fixture
            .controls
            .iter()
            .map(|control| (control.attribute.clone(), u16::MAX))
            .collect::<HashMap<_, _>>(),
    )]);
    let preview = EffectPreview::new(&[fixture], &[EffectParamsSnapshot::Color(request)]);
    let sample = preview.sample(&base, 120.0, 100.0);
    for (component, level) in [("R", 10_000), ("G", 20_000), ("B", 30_000), ("A", 0)] {
        let cells = sample
            .iter()
            .filter(|value| {
                value
                    .attribute
                    .starts_with(&format!("ColorAdd_{component}"))
                    && value.value == level
            })
            .count();
        assert_eq!(cells, 8, "{component} reaches all 8 cells");
    }
    assert_eq!(sample.len(), 32, "the dimmer stays as stored");
}
