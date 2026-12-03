//! Mouse-driven tests of the real parameter panel (M-14, T-VAL-3): every control changes
//! exactly the setting on its label, and looking at a control never changes anything.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, vec2};
use sim::{ScenarioConfig, TraitId};

use super::{TraitChart, UiState, charts, controls, inspector, params};
use crate::driver::{DriverLimits, Speed};
use crate::presets;
use crate::render::ColorBy;
use crate::session::Session;

type View = fn(&mut egui::Ui, &mut Session, &mut UiState);

/// Draws one part of the interface in a window large enough to need no scrolling.
struct Panel {
    view: View,
    size: egui::Vec2,
    ctx: egui::Context,
    session: Session,
    state: UiState,
}

impl Panel {
    fn with_view(config: ScenarioConfig, seed: u64, view: View, size: egui::Vec2) -> Self {
        Self {
            view,
            size,
            ctx: egui::Context::default(),
            session: Session::new(config, seed, DriverLimits::default()).expect("valid"),
            state: UiState::new(presets::all().0),
        }
    }

    /// The parameter panel with both collapsed sections opened.
    fn new(config: ScenarioConfig, seed: u64) -> Self {
        let mut panel = Self::with_view(config, seed, params::panel, vec2(360.0, 4000.0));
        for header in ["Advanced", "More parameters"] {
            let at = panel.find(header).expect("section header");
            panel.click(at);
            for _ in 0..30 {
                panel.frame(vec![]); // let the opening animation finish
            }
        }
        panel
    }

    /// One frame; returns every piece of text drawn, with its center-left position.
    fn frame(&mut self, events: Vec<Event>) -> Vec<(Pos2, String)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            predicted_dt: 0.1,
            ..Default::default()
        };
        let (view, session, state) = (self.view, &mut self.session, &mut self.state);
        let mut output = self.ctx.run_ui(input, |ui| view(ui, session, state));
        output.textures_delta.clear();
        fn texts(shape: &Shape, out: &mut Vec<(Pos2, String)>) {
            match shape {
                Shape::Text(t) => out.push((
                    t.pos + vec2(2.0, t.galley.size().y * 0.5),
                    t.galley.text().to_string(),
                )),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        output.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
        out
    }

    fn find(&mut self, text: &str) -> Option<Pos2> {
        self.frame(vec![]);
        self.frame(vec![])
            .into_iter()
            .find(|(_, t)| t == text)
            .map(|(p, _)| p)
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Self::button(at, true)]);
        self.frame(vec![Self::button(at, false)]);
        self.frame(vec![]);
    }

    fn press(&mut self, text: &str) {
        let at = self
            .find(text)
            .unwrap_or_else(|| panic!("no control labelled {text}"));
        self.click(at);
    }

    fn drag(&mut self, from: Pos2, dx: f32) {
        let to = from + vec2(dx, 0.0);
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![Self::button(from, true)]);
        self.frame(vec![Event::PointerMoved(from + vec2(dx * 0.5, 0.0))]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![Self::button(to, false)]);
        self.frame(vec![]);
    }
}

/// Every setting as `section.key -> text`, from the saved form.
fn flat(config: &ScenarioConfig, seed: u64) -> BTreeMap<String, String> {
    let mut section = String::new();
    let mut out = BTreeMap::from([("run seed".to_string(), seed.to_string())]);
    for line in config
        .to_toml_string()
        .unwrap_or_else(|e| format!("UNSAVEABLE = {e}"))
        .lines()
    {
        if let Some(name) = line.strip_prefix('[') {
            section = name.trim_end_matches(']').to_string();
        } else if let Some((key, value)) = line.split_once(" = ") {
            out.insert(format!("{section}.{key}"), value.to_string());
        }
    }
    out
}

/// Keys whose saved text differs.
fn changed(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter(|key| a.get(*key) != b.get(*key))
        .cloned()
        .collect()
}

/// Every numeric control: its label, and the settings its boxes change from left to right.
const CONTROLS: &[(&str, &[&str])] = &[
    ("prey", &["species.prey.start.count"]),
    ("predators", &["species.predator.start.count"]),
    ("food abundance", &["food.abundance"]),
    (
        "Speed",
        &[
            "species.prey.speed.mean",
            "species.prey.speed.spread",
            "species.predator.speed.mean",
            "species.predator.speed.spread",
        ],
    ),
    (
        "Size",
        &[
            "species.prey.size.mean",
            "species.prey.size.spread",
            "species.predator.size.mean",
            "species.predator.size.spread",
        ],
    ),
    (
        "Sense range",
        &[
            "species.prey.sense.mean",
            "species.prey.sense.spread",
            "species.predator.sense.mean",
            "species.predator.sense.spread",
        ],
    ),
    ("probability", &["mutation.probability"]),
    ("magnitude (σ)", &["mutation.magnitude"]),
    ("size ratio", &["predation.size_ratio"]),
    ("capture radius", &["predation.capture_radius"]),
    ("water level", &["terrain.water_level"]),
    ("regrowth / tick", &["food.regrowth_per_tick"]),
    ("max per cell", &["food.max_per_cell"]),
    ("starting fraction", &["food.initial_fraction"]),
    ("intake / tick", &["food.intake_per_tick"]),
    ("energy / food", &["food.energy_per_unit"]),
    ("capacity / size", &["energy.capacity"]),
    ("base", &["energy.base"]),
    ("size", &["energy.size"]),
    ("move", &["energy.move"]),
    ("sense", &["energy.sense"]),
    ("efficiency", &["predation.efficiency"]),
    ("content / size", &["predation.content"]),
    ("threshold", &["reproduction.threshold"]),
    (
        "offspring energy",
        &["reproduction.offspring_energy_fraction"],
    ),
    ("overhead", &["reproduction.overhead"]),
    ("spawn radius", &["reproduction.spawn_radius"]),
    ("rock level", &["terrain.rock_level"]),
    ("feature scale", &["terrain.feature_scale"]),
    ("decision interval (ticks)", &["behavior.decision_interval"]),
    (
        "threat check interval (ticks)",
        &["behavior.threat_interval"],
    ),
    ("wander speed", &["behavior.wander_speed_fraction"]),
    (
        "expansions / request",
        &["navigation.expansions_per_request"],
    ),
    ("expansions / tick", &["navigation.budget_per_tick"]),
    ("stuck window (ticks)", &["navigation.stuck_window"]),
    ("unreachable for (ticks)", &["navigation.unreachable_ticks"]),
    (
        "prey max age (s, 0 = off)",
        &["species.prey.max_age_seconds"],
    ),
    (
        "predator max age (s, 0 = off)",
        &["species.predator.max_age_seconds"],
    ),
    ("population safety cap", &[".population_cap"]),
    ("starts at (simulated minutes)", &["famine.at_tick"]),
    ("food cap multiplier", &["famine.food_multiplier"]),
    // Seeds are text fields, covered by `seeds_are_exact_and_fixing_the_map_keeps_it`.
    ("terrain seed", &[]),
    ("run seed", &[]),
];

/// The famine preset (every control visible) with values longer than a short display.
fn awkward() -> ScenarioConfig {
    let (presets, _) = presets::all();
    let famine = presets.into_iter().find(|p| p.config.famine.is_some());
    let mut c = famine.expect("famine preset").config;
    c.food.regrowth_per_tick = 0.001_234_5;
    c.energy.base = 0.031_234;
    c.mutation.magnitude = 0.073_137;
    c.species.prey.speed.mean = 1.234_567;
    c.species.predator.sense.spread = 0.987_654;
    c.terrain.water_level = 0.251_234;
    c.terrain.feature_scale = 96.123_4;
    c.predation.content = 7.654_321;
    c.famine.as_mut().expect("famine").at_tick = 36_007;
    c
}

/// Viewing the panel changes nothing; clicking into any number box and away again changes
/// nothing; dragging it changes its own setting and no other.
#[test]
fn every_control_changes_only_the_setting_on_its_label() {
    let mut panel = Panel::new(awkward(), 1);
    let before = flat(&panel.session.draft, panel.session.draft_seed);
    let texts = panel.frame(vec![]);
    assert!(
        !panel.session.has_pending_changes(),
        "viewing changed something"
    );
    let blank = panel.find("Starting conditions").expect("heading");

    let mut tested = BTreeSet::new();
    for (at, number) in texts.iter().filter(|(_, t)| t.parse::<f64>().is_ok()) {
        let mut row: Vec<&(Pos2, String)> = texts
            .iter()
            .filter(|(p, _)| (p.y - at.y).abs() < 8.0)
            .collect();
        row.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let (label, keys) = CONTROLS
            .iter()
            .find(|(label, _)| row.iter().any(|(_, t)| t == label))
            .unwrap_or_else(|| panic!("a control is missing from CONTROLS: {row:?}"));
        let boxes = row.iter().filter(|(_, t)| t.parse::<f64>().is_ok());
        let position = boxes.take_while(|(p, _)| p.x < at.x).count();
        tested.insert(*label);

        panel.click(*at);
        panel.click(blank);
        let after = flat(&panel.session.draft, panel.session.draft_seed);
        assert_eq!(
            changed(&before, &after),
            [""; 0],
            "{label}: clicked {number} and left"
        );

        if let Some(key) = keys.get(position) {
            // Away from the nearest end of the range.
            let start = *at + vec2(6.0, 0.0);
            for dx in [40.0, -40.0] {
                panel.drag(start, dx);
                let after = flat(&panel.session.draft, panel.session.draft_seed);
                let keys = changed(&before, &after);
                panel.session.revert_draft();
                panel.frame(vec![]);
                if !keys.is_empty() {
                    assert_eq!(keys, [key.to_string()], "{label}: dragged {number}");
                    break;
                }
                assert!(dx > 0.0, "{label}: dragging {number} does nothing");
            }
        }
    }
    let expected: BTreeSet<&str> = CONTROLS.iter().map(|(label, _)| *label).collect();
    assert_eq!(tested, expected, "every listed control was found and used");

    // While running, the same gestures change nothing.
    panel.session.play();
    for (at, _) in texts.iter().filter(|(_, t)| t.parse::<f64>().is_ok()) {
        panel.drag(*at + vec2(6.0, 24.0), 40.0); // the Pause button shifts rows down
    }
    assert!(
        !panel.session.has_pending_changes(),
        "read-only while running"
    );
}

#[test]
fn seeds_are_exact_and_fixing_the_map_keeps_it() {
    let mut config = presets::baseline().config;
    config.terrain.seed = None;
    for run_seed in [1, 2, 3] {
        let mut panel = Panel::new(config.clone(), run_seed);
        let map = panel.session.simulation().terrain().clone();
        let seed = panel.session.simulation().terrain_seed();
        let checkbox = panel.find("Fixed terrain seed").expect("checkbox");
        panel.click(checkbox);
        assert_eq!(panel.session.draft.terrain.seed, Some(seed));
        let field = panel
            .find(&seed.to_string())
            .expect("the exact seed is shown");
        let blank = panel.find("Starting conditions").expect("heading");
        panel.click(field);
        panel.click(blank);
        assert_eq!(
            panel.session.draft.terrain.seed,
            Some(seed),
            "looked at, not changed"
        );
        panel
            .session
            .reset()
            .expect("the seed is valid in a scenario");
        assert_eq!(
            panel.session.simulation().terrain(),
            &map,
            "run seed {run_seed}"
        );

        // Typing replaces it exactly.
        panel.click(field);
        let select_all = Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        panel.frame(vec![select_all]);
        panel.frame(vec![Event::Text("9007199254740993".into())]); // 2^53 + 1
        panel.click(blank);
        assert_eq!(
            panel.session.draft.terrain.seed,
            Some(9_007_199_254_740_993)
        );
    }
}

/// Opening the Scenarios window changes nothing, and text edits are not model changes.
#[test]
fn the_scenarios_window_does_not_change_parameters() {
    let mut panel = Panel::new(presets::baseline().config, 1);
    panel.session.new_seed(4_242).expect("valid");
    panel.state.show_scenarios = true;
    let ctx = panel.ctx.clone();
    let (session, state) = (&mut panel.session, &mut panel.state);
    let mut output = ctx.clone().run_ui(RawInput::default(), |_| {
        super::scenarios::window(&ctx, session, state);
    });
    output.textures_delta.clear();
    session.draft.description = "Edited".to_string();
    assert!(!session.has_pending_changes());
    assert_eq!(
        session.draft_to_save().seed,
        Some(4_242),
        "the shown seed is saved"
    );
}

/// M-11, M-15: every control in the top bar does what it says.
#[test]
fn the_control_bar_works() {
    let config = presets::baseline().config;
    let mut bar = Panel::with_view(config, 1, controls::top_bar, vec2(1600.0, 600.0));
    bar.press("Step");
    assert_eq!(bar.session.simulation().tick(), 1);
    bar.press("▶ Play");
    assert!(!bar.session.driver().is_paused());
    bar.press("⏸ Pause");
    assert!(bar.session.driver().is_paused());
    bar.press("⟲ Reset");
    assert_eq!(
        (bar.session.simulation().tick(), bar.session.run_seed()),
        (0, 1)
    );
    bar.press("New seed");
    assert_ne!(bar.session.run_seed(), 1);
    for (label, speed) in ["2×", "5×", "10×", "Max", "1×"].into_iter().zip([
        Speed::X2,
        Speed::X5,
        Speed::X10,
        Speed::Max,
        Speed::X1,
    ]) {
        bar.press(label);
        assert_eq!(bar.session.driver().speed(), speed);
    }
    bar.press("Fit map");
    assert!(bar.state.fit_requested);
    bar.press("Food");
    assert!(!bar.state.show_food);
    bar.press("Color: Species");
    bar.press("Size");
    assert_eq!(bar.state.color_by, ColorBy::Trait(TraitId::Size));
    bar.press("Scenarios…");
    bar.press("About");
    bar.press("Perf (F3)");
    let state = &bar.state;
    assert!(state.show_scenarios && state.show_about && state.show_overlay);

    bar.press("Baseline predator-prey");
    bar.press("Famine");
    assert_eq!(bar.session.applied().name, "Famine");
    assert!(bar.session.driver().is_paused() && !bar.session.has_pending_changes());
}

/// M-12, M-13, S-08: the inspector's and charts' controls.
#[test]
fn inspector_and_chart_controls_work() {
    let config = presets::baseline().config;
    let size = vec2(900.0, 900.0);
    let mut panel = Panel::with_view(
        config.clone(),
        1,
        |u, s, st| inspector::panel(u, s, st),
        size,
    );
    panel.state.selected = Some(2_003);
    panel.press("Follow");
    assert!(panel.state.follow_selected);
    panel.press("Clear (Esc)");
    assert!(panel.state.selected.is_none() && !panel.state.follow_selected);

    let mut panel = Panel::with_view(config, 1, |u, s, st| charts::panel(u, s, st), size);
    for chart in TraitChart::ALL {
        panel.press(chart.label());
        assert_eq!(panel.state.trait_chart, chart);
    }
}

/// M-11, T-DET-4: speed only decides how fast ticks run. Run the baseline at each speed
/// with uneven frames, every panel on screen and a Reset between runs: after every frame
/// the state is exactly that of plain stepping to the same tick.
#[test]
fn speed_never_changes_the_results() {
    const TICKS: usize = 900;
    let config = presets::baseline().config.clone();
    let mut direct = sim::Simulation::new(&config, 1).expect("valid");
    let mut expected = vec![direct.state_hash()];
    for _ in 0..TICKS + 600 {
        direct.step();
        expected.push(direct.state_hash());
    }

    let view: View = |ui, session, state| {
        controls::top_bar(ui, session, state);
        controls::status_bar(ui, session);
        params::panel(ui, session, state);
        charts::panel(ui, session, state);
    };
    let mut panel = Panel::with_view(config, 1, view, vec2(1600.0, 4000.0));
    // The last run changes speed as it goes.
    for run in 0..=Speed::ALL.len() {
        panel.session.reset().expect("valid");
        panel.session.play();
        let mut frame = 0;
        while (panel.session.simulation().tick() as usize) < TICKS {
            let speed = Speed::ALL[if run < Speed::ALL.len() {
                run
            } else {
                frame / 7 % 5
            }];
            if panel.session.driver().speed() != speed {
                panel.session.set_speed(speed);
            }
            let millis = [16, 17, 33, 5, 120, 16, 400][frame % 7];
            let mut ticks_of_work = 0;
            panel
                .session
                .frame(std::time::Duration::from_millis(millis), || {
                    ticks_of_work += 1;
                    std::time::Duration::from_millis(ticks_of_work)
                });
            panel.frame(vec![]);
            let tick = panel.session.simulation().tick() as usize;
            assert_eq!(
                panel.session.state_hash(),
                expected[tick],
                "run {run}, {speed:?}, tick {tick}"
            );
            frame += 1;
        }
        panel.session.pause();
        let charted = panel.session.simulation().metrics().samples();
        assert_eq!(charted, &direct.metrics().samples()[..charted.len()]);
        assert!(!panel.session.has_pending_changes(), "run {run}");
    }
}
