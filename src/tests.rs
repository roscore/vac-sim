use super::*;
const R: Robot = Robot::PRESETS[0];
fn room(w: i32, h: i32) -> Plan {
    Plan {
        items: vec![Item::rect(Room, 0, 0, w, h)],
    }
}
fn run(p: &Plan) -> Simulation {
    Simulation::run(p, R, Mode::Zigzag).unwrap()
}
#[test]
fn under_clearance_boundary() {
    let mut p = room(1400, 1400);
    p.items.push(Item {
        mm: R.height - 1,
        ..Item::rect(Sofa, 0, 0, 1400, 1400)
    });
    assert_eq!(run(&p).clean, 0);
    p.items[1].mm += 1;
    assert_eq!(run(&p).coverage(), 100.);
}
#[test]
fn threshold_boundary() {
    let mut p = room(1000, 1000);
    p.items.push(Item::rect(Room, 1000, 0, 1000, 1000));
    p.items.push(Item {
        mm: R.climb,
        ..Item::rect(Threshold, 950, 0, 100, 1000)
    });
    assert_eq!(run(&p).report.verdict, Verdict::Good);
    p.items[2].mm += 1;
    assert_eq!(run(&p).report.verdict, Verdict::Blocked);
}
#[test]
fn narrow_corridor_diameter_boundary() {
    let p = room(350, 2000);
    assert_eq!(run(&p).coverage(), 100.);
    let larger = Robot { diameter: 351, ..R };
    assert!(
        Simulation::run(&p, larger, Mode::Zigzag)
            .unwrap()
            .path
            .is_empty()
    );
}
#[test]
fn coverage_math() {
    assert_eq!(percentage(3, 8), 37.5);
    assert_eq!(percentage(0, 0), 0.);
    assert_eq!(percentage(8, 3), 100.);
}
#[test]
fn boustrophedon_covers_empty_room() {
    let sim = run(&room(3000, 2400));
    assert_eq!(sim.area, 60 * 48);
    assert_eq!(sim.clean, sim.area);
    assert_eq!(sim.coverage(), 100.);
}
#[test]
fn invalid_inputs_are_rejected() {
    for v in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -1., 10000.] {
        assert!(Robot::from_inputs([v, 95., 20., 300.], false).is_none());
    }
    assert!(Simulation::run(&room(i32::MAX, 45), R, Mode::Random).is_none());
    assert!(Simulation::run(&room(350, 350), Robot { width: 0, ..R }, Mode::WallFollow).is_none());
    assert!(Plan::from_json("{\"items\":[]}").is_none());
    assert!(Plan::from_json("invalid").is_none());
}
#[test]
fn local_document_round_trip() {
    let p = Plan::sample();
    let json = p.to_json().unwrap();
    assert_eq!(Plan::from_json(&json), Some(p));
    assert!(Plan::from_json(&json.replacen("items", "unknown", 1)).is_none());
}
#[test]
fn routes_are_continuous_and_respect_obstacles() {
    let p = Plan::sample();
    for mode in [Mode::Zigzag, Mode::WallFollow, Mode::Random] {
        let s = Simulation::run(&p, R, mode).unwrap();
        println!("{mode:?} {:.1}% {} steps", s.coverage(), s.path.len());
        assert!(s.clean > 0 && s.clean < s.area);
        for pair in s.path.windows(2) {
            let (x, y) = point(pair[0]);
            let (a, b) = point(pair[1]);
            assert_eq!((x - a).abs() + (y - b).abs(), STEP);
            assert!(!p.items.iter().any(|o| o.blocks(R) && o.contains(x, y)));
        }
    }
}
#[test]
fn exclusions_do_not_count_as_dirty() {
    let mut p = room(2000, 1500);
    p.items.push(Item::rect(NoGo, 0, 0, 500, 1500));
    assert_eq!(run(&p).area, 30 * 30);
    assert_eq!(run(&p).coverage(), 100.);
}
#[test]
fn rotation_is_reversible() {
    let mut chair = Item::new(Sofa, 2500, 2500);
    let original = chair;
    for _ in 0..4 {
        chair.rotate()
    }
    assert_eq!(chair, original);
}

#[test]
fn sub_grid_clearance_is_checked_in_millimetres() {
    assert_eq!(run(&room(349, 1400)).report.verdict, Verdict::Blocked);
    let mut p = room(1000, 2000);
    p.items.push(Item::rect(Wall, 350, 0, 650, 2000));
    assert_eq!(run(&p).coverage(), 100.);
    p.items[1].x -= 1;
    assert!(run(&p).path.is_empty());
}
#[test]
fn sample_explains_clearance_and_compares_thresholds() {
    let p = Plan::sample();
    assert_eq!(run(&p).report.reason, "소파 하부 75 mm < 로봇 높이 95 mm");
    let limited = Robot { climb: 14, ..R };
    let s = Simulation::run(&p, limited, Mode::Zigzag).unwrap();
    assert_eq!(s.report.verdict, Verdict::Blocked);
    assert_eq!(s.report.reason, "문턱 15 mm > 등반 한계 14 mm");
}
#[test]
fn connected_rooms_and_disconnected_rooms() {
    let mut p = room(1000, 1000);
    p.items.push(Item::rect(Room, 1000, 0, 1000, 1000));
    assert_eq!(run(&p).coverage(), 100.);
    p.items[1].x += 1;
    assert_eq!(run(&p).report.verdict, Verdict::Blocked);
}
