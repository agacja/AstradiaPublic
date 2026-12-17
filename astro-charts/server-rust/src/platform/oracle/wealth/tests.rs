use super::super::tests::{at, chart, equal, patiently};
use super::*;
use serde_json::Value;

/// Jupiter in Taurus in the 2nd house with Pluto on it, Venus trine both,
/// Mars in Capricorn in the 10th, the North Node in the 2nd.
fn rich() -> Value {
    let c = chart(
        [100., 200., 90., 165., 280., 45., 300., 250., 260., 47.],
        equal(),
        44.,
    );
    serde_json::to_value(read(&Sky::of(&c, at(), None))).unwrap()
}
fn ids(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect()
}

#[test]
fn the_classic_signatures_are_found_tagged_and_described() {
    let r = rich();
    let found = ids(&r["signs"]);
    for id in [
        "jupiter-second",
        "jupiter-pluto",
        "venus-jupiter",
        "mars-drive",
        "node-money",
    ] {
        assert!(found.contains(&id), "{id} in {found:?}");
    }
    let named = |id: &str| {
        r["signs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        named("jupiter-second")["detail"],
        "Jupiter in Taurus, in your 2nd house."
    );
    assert_eq!(named("jupiter-pluto")["tag"], "Billionaire aspect");
    assert_eq!(named("mars-drive")["tag"], "Wealth aspect");
    assert_eq!(
        named("jupiter-pluto")["detail"],
        "Jupiter in Taurus conjunct Pluto in Taurus, 2.0° from exact."
    );
    for sign in r["signs"].as_array().unwrap() {
        assert!(
            ["Very strong", "Strong", "Moderate", "Light"]
                .contains(&sign["power"].as_str().unwrap())
        );
    }
    let score = r["score"].as_u64().unwrap();
    assert!((40..=99).contains(&score), "{score}");
    assert!(
        r["lead"]
            .as_str()
            .unwrap()
            .starts_with("Your strongest wealth sign: ")
    );
}

#[test]
fn a_sign_counts_more_when_its_planets_are_strong() {
    // Jupiter conjunct Pluto in Taurus, by day and by night, with Jupiter in
    // the 2nd (succedent) or in the 12th (cadent, Lilly's worst house).
    let in_second = Sky::of(
        &chart(
            [100., 200., 90., 165., 280., 45., 300., 250., 260., 47.],
            equal(),
            44.,
        ),
        at(),
        None,
    );
    let cusps: [f64; 12] = std::array::from_fn(|i| eph::norm(60. + i as f64 * 30.));
    let in_twelfth = Sky::of(
        &chart(
            [100., 200., 90., 165., 280., 45., 300., 250., 260., 47.],
            cusps,
            44.,
        ),
        at(),
        None,
    );
    assert_eq!(in_twelfth.house(JUPITER), Some(12));
    let strength = |sky: &Sky| jupiter_pluto(sky).unwrap().strength;
    assert!(strength(&in_second) > strength(&in_twelfth));
    assert!(total(&in_second) > total(&in_twelfth));
}

#[test]
fn a_chart_from_a_date_alone_has_no_house_signatures() {
    const NEED_HOUSES: [&str; 16] = [
        "jupiter-second",
        "fortune-benefic",
        "fortune-ruler",
        "pluto-money",
        "jupiter-eighth",
        "second-ruler",
        "money-career",
        "money-shared",
        "money-gains",
        "venus-money",
        "jupiter-career",
        "saturn-money",
        "sun-tenth",
        "fortune-house",
        "saturn-career",
        "node-money",
    ];
    for id in DATED {
        assert!(!NEED_HOUSES.contains(&id), "{id} is dated but needs houses");
    }
    let mut seed = 7_u64;
    for _ in 0..300 {
        let lon: [f64; 10] = std::array::from_fn(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 36_000) as f64 / 100.
        });
        let sky = Sky::dated(lon);
        for s in SIGNATURES.iter().filter(|s| NEED_HOUSES.contains(&s.id)) {
            assert!((s.find)(&sky).is_none(), "{} found without houses", s.id);
        }
        assert!(total(&sky) >= 0.);
    }
}

#[test]
fn the_famous_are_named_only_with_dated_signs() {
    for (id, names) in famous() {
        assert!(DATED.contains(&id.as_str()) && !names.is_empty(), "{id}");
    }
}

#[test]
fn every_text_is_plain() {
    let mut texts: Vec<String> = Vec::new();
    for score in [1, 20, 50, 70, 95] {
        texts.push(label(score).into());
    }
    for s in &SIGNATURES {
        texts.push(s.title.into());
        texts.push(s.text.into());
        assert!(!s.title.ends_with('.') && s.text.ends_with('.'), "{}", s.id);
    }
    for text in &texts {
        for banned in ['—', '–', '!', ';'] {
            assert!(!text.contains(banned), "{banned} in {text}");
        }
        assert!(!text.contains("  ") && text.trim() == text, "{text}");
    }
    let mut ids: Vec<&str> = SIGNATURES.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), SIGNATURES.len());
}

/// The famous born with each dated sign. Needs the astronomy service: run
/// with its address and secret in the environment, then commit
/// `data/wealth-famous.json`.
#[test]
#[ignore]
fn famous_born_with_each_sign() {
    use chrono::NaiveDate;
    // Billionaires and their dates of birth, all public.
    const FAMOUS: [(&str, &str); 24] = [
        ("Bill Gates", "1955-10-28"),
        ("Warren Buffett", "1930-08-30"),
        ("Jeff Bezos", "1964-01-12"),
        ("Elon Musk", "1971-06-28"),
        ("Mark Zuckerberg", "1984-05-14"),
        ("Larry Ellison", "1944-08-17"),
        ("Larry Page", "1973-03-26"),
        ("Sergey Brin", "1973-08-21"),
        ("Bernard Arnault", "1949-03-05"),
        ("Steve Ballmer", "1956-03-24"),
        ("Michael Bloomberg", "1942-02-14"),
        ("Jensen Huang", "1963-02-17"),
        ("Mukesh Ambani", "1957-04-19"),
        ("Oprah Winfrey", "1954-01-29"),
        ("Phil Knight", "1938-02-24"),
        ("Michael Dell", "1965-02-23"),
        ("Rihanna", "1988-02-20"),
        ("Taylor Swift", "1989-12-13"),
        ("Jack Ma", "1964-09-10"),
        ("Amancio Ortega", "1936-03-28"),
        ("Steve Jobs", "1955-02-24"),
        ("Gautam Adani", "1962-06-24"),
        ("Carlos Slim", "1940-01-28"),
        ("Françoise Bettencourt Meyers", "1953-07-10"),
    ];
    let mut famous: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, born) in FAMOUS {
        let noon = NaiveDate::parse_from_str(born, "%Y-%m-%d")
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        let positions: [crate::ephemeris::Position; 10] =
            std::array::from_fn(|i| patiently(|| eph::position(noon, i)));
        let mut sky = Sky::dated(std::array::from_fn(|i| eph::norm(positions[i].longitude)));
        sky.speed = std::array::from_fn(|i| positions[i].speed_longitude);
        sky.retrograde = std::array::from_fn(|i| i > 1 && positions[i].speed_longitude < 0.);
        sky.declination = Some(std::array::from_fn(|i| positions[i].declination));
        for s in SIGNATURES.iter().filter(|s| DATED.contains(&s.id)) {
            if (s.find)(&sky).is_some() {
                famous.entry(s.id.into()).or_default().push(name.into());
            }
        }
    }
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/data/wealth-famous.json"),
        serde_json::to_string_pretty(&famous).unwrap() + "\n",
    )
    .unwrap();
}
