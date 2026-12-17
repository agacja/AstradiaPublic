use super::*;
use crate::platform::{
    charts::date,
    tests::{call, database, drop_database, platform_on},
};
use serde_json::json;

const BIRTHS: [(&str, f64, f64); 4] = [
    ("1990-06-15T10:30:00Z", 52.2297, 21.0122),
    ("1992-10-24T06:05:00Z", 52.2297, 21.0122),
    ("1979-08-02T03:15:00Z", 40.7, -74.),
    ("2001-12-12T12:00:00Z", -33.9, 151.2),
];
const PURPOSES: [Purpose; 9] = [
    Purpose::Date,
    Purpose::Talk,
    Purpose::Ask,
    Purpose::Trip,
    Purpose::Start,
    Purpose::Sign,
    Purpose::Party,
    Purpose::Wedding,
    Purpose::Rest,
];
const NOW: &str = "2026-12-04T10:00:00.000Z";

fn person(birth: (&str, f64, f64), friend: Option<&str>) -> Chosen {
    let at = date(birth.0).unwrap();
    Chosen {
        friend: friend.map(str::to_owned),
        chart: eph::chart(at, birth.1, birth.2).unwrap(),
        hour_known: true,
    }
}
fn plea(purpose: Purpose, year: i32, month: u32) -> Plea {
    Plea {
        purpose,
        year,
        month,
        offset: 60 * 60_000,
        place: Some(((52.2, 21.), "where you are")),
        now: date(NOW).unwrap().timestamp_millis(),
    }
}
/// A real month, read for a member and a friend.
fn month(purpose: Purpose, year: i32, month: u32) -> Answer {
    let plea = plea(purpose, year, month);
    let path = path_over(&plea).unwrap();
    let people = [person(BIRTHS[0], None), person(BIRTHS[1], Some("ben"))];
    read(&path, &plea, &people).unwrap()
}

/// A sky in which every planet stands at 10 degrees of Aries and only the
/// Moon moves, twelve degrees a day, from 24 degrees of Pisces at the first
/// noon. It comes into Aries two days later, meets everything at once ten
/// degrees on, and has nothing left to meet before Taurus, where it meets
/// nothing at all.
fn made_up(days: i64) -> Path {
    let noons = (-1..=days)
        .map(|d| {
            let mut day = transits::Day {
                lon: [10.; 10],
                speed: [0.; 10],
            };
            day.lon[MOON] = norm(336. + 12. * d as f64);
            day.speed[MOON] = 12.;
            (d * DAY_MS + DAY_MS / 2, day)
        })
        .collect();
    Path { noons }
}
/// Days from the first noon of the made-up sky.
fn days(at: i64) -> f64 {
    (at - DAY_MS / 2) as f64 / DAY_MS as f64
}
/// Someone with no chart to speak of: the sky alone decides.
fn nobody() -> Person {
    Person {
        points: [None; 9],
        spots: Vec::new(),
        cusps: None,
        moon: Vec::new(),
    }
}

#[test]
fn the_plans_and_points_are_in_the_order_they_are_read_in() {
    for (i, purpose) in PURPOSES.into_iter().enumerate() {
        assert_eq!(purpose as usize, i);
    }
    assert_eq!(Purpose::Date.plan().name, "A date");
    assert_eq!(Purpose::Rest.plan().name, "A day off");
    for (i, (point, _)) in POINTS.iter().enumerate().take(7) {
        assert_eq!(*point, eph::PLANETS[i]);
    }
    assert_eq!(POINTS[ASCENDANT].0, "Ascendant");
    assert_eq!(POINTS[MIDHEAVEN].0, "Midheaven");
    for plan in &PLANS {
        assert!(plan.points.iter().all(|(point, _)| *point < POINTS.len()));
        assert!(plan.houses.iter().all(|house| (1..=12).contains(house)));
        // A planet that holds a day back is one the plan is about, or
        // Mercury, which carries every arrangement.
        for (planet, _) in plan.backward {
            assert!(plan.stars.contains(planet) || matches!(*planet, MERCURY | MARS));
        }
    }
}

#[test]
fn every_plan_reads_planet_pairs_of_its_own() {
    for plan in &PLANS {
        assert!(plan.sky.len() >= 7, "{}", plan.name);
        assert!(plan.bonds.len() >= 8, "{}", plan.name);
        for (i, pair) in plan.sky.iter().enumerate() {
            let (one, other) = pair.of;
            // Two planets of the sky, one of them quick enough to tell one
            // day from the next, and neither the Moon, which has its own rules.
            assert!(one < other && other < 10 && one != MOON, "{}", plan.name);
            assert!(one <= MARS, "{}", plan.name);
            assert!(!pair.easy.is_empty() || !pair.hard.is_empty());
            assert!(plan.sky[..i].iter().all(|before| before.of != pair.of));
            // Standing together is read only where there is something to say.
            match pair.joined {
                Easy => assert!(!pair.easy.is_empty(), "{}", plan.name),
                Hard => assert!(!pair.hard.is_empty(), "{}", plan.name),
                Unread => {}
            }
        }
        for (i, pair) in plan.bonds.iter().enumerate() {
            // Planets a comparison of two charts reads, the first not after
            // the second.
            let (one, other) = pair.of;
            assert!(one <= other && other <= SATURN, "{}", plan.name);
            assert!(!pair.easy.is_empty() || !pair.hard.is_empty());
            assert!(plan.bonds[..i].iter().all(|before| before.of != pair.of));
        }
    }
    // What speaks of a date says nothing of a contract, and the reverse.
    let reads =
        |purpose: Purpose, of: (usize, usize)| purpose.plan().sky.iter().any(|pair| pair.of == of);
    assert!(reads(Purpose::Date, (VENUS, MARS)) && !reads(Purpose::Sign, (VENUS, MARS)));
    assert!(reads(Purpose::Sign, (MERCURY, SATURN)) && !reads(Purpose::Date, (MERCURY, SATURN)));
}

/// A day on which no planet stands at an angle to another, but for the ones
/// placed by `at`.
fn still(at: &[(usize, f64)]) -> DaySky {
    // Seven degrees further apart each, so that no two are at an angle.
    let mut noon = [0.; 10];
    for (planet, place) in noon.iter_mut().enumerate() {
        *place = 7. + 11. * planet as f64;
    }
    for &(planet, place) in at {
        noon[planet] = place;
    }
    let mut speed = [0.; 10];
    for (planet, speed) in speed.iter_mut().enumerate() {
        *speed = 1. + planet as f64;
    }
    DaySky {
        date: NaiveDate::default(),
        start: 0,
        noon,
        speed,
        idle: None,
    }
}

#[test]
fn two_planets_of_the_sky_speak_of_the_plans_that_read_them() {
    let path = made_up(12);
    let sky = Sky::over(&path, DAY_MS, 11 * DAY_MS).unwrap();
    let of_the_sky = |purpose: Purpose, day: &DaySky| -> Vec<(f64, String)> {
        sky_says(purpose.plan(), &sky, day, 0)
            .0
            .into_iter()
            .filter(|found| found.kind == Kind::Sky)
            .map(|found| (found.counts, found.text))
            .collect()
    };
    // Venus a third of the circle from Mars.
    let easy = still(&[(VENUS, 100.), (MARS, 220.)]);
    assert_eq!(
        of_the_sky(Purpose::Date, &easy),
        [(
            HELPED,
            "Venus flows to Mars in the sky. Attraction comes easily.".to_owned()
        )]
    );
    assert_eq!(
        of_the_sky(Purpose::Party, &easy),
        [(
            HELPED,
            "Venus flows to Mars in the sky. There is a spark in the room.".to_owned()
        )]
    );
    assert_eq!(of_the_sky(Purpose::Sign, &easy), []);
    // A quarter of the circle, a degree and a half from exact and still to
    // come: Mars is the quicker of the two here.
    let hard = still(&[(VENUS, 100.), (MARS, 188.5)]);
    assert_eq!(
        of_the_sky(Purpose::Date, &hard),
        [(
            -PRESSED / 2.,
            "Venus tests Mars in the sky. Attraction runs hot, and tempers with it.".to_owned()
        )]
    );
    // The same distance past exact counts for less.
    let past = still(&[(VENUS, 100.), (MARS, 191.5)]);
    assert_eq!(of_the_sky(Purpose::Date, &past)[0].0, -PRESSED / 2. * PAST);
    // Together counts more than a third of the circle, and a sixth less.
    let joined = still(&[(VENUS, 100.), (MARS, 100.)]);
    assert_eq!(
        of_the_sky(Purpose::Date, &joined)[0].0,
        HELPED * TOGETHER_COUNTS
    );
    let sixth = still(&[(VENUS, 100.), (MARS, 160.)]);
    assert_eq!(
        of_the_sky(Purpose::Date, &sixth)[0].0,
        HELPED * SEXTILE_COUNTS
    );
    // A wedding is not a date: the books do not agree on Venus with Mars
    // there, so it says nothing.
    assert_eq!(of_the_sky(Purpose::Wedding, &joined), []);
    // Together, where the books do not agree on what that is, says nothing.
    let joined = still(&[(VENUS, 100.), (PLUTO, 100.)]);
    assert_eq!(of_the_sky(Purpose::Date, &joined), []);
    // Further apart than the planets count as together.
    let apart = still(&[(VENUS, 100.), (MARS, 224.)]);
    assert_eq!(of_the_sky(Purpose::Date, &apart), []);
}

#[test]
fn the_planets_that_rule_the_plans_houses_are_points_of_the_chart() {
    let mut points = [None; 9];
    for (point, place) in points.iter_mut().enumerate() {
        *place = Some(13. * point as f64);
    }
    // The fifth house begins in Aquarius, which Saturn rules, and the
    // seventh in Aries, which Mars rules.
    let mut cusps = [0.; 12];
    cusps[4] = 310.;
    cusps[6] = 12.;
    let plan = Purpose::Date.plan();
    assert_eq!(plan.houses, [5, 7]);
    let read = spots(plan, &points, Some(&cusps));
    let named = |point: usize| {
        read.iter()
            .find(|spot| spot.point == point)
            .map(|spot| (spot.named("your"), spot.share))
    };
    assert_eq!(
        named(SATURN),
        Some(("Saturn, the ruler of your fifth house".to_owned(), RULES[0]))
    );
    // Mars is a point of a date in any chart, and here it rules a house too.
    assert_eq!(
        named(MARS),
        Some(("Mars, the ruler of your seventh house".to_owned(), 0.6))
    );
    assert_eq!(named(VENUS), Some(("Venus".to_owned(), 1.)));
    let own = |read: &[Spot]| read.iter().filter(|spot| spot.own).count();
    assert_eq!(own(&read), plan.points.len() + 1);
    // Without the hour of birth there are no houses to rule.
    let unknown = spots(plan, &points, None);
    assert!(unknown.iter().all(|spot| spot.rules.is_none()));
    assert_eq!(own(&unknown), plan.points.len());
    // A planet of the sky on such a point says which house it rules.
    let mut person = nobody();
    person.points = points;
    person.spots = read;
    let day = still(&[(JUPITER, 13. * SATURN as f64 + 120.)]);
    let says = chart_says(plan, &person, &day, 0, "their");
    assert!(
        says.iter().any(|found| found.text
            == "Jupiter flows to their Saturn, the ruler of their fifth house. Luck in love is close."),
        "{:?}",
        says.iter().map(|found| &found.text).collect::<Vec<_>>()
    );
}

#[test]
fn a_day_shows_the_planets_before_more_of_the_moon() {
    let line = |kind: Kind, counts: f64| found(kind, counts, format!("{kind:?} {counts}"));
    let all = || {
        vec![
            line(Kind::Moon, 3.),
            line(Kind::Moon, -2.8),
            line(Kind::Moon, 2.6),
            line(Kind::Moon, 2.4),
            line(Kind::Sky, 1.),
            line(Kind::Chart, -0.9),
            line(Kind::Chart, 0.8),
            line(Kind::Chart, 0.7),
            line(Kind::Chart, 0.6),
        ]
    };
    let texts = |shown: Vec<Reason>| -> Vec<String> {
        shown.into_iter().map(|reason| reason.text).collect()
    };
    // Two of the Moon however much they count, and the rest to the planets,
    // the strongest first.
    assert_eq!(
        texts(shown(all(), REASONS, OF_A_KIND)),
        [
            "Moon 3",
            "Moon -2.8",
            "Sky 1",
            "Chart -0.9",
            "Chart 0.8",
            "Chart 0.7"
        ]
    );
    // Where the planets say little, the Moon fills half the day and no more.
    let mut quiet = all();
    quiet.retain(|found| found.kind == Kind::Moon);
    assert_eq!(
        texts(shown(quiet, REASONS, OF_A_KIND)),
        ["Moon 3", "Moon -2.8", "Moon 2.6"]
    );
    let tones: Vec<Tone> = shown(all(), 2, 1).into_iter().map(|r| r.tone).collect();
    assert_eq!(tones, [Tone::Helps, Tone::Harms]);
}

#[test]
fn a_contact_between_two_charts_is_read_and_lit_by_the_sky() {
    let plan = Purpose::Date.plan();
    let with = |points: &[(usize, f64)]| {
        let mut person = nobody();
        for &(point, place) in points {
            person.points[point] = Some(place);
        }
        person
    };
    // My Venus a third of the circle from their Mars, and my Mars a quarter
    // from their Moon.
    let me = with(&[(VENUS, 100.), (MARS, 40.)]);
    let them = with(&[(MARS, 220.), (MOON, 130.)]);
    let found = bonds(plan, &me, &them);
    let texts: Vec<(String, bool)> = found.iter().map(|bond| (bond.text(), bond.helps)).collect();
    assert_eq!(
        texts,
        [
            (
                "Your Venus flows to their Mars. You want each other in ways that fit.".to_owned(),
                true
            ),
            (
                "Your Mars tests their Moon. Tempers rise fast between you.".to_owned(),
                false
            ),
        ]
    );
    // Nothing of a chart whose point is not known, nor of a plan that does
    // not read the pair.
    assert!(bonds(plan, &me, &nobody()).is_empty());
    assert!(
        bonds(Purpose::Sign.plan(), &me, &them)
            .iter()
            .all(|bond| !bond.text().contains("Venus"))
    );
    let lit = |day: &DaySky| -> Vec<(bool, String)> {
        between(&found, day)
            .into_iter()
            .map(|found| (found.counts > 0., found.text))
            .collect()
    };
    // Jupiter on my Venus stands a third of the circle from their Mars.
    assert_eq!(
        lit(&still(&[(JUPITER, 100.)])),
        [(
            true,
            "Jupiter reaches your Venus and their Mars at once. It brings out the best between you."
                .to_owned()
        )]
    );
    // Saturn a quarter of the circle from my Mars is opposite their Moon.
    assert_eq!(
        lit(&still(&[(SATURN, 310.)])),
        [(
            false,
            "Saturn presses on your Mars and their Moon at once. It strains what is between you."
                .to_owned()
        )]
    );
    // Saturn on my Venus helps their Mars and harms my Venus: no one thing.
    assert_eq!(lit(&still(&[(SATURN, 100.)])), []);
    assert_eq!(lit(&still(&[])), []);
}

#[test]
fn the_moon_is_idle_from_its_last_contact_to_the_next_sign() {
    let path = made_up(12);
    let sky = Sky::over(&path, DAY_MS, 11 * DAY_MS).unwrap();
    // Every planet at once, ten degrees into Aries.
    let first = sky.meetings.first().unwrap();
    assert!((days(first.at) - (2. + 10. / 12.)).abs() < 0.001);
    assert_eq!(first.stand, Stand::Meets);
    assert_eq!(
        sky.meetings.iter().filter(|m| m.at == first.at).count(),
        9,
        "all nine planets"
    );
    // Idle from there to Taurus, then the whole of Taurus, then from the
    // sextile in Gemini to Cancer.
    let idle: Vec<(f64, f64)> = sky
        .idle
        .iter()
        .map(|(from, until, _)| (days(*from), days(*until)))
        .collect();
    let expected = [(2. + 10. / 12., 4.5), (4.5, 7.), (2. + 70. / 12., 9.5)];
    for (found, wanted) in idle.iter().zip(expected) {
        assert!((found.0 - wanted.0).abs() < 0.001, "{idle:?}");
        assert!((found.1 - wanted.1).abs() < 0.001, "{idle:?}");
    }
    // Each stretch knows its sign: Aries, Taurus, Gemini.
    let signs: Vec<usize> = sky.idle.iter().take(3).map(|idle| idle.2).collect();
    assert_eq!(signs, [0, 1, 2]);
    // The fourth day has it idle for all of the waking day.
    let day = sky
        .day(NaiveDate::from_ymd_opt(1970, 1, 5).unwrap(), 0)
        .unwrap();
    assert_eq!(day.idle, Some((day.start + WAKE.0, day.start + WAKE.1, 0)));
}

#[test]
fn a_day_with_an_idle_moon_is_for_rest_and_never_for_a_beginning() {
    let path = made_up(12);
    let sky = Sky::over(&path, DAY_MS, 11 * DAY_MS).unwrap();
    let day = sky
        .day(NaiveDate::from_ymd_opt(1970, 1, 5).unwrap(), 0)
        .unwrap();
    for purpose in PURPOSES {
        let plan = purpose.plan();
        let (says, held) = sky_says(plan, &sky, &day, 0);
        let idle = says.iter().find(|found| found.text.contains("no contact"));
        let idle = idle.unwrap_or_else(|| panic!("{purpose:?} says nothing of it"));
        if matches!(purpose, Purpose::Rest | Purpose::Party) {
            // Bonatus: an idle Moon is a good time for feasting.
            assert!(idle.counts > 0. && !held, "{purpose:?}");
        } else {
            assert!((idle.counts + IDLE).abs() < 1e-9 && held, "{purpose:?}");
            // However much else the day has, it is no better than fair.
            assert_eq!(grade(GOOD + 10., held), Grade::Fair);
        }
    }
    // Two days on the Moon is idle in Taurus, where Lilly fears it less: it
    // counts half, and the day may still be a good one.
    let day = sky
        .day(NaiveDate::from_ymd_opt(1970, 1, 7).unwrap(), 0)
        .unwrap();
    assert_eq!(day.idle.map(|idle| idle.2), Some(1));
    let (says, held) = sky_says(Purpose::Sign.plan(), &sky, &day, 0);
    let idle = says.iter().find(|found| found.text.contains("no contact"));
    let idle = idle.unwrap();
    assert!((idle.counts + IDLE * EASED).abs() < 1e-9 && !held);
    assert!(
        idle.text
            .contains("In Taurus the old books mind that less.")
    );
}

#[test]
fn the_moons_contacts_count_no_more_than_their_share() {
    let path = made_up(12);
    let sky = Sky::over(&path, DAY_MS, 11 * DAY_MS).unwrap();
    // The day it meets Venus, Jupiter, Mars, Saturn and the rest at once.
    let day = sky
        .day(NaiveDate::from_ymd_opt(1970, 1, 4).unwrap(), 0)
        .unwrap();
    for purpose in PURPOSES {
        let (says, _) = sky_says(purpose.plan(), &sky, &day, 0);
        let moon = |helps: bool| -> f64 {
            says.iter()
                .filter(|found| found.text.starts_with("The Moon meets"))
                .filter(|found| (found.counts > 0.) == helps)
                .map(|found| found.counts.abs())
                .sum()
        };
        assert!(moon(true) > 0. && moon(true) <= MOON_MOST + 1e-9);
        assert!(moon(false) > 0. && moon(false) <= MOON_MOST + 1e-9);
    }
}

#[test]
fn a_planet_going_backward_holds_the_day_where_the_books_forbid_it() {
    let mut path = made_up(12);
    for (d, (_, day)) in (-1_i64..).zip(path.noons.iter_mut()) {
        day.lon[MERCURY] = norm(200. - 0.5 * d as f64);
        day.speed[MERCURY] = -0.5;
    }
    let sky = Sky::over(&path, DAY_MS, 11 * DAY_MS).unwrap();
    // A day whose waking hours the Moon is busy in, so nothing else holds it.
    let day = sky
        .day(NaiveDate::from_ymd_opt(1970, 1, 8).unwrap(), -6 * HOUR_MS)
        .unwrap();
    assert_eq!(day.idle, None);
    let backward = |purpose: Purpose| {
        let (says, held) = sky_says(purpose.plan(), &sky, &day, 0);
        let said = says
            .iter()
            .find(|found| found.text.starts_with("Mercury is retrograde"))
            .map(|found| found.counts);
        (said, held)
    };
    assert_eq!(backward(Purpose::Sign), (Some(-BACKWARD.0), true));
    assert_eq!(backward(Purpose::Talk), (Some(-BACKWARD.1), false));
    // A date is Venus's matter, and Mercury's turn says nothing of it.
    assert_eq!(backward(Purpose::Date), (None, false));
}

#[test]
fn a_contact_that_lingers_says_less_about_one_day() {
    assert!((lasts(1.2) - 1.).abs() < 1e-9);
    assert!((lasts(-0.8) - 0.8).abs() < 1e-9);
    assert!((lasts(0.01) - SLOW_SHARE).abs() < 1e-9);
    // Venus on the member's Venus, passing quickly and then barely moving.
    let mut person = nobody();
    person.points[VENUS] = Some(100.);
    person.spots = spots(Purpose::Date.plan(), &person.points, None);
    let day = |speed: f64| {
        let mut noon = [200.; 10];
        noon[VENUS] = 100.;
        DaySky {
            date: NaiveDate::default(),
            start: 0,
            noon,
            speed: [speed; 10],
            idle: None,
        }
    };
    let says = |speed: f64| -> f64 {
        chart_says(Purpose::Date.plan(), &person, &day(speed), 0, "your")
            .iter()
            .filter(|found| found.text == "Venus meets your Venus. Affection comes easily.")
            .map(|found| found.counts)
            .sum()
    };
    assert!((says(1.2) - 2. * TOUCHES * TOGETHER_COUNTS).abs() < 1e-9);
    assert!((says(0.1) - TOUCHES * TOGETHER_COUNTS).abs() < 1e-9);
}

#[test]
fn a_rule_counts_as_lillys_table_of_strengths_has_it() {
    // Five for two planets together, four for a trine or a hard angle, three
    // for a sextile.
    assert_eq!(
        [0., 60., 90., 120., 180., 240., 270., 300.].map(weighs),
        [1.25, 0.75, 1., 1., 1., 1., 1., 0.75]
    );
    for shape in &ANGLES {
        assert_eq!(weighs(shape.degrees) == 1.25, shape.stand == Stand::Meets);
    }
    // Venus or Jupiter help as much as Mars or Saturn harm.
    assert_eq!(
        held_by((VENUS, JUPITER), true),
        -held_by((MERCURY, SATURN), false)
    );
    assert_eq!(held_by((VENUS, MARS), true), -held_by((VENUS, MARS), false));
    // The old books hold nothing against a hard angle of Venus or Jupiter.
    assert!(held_by((VENUS, JUPITER), false).abs() < held_by((VENUS, JUPITER), true) / 4.);
    assert!(held_by((SUN, JUPITER), false).abs() < STIRRED);
    // A planet they could not know counts less, whatever stands with it.
    assert_eq!(held_by((VENUS, URANUS), true), STIRRED);
    assert_eq!(held_by((VENUS, NEPTUNE), false), -STIRRED);
    assert_eq!(held_by((MARS, URANUS), false), -PRESSED);
    // Mars or Saturn on a point harm more than at a hard angle to it.
    for planet in [MARS, SATURN] {
        let on = touch(planet, "Venus", Stand::Meets) * weighs(0.);
        assert!(on < touch(planet, "Venus", Stand::Tests) * weighs(90.));
    }
    // A contact still to come or exact that day counts in full, a past one less.
    assert_eq!(left(-1., 1.), 1.);
    assert_eq!(left(0.4, 1.), 1.);
    assert_eq!(left(1., 1.), PAST);
    assert_eq!(left(-1., -1.), PAST);
    assert_eq!(left(1., -1.), 1.);
    // Growing counts as much for a beginning as waning against it.
    assert_eq!(GROWING, WANING);
}

#[test]
fn the_books_exceptions_are_kept() {
    let path = made_up(12);
    let sky = Sky::over(&path, DAY_MS, 11 * DAY_MS).unwrap();
    let says = |purpose: Purpose, day: &DaySky| -> Vec<(f64, String)> {
        sky_says(purpose.plan(), &sky, day, 0)
            .0
            .into_iter()
            .map(|found| (found.counts, found.text))
            .collect()
    };
    let has =
        |said: &[(f64, String)], words: &str| said.iter().any(|(_, text)| text.contains(words));
    // Culpeper: a marriage wants the Moon clear of Mars and Saturn at any
    // angle, and of a hard angle to the Sun. Nothing else does.
    let wedding = Purpose::Wedding.plan();
    for planet in [MARS, SATURN] {
        let (counts, _) = meets(wedding, planet, Stand::Flows).unwrap();
        assert!(counts < 0. && counts > -HARSH);
        assert_eq!(meets(Purpose::Date.plan(), planet, Stand::Flows), None);
    }
    assert!(meets(wedding, SUN, Stand::Tests).unwrap().0 < 0.);
    assert_eq!(meets(Purpose::Date.plan(), SUN, Stand::Tests), None);
    // Culpeper: fixed signs forbid journeys and moving ones urge them.
    let fixed = still(&[(MOON, 40.)]);
    assert!(has(
        &says(Purpose::Trip, &fixed),
        "a fixed sign. The old books hold journeys back"
    ));
    assert!(!has(&says(Purpose::Date, &fixed), "a fixed sign"));
    let moving = still(&[(MOON, 100.)]);
    assert!(has(
        &says(Purpose::Trip, &moving),
        "a moving sign. Things go quickly."
    ));
    // Bonatus: the Moon is hidden from fifteen degrees before the Sun to
    // twelve after.
    let hidden = "The Moon is too close to the Sun to be seen";
    assert!(has(
        &says(Purpose::Start, &still(&[(SUN, 100.), (MOON, 86.)])),
        hidden
    ));
    assert!(has(
        &says(Purpose::Start, &still(&[(SUN, 100.), (MOON, 111.)])),
        hidden
    ));
    assert!(!has(
        &says(Purpose::Start, &still(&[(SUN, 100.), (MOON, 84.)])),
        hidden
    ));
    assert!(!has(
        &says(Purpose::Start, &still(&[(SUN, 100.), (MOON, 113.)])),
        hidden
    ));
    // Lilly: the planet of the matter hidden by the Sun is weak, here as
    // much as a warning at the Sun and half that at the edge.
    let said = says(Purpose::Date, &still(&[(SUN, 100.), (VENUS, 100.)]));
    let venus = "Venus is too close to the Sun to be seen";
    assert_eq!(
        said.iter()
            .find(|(_, text)| text.contains(venus))
            .unwrap()
            .0,
        -BACKWARD.1
    );
    // Venus stays behind the Sun for weeks, and then says half as much of
    // any one of those days.
    let mut slow = still(&[(SUN, 100.), (VENUS, 100.)]);
    slow.speed[VENUS] = slow.speed[SUN] + 0.25;
    let said = says(Purpose::Date, &slow);
    assert_eq!(
        said.iter()
            .find(|(_, text)| text.contains(venus))
            .unwrap()
            .0,
        -BACKWARD.1 * SLOW_SHARE
    );
    assert!(has(
        &says(Purpose::Date, &still(&[(SUN, 100.), (VENUS, 108.)])),
        venus
    ));
    assert!(!has(
        &says(Purpose::Date, &still(&[(SUN, 100.), (VENUS, 109.)])),
        venus
    ));
    // It is Venus's matter: a hidden Mercury says nothing of a date.
    assert!(!has(
        &says(Purpose::Date, &still(&[(SUN, 100.), (MERCURY, 100.)])),
        "Mercury is too close"
    ));
    assert!(has(
        &says(Purpose::Sign, &still(&[(SUN, 100.), (MERCURY, 100.)])),
        "Mercury is too close"
    ));
}

#[test]
fn what_a_planet_does_to_a_point_goes_by_the_planet_and_the_angle() {
    // Venus and Jupiter help unless they test, and then they barely harm.
    for planet in [VENUS, JUPITER] {
        assert!(touch(planet, "Moon", Stand::Flows) > 1.5);
        assert!(touch(planet, "Moon", Stand::Meets) > 1.5);
        assert!((-1.0..0.).contains(&touch(planet, "Moon", Stand::Tests)));
    }
    // Mars and Saturn harm unless they flow, and then they barely help.
    for planet in [MARS, SATURN] {
        assert!(touch(planet, "Venus", Stand::Tests) < -1.5);
        assert!(touch(planet, "Venus", Stand::Meets) < -1.5);
        assert!((0.0..1.).contains(&touch(planet, "Venus", Stand::Flows)));
    }
    // The Sun on a point lights it, unless the point is Mars or Saturn.
    assert!(touch(SUN, "Venus", Stand::Meets) > 0.);
    assert!(touch(SUN, "Saturn", Stand::Meets) < 0.);
    // Lilly's list of a planet come to another's place: the Moon and Mercury
    // take after the point, but Mercury on Saturn's brings profit, and the
    // Moon on the Sun's, which the books do not agree on, is left unread.
    assert!(touch(MOON, "Venus", Stand::Meets) > 0.);
    assert!(touch(MOON, "Mars", Stand::Meets) < 0.);
    assert!(touch(MOON, "Saturn", Stand::Meets) < 0.);
    assert!(touch(MERCURY, "Mars", Stand::Meets) < 0.);
    assert!(touch(MERCURY, "Saturn", Stand::Meets) > 0.);
    assert_eq!(touch(MOON, "Sun", Stand::Meets), 0.);
    assert!(touch(MOON, "Sun", Stand::Flows) > 0.);
}

#[test]
fn a_planet_passing_over_a_chart_is_read_as_lilly_reads_it() {
    let mut points = [None; 9];
    for (point, place) in points.iter_mut().enumerate() {
        *place = Some(13. * point as f64);
    }
    // The lights, Venus, Jupiter and the two angles speak of any day. A plan
    // that is not about one of them reads it a little, and not for the Moon.
    for plan in &PLANS {
        let read = spots(plan, &points, None);
        for point in ANY_DAY {
            let spot = read.iter().find(|spot| spot.point == point).unwrap();
            match plan.points.iter().find(|(named, _)| *named == point) {
                Some((_, share)) => assert_eq!((spot.share, spot.own), (*share, true)),
                None => assert_eq!((spot.share, spot.own), (ANYWAY, false)),
            }
        }
        assert!(plan.points.iter().all(|(_, share)| *share > ANYWAY));
    }
    let plea = plea(Purpose::Trip, 2026, 12);
    let path = path_over(&plea).unwrap();
    let span = plea.span().unwrap();
    let sky = Sky::over(&path, span.0, span.1).unwrap();
    let chosen = person(BIRTHS[0], None);
    let me = Person::of(&chosen.chart, true, Purpose::Trip.plan(), &sky, span);
    assert!(me.spots.iter().any(|spot| !spot.own));
    assert!(!me.moon.is_empty() && me.moon.iter().all(|touch| me.spots[touch.spot].own));

    // The start of the house of the matter. The seventh begins at 200
    // degrees, opposite the Ascendant.
    let wedding = Purpose::Wedding.plan();
    assert_eq!(wedding.houses, [7]);
    let mut person = nobody();
    person.points[ASCENDANT] = Some(20.);
    person.spots = spots(wedding, &person.points, None);
    let mut cusps = vec![0.; 12];
    cusps[6] = 200.;
    person.cusps = Some(cusps);
    let says = |plan: &Plan, person: &Person, at: &[(usize, f64)]| -> Vec<(f64, String)> {
        chart_says(plan, person, &still(at), 0, "your")
            .into_iter()
            .map(|found| (found.counts, found.text))
            .collect()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // Venus on it makes the day apt for the matter, and is not read again as
    // standing against the Ascendant.
    let said = says(wedding, &person, &[(VENUS, 200.)]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0].1,
        "Venus is at the start of your seventh house, the house of the other person. Love shows easily."
    );
    assert!(near(said[0].0, TOUCHES * 2. * RULES[0] * TOGETHER_COUNTS));
    // So does Jupiter at an easy angle to it.
    let said = says(wedding, &person, &[(JUPITER, 260.)]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0].1,
        "Jupiter flows to your seventh house, the house of the other person. The day has luck behind it."
    );
    // Saturn on it or at a hard angle to it does the reverse.
    let said = says(wedding, &person, &[(SATURN, 290.)]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0].1,
        "Saturn tests your seventh house, the house of the other person. The day feels like a duty."
    );
    assert!(said[0].0 < 0.);
    // Nothing is read of Mars at an easy angle to it, or of Venus at a hard
    // one: there they are read on the Ascendant alone.
    let said = says(wedding, &person, &[(MARS, 140.)]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1.starts_with("Mars flows to your Ascendant."));
    let said = says(wedding, &person, &[(VENUS, 290.)]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1.starts_with("Venus tests your Ascendant."));
    // A journey's two houses start opposite each other, so a planet at an
    // angle to one start is at an angle to the other, and is read once.
    let trip = Purpose::Trip.plan();
    assert_eq!(trip.houses, [9, 3]);
    let mut person = nobody();
    let mut cusps = vec![0.; 12];
    (cusps[8], cusps[2]) = (250., 70.);
    person.cusps = Some(cusps);
    let mut said = says(trip, &person, &[(VENUS, 130.)]);
    said.retain(|(_, text)| text.starts_with("Venus"));
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0].1,
        "Venus flows to your ninth house, the house of long journeys. The journey is pleasant."
    );
    let mut said = says(trip, &person, &[(SATURN, 70.)]);
    said.retain(|(_, text)| text.starts_with("Saturn"));
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0].1,
        "Saturn tests your ninth house, the house of long journeys. Delays and waiting are likely."
    );
    // The tenth house starts at the Midheaven, which is read as itself.
    let start = Purpose::Start.plan();
    assert_eq!(start.houses, [1, 10]);
    let mut person = nobody();
    person.points[MIDHEAVEN] = Some(100.);
    person.spots = spots(start, &person.points, None);
    let mut cusps = vec![0.; 12];
    cusps[9] = 100.;
    person.cusps = Some(cusps);
    let mut said = says(start, &person, &[(JUPITER, 100.)]);
    said.retain(|(_, text)| text.starts_with("Jupiter"));
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0].1,
        "Jupiter meets your Midheaven. Luck backs a beginning."
    );

    // Mars acts for two or three days, so it has to be closer than the Sun.
    let mut person = nobody();
    person.points[VENUS] = Some(100.);
    person.spots = spots(Purpose::Date.plan(), &person.points, None);
    let date = Purpose::Date.plan();
    let by = |planet: usize, place: f64| -> usize {
        let name = the(planet, true);
        let said = says(date, &person, &[(planet, place)]);
        said.iter()
            .filter(|(_, text)| text.starts_with(&name))
            .count()
    };
    assert_eq!(by(MARS, 98.), 0);
    assert_eq!(by(MARS, 99.), 1);
    assert_eq!(by(SUN, 98.), 1);
}

#[test]
fn a_planet_does_to_a_point_what_it_stood_to_it_at_birth() {
    let ask = Purpose::Ask.plan();
    let counted = |born: &[(usize, f64)], sky: (usize, f64)| -> f64 {
        let mut person = nobody();
        person.points[SUN] = Some(100.);
        for &(planet, place) in born {
            person.points[planet] = Some(place);
        }
        let mut points = [None; 9];
        points[SUN] = person.points[SUN];
        person.spots = spots(ask, &points, None);
        // What that planet does to the Sun, whatever the rest of the sky does.
        let does = format!("{} flows to your Sun.", the(sky.0, true));
        let undoes = format!("{} tests your Sun.", the(sky.0, true));
        chart_says(ask, &person, &still(&[sky]), 0, "your")
            .iter()
            .filter(|found| found.text.starts_with(&does) || found.text.starts_with(&undoes))
            .map(|found| found.counts)
            .sum()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // Jupiter at a trine to the Sun in the sky, with no tie to it at birth.
    let plain = counted(&[(JUPITER, 150.)], (JUPITER, 220.));
    assert!(near(plain, TOUCHES * 2.));
    // Ptolemy: one that stood well to the place does it more good.
    assert!(near(
        counted(&[(JUPITER, 340.)], (JUPITER, 220.)),
        plain * KIN
    ));
    assert!(near(
        counted(&[(JUPITER, 160.)], (JUPITER, 220.)),
        plain * KIN
    ));
    // One that stood against it gives little at an easy angle.
    assert!(near(
        counted(&[(JUPITER, 190.)], (JUPITER, 220.)),
        plain * ESTRANGED
    ));
    // And harms more at a hard one, where one that stood well harms as any.
    let hard = counted(&[(SATURN, 150.)], (SATURN, 190.));
    assert!(hard < 0.);
    assert!(near(counted(&[(SATURN, 280.)], (SATURN, 190.)), hard * KIN));
    assert!(near(counted(&[(SATURN, 220.)], (SATURN, 190.)), hard));
    // Standing together at birth is neither, and a planet on its own place
    // or one past Saturn has no such tie.
    assert!(near(counted(&[(JUPITER, 102.)], (JUPITER, 220.)), plain));
    let own = counted(&[], (SUN, 220.));
    assert!(near(own, TOUCHES * 1.2));
    let far = counted(&[], (URANUS, 220.));
    assert!(near(far, TOUCHES * 0.6 * lasts(1. + URANUS as f64)));
}

#[test]
fn every_sentence_is_plain_and_in_the_house_style() {
    let mut texts: Vec<String> = Vec::new();
    for plan in &PLANS {
        texts.extend([plan.name.to_owned(), plan.about.to_owned()]);
        // Every sentence a plan holds, whether or not these months meet it.
        for pair in plan.sky.iter().chain(plan.bonds) {
            texts.extend([pair.easy.to_owned(), pair.hard.to_owned()]);
        }
        for (helps, harms) in plan
            .brings
            .iter()
            .chain(&FAR_BRINGS)
            .chain(&FAR_QUIET_BRINGS)
        {
            texts.extend([(*helps).to_owned(), (*harms).to_owned()]);
        }
    }
    texts.retain(|text| !text.is_empty());
    let (mut of_friends, mut between) = (0, 0);
    for purpose in PURPOSES {
        for (year, at) in [(2026, 12), (2027, 2)] {
            let answer = month(purpose, year, at);
            for company in answer.company {
                texts.extend(company.ties.into_iter().map(|tie| tie.text));
            }
            for day in answer.days {
                texts.push(day.label);
                texts.extend(day.reasons.into_iter().map(|reason| reason.text));
                texts.extend(day.hours.into_iter().map(|hours| hours.note));
                for friend in day.friends {
                    of_friends += friend.reasons.len();
                    between += friend
                        .reasons
                        .iter()
                        .filter(|reason| reason.text.contains(" at once. "))
                        .count();
                    texts.extend(friend.reasons.into_iter().map(|reason| reason.text));
                }
            }
        }
    }
    assert!(of_friends > 400 && between > 5, "{of_friends} {between}");
    texts.sort();
    texts.dedup();
    assert!(texts.len() > 600, "{}", texts.len());
    for text in &texts {
        assert!(
            !text.contains(['—', '–', '!', ';', '\'', '"', '(', ':']),
            "{text}"
        );
        assert!(text.len() <= 130, "{text}");
        assert!(text.starts_with(char::is_uppercase), "{text}");
        assert!(!text.contains("  ") && text.trim() == text, "{text}");
        assert!(!text.chars().any(|c| c.is_ascii_digit()), "{text}");
        // No word only an astrologer uses.
        let lower = text.to_lowercase();
        for word in lower.split(|c: char| !c.is_alphabetic()) {
            let jargon = [
                "void",
                "aspect",
                "aspects",
                "transit",
                "transits",
                "natal",
                "orb",
                "sextile",
                "trine",
                "square",
                "conjunction",
                "opposition",
                "combust",
                "benefic",
                "malefic",
            ];
            assert!(!jargon.contains(&word), "{text}");
        }
    }
}

#[test]
fn a_month_names_its_best_days_and_none_that_is_over() {
    for purpose in PURPOSES {
        let answer = month(purpose, 2026, 12);
        assert_eq!(answer.days.len(), 31);
        assert!(answer.days.iter().take(3).all(|day| day.past));
        assert!(answer.days.iter().skip(3).all(|day| !day.past));
        assert!(!answer.best.is_empty() && answer.best.len() <= BEST);
        let mut before = Grade::Good;
        for (place, date) in answer.best.iter().enumerate() {
            let day = answer.days.iter().find(|day| day.date == *date).unwrap();
            assert_eq!(day.rank, Some(place + 1));
            assert!(!day.past && day.grade != Grade::Avoid, "{date}");
            // A good day comes before a fair one.
            assert!(day.grade <= before);
            before = day.grade;
        }
        let ranked = answer.days.iter().filter(|day| day.rank.is_some()).count();
        assert_eq!(ranked, answer.best.len());
        // A month is never one colour.
        let count = |grade: Grade| answer.days.iter().filter(|day| day.grade == grade).count();
        assert!(count(Grade::Fair) >= 5, "{purpose:?}");
        assert!(count(Grade::Good) + count(Grade::Avoid) >= 3, "{purpose:?}");
    }
}

#[test]
fn a_day_chosen_together_is_the_one_it_suits_least() {
    let plea = plea(Purpose::Trip, 2027, 1);
    let path = path_over(&plea).unwrap();
    let me = [person(BIRTHS[0], None)];
    let alone = read(&path, &plea, &me).unwrap();
    let them = [person(BIRTHS[1], None)];
    let theirs = read(&path, &plea, &them).unwrap();
    let both = [
        person(BIRTHS[0], None),
        person(BIRTHS[1], Some("ben")),
        person(BIRTHS[2], Some("cleo")),
    ];
    let together = read(&path, &plea, &both).unwrap();
    let (mut differ, mut tied) = (0, 0);
    for ((day, mine), friend) in together.days.iter().zip(&alone.days).zip(&theirs.days) {
        // Alone, nothing of a friend, and no word of one's own beside it.
        assert!(mine.friends.is_empty() && mine.you.is_none() && mine.together.is_empty());
        for friend in &day.friends {
            // Of a friend's chart, and never as if it were the member's own.
            assert!(friend.reasons.len() <= OF_A_FRIEND);
            for reason in &friend.reasons {
                assert!(reason.text.contains(" their "), "{}", reason.text);
                let own = reason.text.contains(" your ");
                assert_eq!(own, reason.text.contains(" at once. "), "{}", reason.text);
            }
        }
        assert!(day.together.len() <= TOGETHERS);
        for tie in &day.together {
            assert!(eph::PLANETS.contains(&tie.planet));
            assert!(!tie.friends.is_empty());
            assert!(tie.friends.iter().all(|id| id == "ben" || id == "cleo"));
        }
        tied += usize::from(!day.together.is_empty());
        assert_eq!(day.you, Some(mine.grade));
        assert_eq!(day.friends.len(), 2);
        assert_eq!(
            (day.friends[0].id.as_str(), day.friends[0].grade),
            ("ben", friend.grade)
        );
        let least = day.friends.iter().map(|f| f.grade).min().unwrap();
        assert_eq!(day.grade, least.min(mine.grade));
        // The reasons are the member's own, whoever else comes.
        assert_eq!(day.reasons, mine.reasons);
        differ += usize::from(mine.grade != friend.grade);
    }
    assert!(differ >= 3, "two charts, one month: {differ}");
    assert!(tied >= 3, "days that tie the charts: {tied}");
    // What ties the charts for the plan, whatever the day: of friends only.
    assert!(alone.company.is_empty());
    assert!(!together.company.is_empty());
    for company in &together.company {
        assert!(company.id == "ben" || company.id == "cleo");
        assert!(!company.ties.is_empty() && company.ties.len() <= BONDS);
        for tie in &company.ties {
            assert!(tie.text.starts_with("Your ") && tie.text.contains(" their "));
        }
    }
}

#[test]
fn the_hours_are_in_the_waking_day_and_out_of_the_idle_moon() {
    let mut seen = (0, 0);
    for purpose in PURPOSES {
        let answer = month(purpose, 2026, 12);
        assert_eq!(
            answer.hours_at,
            (purpose != Purpose::Rest).then_some("where you are")
        );
        for day in &answer.days {
            if day.past || day.grade == Grade::Avoid || purpose == Purpose::Rest {
                assert!(day.hours.is_empty(), "{}", day.date);
            }
            let start = date(&format!("{}T00:00:00.000Z", day.date))
                .unwrap()
                .timestamp_millis()
                - 60 * 60_000;
            let ms = |text: &str| date(text).unwrap().timestamp_millis();
            for hours in &day.hours {
                let (from, until) = (ms(&hours.from), ms(&hours.until));
                assert!(from < until && until - from <= 3 * HOUR_MS, "{hours:?}");
                assert!(
                    from >= start + WAKE.0 && until <= start + WAKE.1,
                    "{hours:?}"
                );
                assert_eq!(from % 300_000, 0, "{hours:?}");
                if hours.note.starts_with("The hour of") {
                    seen.0 += 1;
                    let idle = day.idle.as_ref().map_or(0, |idle| {
                        (until.min(ms(&idle.until)) - from.max(ms(&idle.from))).max(0)
                    });
                    assert!(idle * 2 <= until - from + 600_000, "{hours:?}");
                } else {
                    seen.1 += 1;
                    assert!(hours.note.starts_with("While the Moon comes to your "));
                }
            }
        }
    }
    assert!(seen.0 > 100 && seen.1 > 20, "{seen:?}");
}

#[test]
fn without_the_hour_of_birth_the_moon_and_the_houses_are_left_out() {
    let plea = plea(Purpose::Date, 2026, 12);
    let path = path_over(&plea).unwrap();
    let mut me = person(BIRTHS[0], None);
    me.hour_known = false;
    let answer = read(&path, &plea, &[me]).unwrap();
    for day in &answer.days {
        for reason in &day.reasons {
            for unknown in ["your Moon", "your Ascendant", "your Midheaven", "house"] {
                assert!(!reason.text.contains(unknown), "{}", reason.text);
            }
        }
    }
    assert!(answer.days.iter().any(|day| !day.reasons.is_empty()));
}

/// Every number in an answer, with the key it stands under.
fn numbers(value: &Value, under: &str, found: &mut Vec<String>) {
    match value {
        Value::Number(_) => found.push(under.to_owned()),
        Value::Array(items) => items.iter().for_each(|item| numbers(item, under, found)),
        Value::Object(fields) => fields
            .iter()
            .for_each(|(key, item)| numbers(item, key, found)),
        _ => {}
    }
}

#[test]
fn an_answer_says_what_was_found_and_not_how_much_it_counts() {
    let answer = serde_json::to_value(month(Purpose::Wedding, 2027, 1)).unwrap();
    let mut found = Vec::new();
    numbers(&answer, "", &mut found);
    found.sort();
    found.dedup();
    assert!(
        found
            .iter()
            .all(|key| ["month", "rank", "year"].contains(&key.as_str())),
        "{found:?}"
    );
    let day = &answer["days"][10];
    let mut keys: Vec<&str> = day
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.retain(|key| !["hours", "idle", "rank", "together"].contains(key));
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "date", "friends", "grade", "label", "past", "reasons", "you"
        ]
    );
    // Of a friend, the account the member named, one word, and sentences.
    let friend = day["friends"][0].as_object().unwrap();
    assert!(
        friend
            .keys()
            .all(|key| ["id", "grade", "reasons"].contains(&key.as_str()))
    );
    assert_eq!(day["friends"][0]["id"], "ben");
    for company in answer["company"].as_array().unwrap() {
        let mut keys: Vec<&String> = company.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["id", "ties"]);
        for tie in company["ties"].as_array().unwrap() {
            assert_eq!(tie.as_object().unwrap().len(), 2);
        }
    }
    assert!(day["reasons"].as_array().unwrap().len() <= REASONS);
    let text = answer.to_string();
    for private in [
        "1992", "1990", "52.2", "birth", "latitude", "counts", "score",
    ] {
        assert!(!text.contains(private), "{private}");
    }
}

#[test]
fn only_what_can_be_answered_is_asked() {
    let now = date(NOW).unwrap();
    let asked = |body: Value| serde_json::from_value::<Asked>(body).unwrap();
    let sound = |body: Value| asked(body).sound("ana", now);
    let base = json!({"year":2026,"month":12,"purpose":"trip","offset":60});
    let with = |key: &str, value: Value| {
        let mut body = base.clone();
        body[key] = value;
        body
    };
    assert!(sound(base.clone()));
    assert!(sound(with("friends", json!(["ben", "cleo"]))));
    // Last month, for a member whose day has not turned yet, to a year on.
    assert!(sound(with("month", json!(11))));
    assert!(!sound(with("month", json!(10))));
    assert!(!sound(with("month", json!(13))));
    assert!(!sound(with("month", json!(0))));
    assert!(sound(with("year", json!(2027))));
    assert!(!sound(with("year", json!(2028))));
    assert!(!sound(with("offset", json!(900))));
    // Oneself, the same friend twice, no one, and more than a table of them.
    for friends in [
        json!(["ana"]),
        json!(["ben", "ben"]),
        json!([""]),
        json!(["a", "b", "c", "d", "e", "f"]),
        json!(["x".repeat(65)]),
    ] {
        assert!(!sound(with("friends", friends.clone())), "{friends}");
    }
    // A place is both of its numbers, on the globe.
    assert!(!sound(with("latitude", json!(52.2))));
    let mut place = with("latitude", json!(52.2));
    place["longitude"] = json!(21.);
    assert!(sound(place.clone()));
    place["latitude"] = json!(91.);
    assert!(!sound(place));
    // Nothing nobody knows, and no plan there is none of.
    for body in [
        with("name", json!("Ben")),
        with("purpose", json!("heist")),
        json!({"year":2026,"month":12}),
    ] {
        assert!(
            serde_json::from_value::<Asked>(body.clone()).is_err(),
            "{body}"
        );
    }
}

#[tokio::test]
async fn a_day_is_picked_for_members_and_with_friends_who_agreed() {
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    for migration in [
        include_str!("../../../../../server-go/migrations/000002_social.up.sql"),
        include_str!("../../../../../server-go/migrations/000003_synastry_status.up.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&db.pool).await.unwrap();
    }
    // Ana has Pro and no more; the others the plan above it, or none.
    for (id, status, markets, birth) in [
        ("ana", "active", Some("epoch"), Some("1992-10-24")),
        ("ben", "none", None, Some("1990-06-15")),
        ("cleo", "active", None, None),
        ("dan", "active", None, Some("1988-03-03")),
        ("eve", "active", None, Some("1979-08-02")),
    ] {
        sqlx::query("INSERT INTO users(id,email,subscription_status,subscription_expires_at,markets_until,birth_date,birth_time,birth_latitude,birth_longitude,birth_timezone_offset) VALUES($1,$1||'@example.test',$2,now()+interval '9 days',$3::timestamp,$4,'08:30',52.2297,21.0122,1)")
            .bind(id)
            .bind(status)
            .bind(markets)
            .bind(birth)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    let (s, _) = platform_on(db.clone());
    let auth = s.core.auth.clone();
    let app = crate::platform::router(s);
    let path = "/api/astrology/pick-a-day";
    let post = |id: &'static str, body: Value| {
        let bearer = format!(
            "Bearer {}",
            auth.issue_session(id, "m@example.test").unwrap()
        );
        let app = app.clone();
        async move { call(&app, "POST", path, ("authorization", &bearer), body).await }
    };
    let today = Utc::now();
    let asked = |friends: &[&str]| json!({"year":today.year(),"month":today.month(),"purpose":"trip","offset":60,"friends":friends});

    // Not without an account, not without a plan, not with a field nobody
    // knows, and not without a birth to read.
    let (status, _) = call(&app, "POST", path, ("x-none", "x"), asked(&[])).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = post("ben", asked(&[])).await;
    assert_eq!(
        (status, body["plan"].as_str()),
        (StatusCode::PAYMENT_REQUIRED, Some("pro"))
    );
    let mut extra = asked(&[]);
    extra["name"] = "Ben".into();
    for (id, body) in [
        ("ana", extra),
        ("ana", asked(&["ana"])),
        ("cleo", asked(&[])),
    ] {
        let (status, _) = post(id, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{id}: {body}");
    }

    // A friend's chart is read only for two who are friends and have both
    // said yes to comparing charts.
    let friends = |id: &'static str, status: &'static str| {
        let pool = db.pool.clone();
        async move {
            sqlx::query("INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES('f-'||$1,'ana',$1,$2) ON CONFLICT ON CONSTRAINT friendships_one_edge DO UPDATE SET status=EXCLUDED.status")
                .bind(id)
                .bind(status)
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    let consent = |id: &'static str, status: &'static str| {
        let pool = db.pool.clone();
        async move {
            sqlx::query("INSERT INTO synastry_consents(id,user_lo,user_hi,requested_by,status) VALUES('c-'||$1,LEAST('ana',$1::varchar),GREATEST('ana',$1::varchar),'ana',$2) ON CONFLICT (user_lo,user_hi) DO UPDATE SET status=EXCLUDED.status")
                .bind(id)
                .bind(status)
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    let refused_to = |id: &'static str, with: &'static [&'static str]| {
        let answered = post(id, asked(with));
        async move {
            let (status, body) = answered.await;
            assert_eq!(
                (status, body["code"].as_str()),
                (StatusCode::FORBIDDEN, Some("SYNASTRY_NOT_GRANTED")),
                "{id} with {with:?}: {body}"
            );
            assert!(body.get("days").is_none());
        }
    };
    refused_to("ana", &["ben"]).await;
    refused_to("ana", &["nobody-at-all"]).await;
    consent("ben", "accepted").await;
    refused_to("ana", &["ben"]).await;
    friends("ben", "pending").await;
    refused_to("ana", &["ben"]).await;
    friends("ben", "accepted").await;
    for status in ["pending", "declined"] {
        consent("ben", status).await;
        refused_to("ana", &["ben"]).await;
    }
    consent("ben", "accepted").await;
    // It is between those two: nobody else reads with either, and one friend
    // who agreed does not bring in one who did not.
    refused_to("dan", &["ben"]).await;
    refused_to("dan", &["ana"]).await;
    friends("eve", "accepted").await;
    refused_to("ana", &["ben", "eve"]).await;
    // A friend who agreed and has no birth saved cannot be read with.
    friends("cleo", "accepted").await;
    consent("cleo", "accepted").await;
    let (status, body) = post("ana", asked(&["cleo"])).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("NO_BIRTH_DATA"))
    );

    if std::env::var("EPHEMERIS_SERVICE_URL").is_ok() {
        let (status, alone) = post("ana", asked(&[])).await;
        assert_eq!(status, StatusCode::OK, "{alone}");
        assert_eq!(alone["name"], "A trip");
        let days = alone["days"].as_array().unwrap();
        assert!(days.len() >= 28);
        assert!(days.iter().all(|day| day.get("friends").is_none()));
        consent("eve", "accepted").await;
        let (status, together) = post("ana", asked(&["eve", "ben"])).await;
        assert_eq!(status, StatusCode::OK, "{together}");
        for day in together["days"].as_array().unwrap() {
            let with: Vec<&str> = day["friends"]
                .as_array()
                .unwrap()
                .iter()
                .map(|friend| friend["id"].as_str().unwrap())
                .collect();
            assert_eq!(with, ["ben", "eve"]);
        }
        // Nothing of anyone's birth comes back, the member's own included.
        let text = together.to_string();
        for private in ["1992", "1990", "1979", "52.2", "21.0", "birth_", "latitude"] {
            assert!(!text.contains(private), "{private}");
        }
    }
    // A member may ask only so often.
    let mut last = StatusCode::OK;
    for _ in 0..=PER_MINUTE {
        last = post("dan", asked(&[])).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    drop_database(db).await;
}

#[test]
fn a_planet_that_reaches_two_charts_at_once_ties_the_day() {
    let me = person(BIRTHS[0], None);
    let people = [
        me,
        person(BIRTHS[1], Some("ben")),
        person(BIRTHS[2], Some("cleo")),
    ];
    let mut nets = [[0.; 10]; 3];
    // Venus helps the member and Ben, Saturn weighs on all three, and
    // Jupiter helps Ben alone, which is nothing shared.
    (nets[0][VENUS], nets[1][VENUS]) = (1.2, 0.8);
    (nets[0][SATURN], nets[1][SATURN], nets[2][SATURN]) = (-1., -0.5, -2.);
    nets[1][JUPITER] = 2.;
    // What helps one and weighs on the other ties nothing.
    (nets[0][MARS], nets[2][MARS]) = (0.9, -0.9);
    let found = together(&people, &nets);
    assert_eq!(
        found,
        [
            Together {
                planet: "Saturn",
                tone: Tone::Harms,
                friends: vec!["ben".to_owned(), "cleo".to_owned()],
            },
            Together {
                planet: "Venus",
                tone: Tone::Helps,
                friends: vec!["ben".to_owned()],
            },
        ]
    );
    // Alone there is nobody to be tied to.
    assert!(together(&people[..1], &nets[..1]).is_empty());
}
