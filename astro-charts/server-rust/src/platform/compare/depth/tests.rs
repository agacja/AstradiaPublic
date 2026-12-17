use super::*;

// Two charts, as longitudes in `eph::PLANETS`' order, with the Ascendant and
// twelve equal houses from it.
const ONE: [f64; 10] = [
    211.2, 195.4, 233.7, 246.1, 112.9, 183., 312.4, 284.6, 286.5, 231.8,
];
const TWO: [f64; 10] = [
    84.1, 340.2, 64.7, 48.7, 10.6, 104.9, 294.1, 278.2, 283.9, 225.4,
];
fn person(places: [f64; 10], ascendant: Option<f64>) -> Person {
    let mut places = places.map(Some);
    if ascendant.is_none() {
        places[1] = None;
    }
    Person {
        places,
        frame: ascendant.map(|at| (at, (0..12).map(|i| norm(at + 30. * f64::from(i))).collect())),
    }
}
fn utc(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}
/// A sky that stands still but for one planet, which moves steadily.
fn still(planet: usize, start: f64, per_day: f64, days: i64) -> Path {
    let first = utc("2026-12-01T12:00:00Z").timestamp_millis();
    Path(
        (0..days)
            .map(|day| {
                let mut lon = [1.5; 10];
                lon[planet] = norm(start + per_day * day as f64);
                Noon {
                    at: first + day * 86_400_000,
                    lon,
                }
            })
            .collect(),
    )
}
fn none() -> FixedOffset {
    FixedOffset::east_opt(0).unwrap()
}
fn reading(mine: &Person, theirs: &Person) -> Depth {
    let path = still(3, 0., 1.2, 182);
    read(mine, theirs, &path, utc("2026-12-01T12:00:00Z"), none()).unwrap()
}
/// Every text of a reading, wherever it stands.
fn every_text(depth: &Depth) -> Vec<String> {
    fn walk(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::String(text) => out.push(text.clone()),
            serde_json::Value::Array(list) => list.iter().for_each(|v| walk(v, out)),
            serde_json::Value::Object(map) => map.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&serde_json::to_value(depth).unwrap(), &mut out);
    out
}

#[test]
fn there_is_a_text_for_everything_that_can_be_read() {
    let texts = texts().unwrap();
    for text in [
        "Kindred charts",
        "Complementary",
        "Mixed, workable",
        "Challenging",
        "Crucible",
    ] {
        assert!(texts.labels.contains_key(text), "{text}");
    }
    for element in ELEMENTS {
        assert!(texts.elements.contains_key(element), "{element}");
    }
    for (part, speaks) in PARTS.iter().zip(SPEAKS) {
        assert!(texts.needs.contains_key(speaks), "{speaks}");
        assert!(texts.signs.contains_key(part.name), "{}", part.name);
        assert!(texts.parts.contains_key(part.name), "{}", part.name);
        // Every pair a part speaks of is read at length.
        for (a, b) in part.pairs {
            assert!(texts.pairs.contains_key(&format!("{a}-{b}")), "{a} {b}");
        }
    }
    for planet in eph::PLANETS {
        assert!(texts.houses.contains_key(planet), "{planet}");
    }
    for point in std::iter::once("Ascendant").chain(READ) {
        assert!(texts.composite.contains_key(point), "{point}");
    }
    for (i, a) in JOINED.iter().enumerate() {
        for b in &JOINED[i + 1..] {
            assert!(
                texts.composite_aspects.contains_key(&format!("{a}-{b}")),
                "{a} {b}"
            );
        }
    }
    for (mover, _) in MOVERS {
        for (point, _) in POINTS {
            assert!(texts.ahead[mover].contains_key(point), "{mover} {point}");
        }
    }
    for kind in ["new", "full"] {
        for point in ["Sun", "Moon", "Venus"] {
            assert!(texts.moons[kind].contains_key(point), "{kind} {point}");
        }
    }
}

#[test]
fn a_text_names_the_two_as_the_reader_knows_them() {
    let text = "{A} and {b}, {as} and {bs}, {ao} and {bo}. {B} {a}, {As}, {Bs}.";
    assert_eq!(
        said(text, Who::You),
        "You and they, your and their, you and them. They you, Your, Their."
    );
    assert_eq!(
        said(text, Who::They),
        "They and you, their and your, them and you. You they, Their, Your."
    );
    assert_eq!(said("Nothing to name.", Who::You), "Nothing to name.");
}

#[test]
fn every_text_of_a_reading_is_whole() {
    for (a, b) in [
        (Some(15.), Some(200.)),
        (None, Some(200.)),
        (Some(15.), None),
        (None, None),
    ] {
        for (one, two) in [(ONE, TWO), (TWO, ONE), (ONE, ONE)] {
            let depth = reading(&person(one, a), &person(two, b));
            for text in every_text(&depth) {
                assert!(
                    !text.contains(['{', '}', '—', '–', '!', ';']) && !text.contains("  "),
                    "{text}"
                );
            }
            assert_eq!(depth.parts.len(), 6);
            assert!(
                depth
                    .parts
                    .iter()
                    .all(|part| part.contacts.len() <= IN_A_PART)
            );
        }
    }
}

#[test]
fn a_contact_is_told_from_where_the_reader_stands() {
    // The Venus of one of the two, and the Mars of the other, in a trine.
    let mut mine = [None; 10];
    let mut theirs = [None; 10];
    mine[3] = Some(100.);
    theirs[4] = Some(221.);
    let one = Person {
        places: mine,
        frame: None,
    };
    let two = Person {
        places: theirs,
        frame: None,
    };
    let texts = texts().unwrap();
    let told = |mine: &Person, theirs: &Person| {
        let (found, _) = contacts(&mine.places, &theirs.places);
        assert_eq!(found.len(), 1);
        let part = &PARTS[0];
        assert!(part.speaks_of(&found[0]));
        at_length(texts, part, &found).remove(0)
    };
    let mine_is_venus = told(&one, &two);
    assert_eq!(
        (mine_is_venus.mine, mine_is_venus.theirs),
        ("Venus", "Mars")
    );
    assert!(
        mine_is_venus
            .text
            .contains("Your way of showing affection meets their desire")
    );
    assert!(
        mine_is_venus
            .way
            .as_deref()
            .unwrap()
            .contains("They take the initiative in a way you enjoy")
    );
    let mine_is_mars = told(&two, &one);
    assert_eq!((mine_is_mars.mine, mine_is_mars.theirs), ("Mars", "Venus"));
    assert!(
        mine_is_mars
            .text
            .contains("Their way of showing affection meets your desire")
    );
    assert!(
        mine_is_mars
            .way
            .as_deref()
            .unwrap()
            .contains("You take the initiative in a way they enjoy")
    );
    assert_eq!(mine_is_mars.tone, Tone::Flows);
    // A hard angle says the other thing.
    theirs[4] = Some(191.);
    let square = Person {
        places: theirs,
        frame: None,
    };
    let told = told(&one, &square);
    assert_eq!(told.tone, Tone::Tests);
    assert!(
        told.way.as_deref().unwrap().contains("Your timing is off."),
        "{}",
        told.text
    );
}

#[test]
fn the_parts_are_the_short_readings_own() {
    let (one, two) = (person(ONE, Some(15.)), person(TWO, Some(200.)));
    let depth = reading(&one, &two);
    let (found, score) = contacts(&one.places, &two.places);
    assert_eq!(depth.score, score);
    for (part, short) in depth.parts.iter().zip(PARTS.iter()) {
        assert_eq!(part.name, short.name);
        assert_eq!(part.tone, short.stands(&found));
        // What is read at length are the part's own contacts, the ones that
        // count most first.
        let of_part: Vec<_> = found.iter().filter(|c| short.speaks_of(c)).collect();
        assert_eq!(part.contacts.len(), of_part.len().min(IN_A_PART));
        for (out, contact) in part.contacts.iter().zip(of_part) {
            assert_eq!(
                (out.mine, out.theirs),
                (eph::PLANETS[contact.a], eph::PLANETS[contact.b])
            );
        }
    }
    // Venus at 246.1 is in Sagittarius, Venus at 48.7 in Taurus: five signs apart.
    let attraction = &depth.parts[0];
    assert_eq!(attraction.you.as_ref().unwrap().sign, "Sagittarius");
    assert_eq!(attraction.they.as_ref().unwrap().sign, "Taurus");
    assert!(attraction.you.as_ref().unwrap().text.starts_with("You "));
    assert!(attraction.they.as_ref().unwrap().text.starts_with("They "));
    assert!(
        attraction
            .between
            .unwrap()
            .contains("You show love very differently.")
    );
}

#[test]
fn houses_are_read_both_ways_and_only_where_the_hour_is_known() {
    // Houses of thirty degrees from 15 degrees of Aries, and from 20 of Libra.
    let (one, two) = (person(ONE, Some(15.)), person(TWO, Some(200.)));
    let depth = reading(&one, &two);
    assert_eq!(depth.houses.len(), 2);
    let theirs = &depth.houses[0];
    assert_eq!(theirs.whose, "they");
    assert_eq!(theirs.placed.len(), 10);
    // Their Sun at 84.1 is 69 degrees past the first Ascendant: the third house.
    assert_eq!(
        (theirs.placed[0].planet, theirs.placed[0].house),
        ("Sun", 3)
    );
    assert_eq!(theirs.placed[0].area, "communication");
    assert!(
        theirs.placed[0]
            .text
            .starts_with("They bring talk and movement into your daily life.")
    );
    let mine = &depth.houses[1];
    assert_eq!(mine.whose, "you");
    // My Sun at 211.2 is 11 degrees past theirs: the first house.
    assert_eq!((mine.placed[0].planet, mine.placed[0].house), ("Sun", 1));
    assert!(
        mine.placed[0]
            .text
            .starts_with("You bring their personality out.")
    );
    // Without the hour of one, only the houses of the other are known, and
    // the Moon of the one is not.
    let depth = reading(&person(ONE, None), &two);
    assert_eq!(depth.houses.len(), 1);
    assert_eq!(depth.houses[0].whose, "you");
    assert!(
        depth.houses[0]
            .placed
            .iter()
            .all(|placed| placed.planet != "Moon")
    );
    assert!(
        reading(&person(ONE, None), &person(TWO, None))
            .houses
            .is_empty()
    );
}

#[test]
fn the_bonds_chart_is_the_midpoints_on_the_shorter_way() {
    assert!((midpoint(10., 50.) - 30.).abs() < 1e-9);
    assert!((midpoint(50., 10.) - 30.).abs() < 1e-9);
    assert!((midpoint(350., 20.) - 5.).abs() < 1e-9);
    assert!((midpoint(20., 350.) - 5.).abs() < 1e-9);
    let mut a = ONE;
    let mut b = TWO;
    // Suns at 10 and 200: the bond's is at 285. Mercuries at 350 and 185
    // meet at 267.5, and Venuses at 25 and 180 at 102.5, across from the
    // bond's Sun. The other midpoint of those is the one that counts.
    (a[0], b[0]) = (10., 200.);
    (a[2], b[2]) = (350., 185.);
    (a[3], b[3]) = (25., 180.);
    let bond = Composite::of(&person(a, Some(15.)), &person(b, Some(200.)));
    assert!((bond.point("Sun").unwrap() - 285.).abs() < 1e-9);
    assert!((bond.point("Mercury").unwrap() - 267.5).abs() < 1e-9);
    assert!((bond.point("Venus").unwrap() - 282.5).abs() < 1e-9);
    assert!((bond.point("Ascendant").unwrap() - 287.5).abs() < 1e-9);
    // Whole signs from the Ascendant in Capricorn: Sagittarius is the twelfth.
    assert_eq!(bond.house(287.), Some(1));
    assert_eq!(bond.house(267.5), Some(12));
    assert_eq!(bond.house(5.), Some(4));
    let read = bond.read(texts().unwrap());
    assert_eq!(read.planets[0].planet, "Ascendant");
    assert_eq!(read.planets[0].house, None);
    assert_eq!(
        (
            read.planets[1].planet,
            read.planets[1].sign,
            read.planets[1].house
        ),
        ("Sun", "Capricorn", Some(1))
    );
    assert!(
        read.planets[1]
            .text
            .contains("The focus is on the relationship itself")
    );
    assert!(read.aspects.len() <= BOND_ASPECTS);
    // Without one of the hours there is no Ascendant, no house and no Moon.
    let bond = Composite::of(&person(a, None), &person(b, Some(200.)));
    let read = bond.read(texts().unwrap());
    let names: Vec<_> = read.planets.iter().map(|planet| planet.planet).collect();
    assert_eq!(names, ["Sun", "Mercury", "Venus", "Mars"]);
    assert!(read.planets.iter().all(|planet| planet.house.is_none()));
}

#[test]
fn a_day_ahead_is_the_day_the_planet_is_there() {
    let mut places: Places = [None; 10];
    places[0] = Some(40.);
    let bond = Composite {
        places,
        ascendant: None,
    };
    // Venus is at 30 at noon of 1 December and makes one degree a day: it
    // meets the bond's Sun at noon of the 11th, and squares it 90 days later.
    let path = still(3, 30., 1., 182);
    let now = utc("2026-12-01T12:00:00Z");
    let found = passes(texts().unwrap(), &bond, &path);
    let met: Vec<_> = found
        .iter()
        .filter(|event| event.title == "Venus conjunct composite Sun")
        .collect();
    assert_eq!(met.len(), 1);
    assert!(
        (met[0].at - utc("2026-12-11T12:00:00Z"))
            .num_minutes()
            .abs()
            <= 1
    );
    assert_eq!(met[0].tone, Tone::Flows);
    let square = found
        .iter()
        .find(|event| event.title == "Venus square composite Sun")
        .unwrap();
    assert_eq!(square.tone, Tone::Tests);
    assert!(
        (square.at - utc("2027-03-11T12:00:00Z"))
            .num_minutes()
            .abs()
            <= 1
    );
    // Mars meeting a point presses on it, Venus does not.
    let path = still(4, 30., 1., 30);
    let found = passes(texts().unwrap(), &bond, &path);
    let met = found
        .iter()
        .find(|event| event.title == "Mars conjunct composite Sun")
        .unwrap();
    assert_eq!(met.tone, Tone::Tests);
    // The date is the reader's own: noon in London is the next day in Auckland.
    let path = still(3, 30., 1., 182);
    let date = |minutes: i32| {
        let offset = FixedOffset::east_opt(minutes * 60).unwrap();
        ahead(texts().unwrap(), &bond, &path, now, offset)[0].days[0]
            .date
            .clone()
    };
    assert_eq!(date(0), "2026-12-11");
    assert_eq!(date(13 * 60), "2026-12-12");
    assert_eq!(date(-13 * 60), "2026-12-10");
    // What has passed is not ahead.
    let later = ahead(
        texts().unwrap(),
        &bond,
        &path,
        utc("2026-12-20T12:00:00Z"),
        none(),
    );
    assert!(
        later
            .iter()
            .flat_map(|month| &month.days)
            .all(|day| day.date.as_str() > "2026-12-20")
    );
}

#[test]
fn a_month_shows_the_days_that_count_most_in_their_order() {
    let (one, two) = (person(ONE, Some(15.)), person(TWO, Some(200.)));
    let depth = reading(&one, &two);
    assert!(!depth.ahead.is_empty() && depth.ahead.len() <= 7);
    let mut months: Vec<_> = depth
        .ahead
        .iter()
        .map(|month| month.month.clone())
        .collect();
    let given = months.clone();
    months.sort();
    assert_eq!(months, given);
    for month in &depth.ahead {
        assert!(
            month
                .days
                .windows(2)
                .all(|pair| pair[0].date <= pair[1].date),
            "{month:?}"
        );
        assert!(
            month
                .days
                .iter()
                .all(|day| day.date.starts_with(&month.month)),
            "{month:?}"
        );
        for tone in [Tone::Flows, Tone::Tests] {
            let shown = month
                .days
                .iter()
                .filter(|day| day.tone == tone && !day.title.contains("Moon on"))
                .count();
            assert!(shown <= EACH, "{month:?}");
            // One line of a kind a day.
            let days: Vec<_> = month
                .days
                .iter()
                .filter(|day| day.tone == tone && !day.title.contains("Moon on"))
                .map(|day| &day.date)
                .collect();
            let once: std::collections::BTreeSet<_> = days.iter().collect();
            assert_eq!(once.len(), days.len(), "{month:?}");
        }
    }
}

#[test]
fn a_new_or_full_moon_counts_where_it_falls_on_the_bond() {
    let mut places: Places = [None; 10];
    places[0] = Some(252.);
    places[3] = Some(90.);
    let bond = Composite {
        places,
        ascendant: None,
    };
    // The Sun stands at 251 and the Moon makes 13 degrees a day from 219:
    // they meet two and a half days on.
    let first = utc("2026-12-01T12:00:00Z").timestamp_millis();
    let noons = (0..25)
        .map(|day| {
            let mut lon = [1.5; 10];
            lon[0] = 251.;
            lon[1] = norm(218.5 + 13. * f64::from(day));
            Noon {
                at: first + i64::from(day) * 86_400_000,
                lon,
            }
        })
        .collect();
    let found = moons(texts().unwrap(), &bond, &Path(noons));
    assert_eq!(found.len(), 1, "a full Moon at 71 touches nothing");
    assert_eq!(found[0].title, "New Moon on composite Sun");
    assert!(
        (found[0].at - utc("2026-12-04T00:00:00Z"))
            .num_hours()
            .abs()
            <= 1
    );
}

#[test]
fn a_contact_that_goes_both_ways_is_not_told_twice_in_the_same_words() {
    let mut mine = [None; 10];
    let mut theirs = [None; 10];
    // Venus and Mars of both, in trines both ways.
    (mine[3], theirs[4]) = (Some(100.), Some(221.));
    (mine[4], theirs[3]) = (Some(20.), Some(142.));
    let read = |mine: Places, theirs: Places| {
        let (found, _) = contacts(&mine, &theirs);
        at_length(texts().unwrap(), &PARTS[0], &found)
    };
    let twice = read(mine, theirs);
    assert_eq!(twice.len(), 2);
    assert!(twice[0].way.is_some() && twice[0].text.contains("way of showing affection"));
    assert!(
        twice[1].way.is_none()
            && twice[1]
                .text
                .starts_with("The same contact the other way round,")
    );
    // One of them in a square: both angles are told, the planets once.
    theirs[3] = Some(112.);
    let both = read(mine, theirs);
    assert_eq!(both.len(), 2);
    assert!(both.iter().all(|contact| contact.way.is_some()));
    assert!(
        both[1]
            .text
            .starts_with("The same two planets the other way round")
    );
}
