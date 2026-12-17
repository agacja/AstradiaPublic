use super::vedic::{JU, KE, MA, MO, RA, SA, SU, VE, Vedic};
use super::*;
use crate::ephemeris::Planet;
use chrono::TimeZone;
use serde_json::Value;
use std::collections::BTreeMap;

/// A chart with its planets at these longitudes, in `PLANETS`' order, and these cusps.
pub(super) fn chart(places: [f64; 10], cusps: [f64; 12], node: f64) -> Chart {
    let planets: BTreeMap<String, Planet> = PLANETS
        .iter()
        .zip(places)
        .map(|(name, longitude)| {
            let sign = sign_of(longitude);
            (
                name.to_lowercase(),
                Planet {
                    name: (*name).into(),
                    symbol: String::new(),
                    longitude,
                    sign: SIGNS[sign].into(),
                    sign_symbol: String::new(),
                    degree: (longitude % 30.).floor(),
                    minute: 0.,
                    house: eph::house(longitude, &cusps),
                    retrograde: false,
                },
            )
        })
        .collect();
    Chart {
        planets,
        ascendant: cusps[0],
        midheaven: cusps[9],
        house_cusps: cusps.to_vec(),
        aspects: Vec::new(),
        houses: Vec::new(),
        birth_latitude: 0.,
        birth_longitude: 0.,
        true_node: Some(node),
    }
}
/// Equal houses from 0° Aries: the 2nd house is Taurus, the 10th Capricorn.
pub(super) fn equal() -> [f64; 12] {
    std::array::from_fn(|i| i as f64 * 30.)
}
/// Noon on 1 January 2000, when Lahiri's ayanamsa is 23.8531°.
pub(super) fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2000, 1, 1, 12, 0, 0).unwrap()
}
fn sky(places: [f64; 10]) -> Sky {
    Sky::of(&chart(places, equal(), 0.), at(), None)
}
/// The astronomy service takes 6,000 requests a minute: past that, wait for
/// the next minute.
pub(super) fn patiently<T>(ask: impl Fn() -> anyhow::Result<T>) -> T {
    for _ in 0..60 {
        if let Ok(value) = ask() {
            return value;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    panic!("the astronomy service kept refusing")
}

/// Every key anywhere in a JSON value.
fn keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.clone());
                keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}
fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

// ── Lilly's strength, aspects in motion, parallels ──────────────────────────

#[test]
fn lillys_fortitudes_make_a_planet_strong_or_weak() {
    // Jupiter in Sagittarius in the 10th of equal houses from Pisces, far
    // from the Sun: in its own sign, angular, direct, free.
    let cusps: [f64; 12] = std::array::from_fn(|i| eph::norm(330. + i as f64 * 30.));
    let strong = Sky::of(
        &chart(
            [100., 200., 90., 120., 20., 255., 300., 250., 260., 47.],
            cusps,
            0.,
        ),
        at(),
        None,
    );
    assert_eq!(strong.house(JUPITER), Some(10));
    assert!(
        power(&strong, JUPITER) >= 1.3,
        "{}",
        power(&strong, JUPITER)
    );
    // Jupiter in Capricorn, its fall, in the 12th, combust and retrograde.
    let mut weak = Sky::of(
        &chart(
            [282., 200., 90., 120., 20., 280., 300., 250., 260., 47.],
            std::array::from_fn(|i| eph::norm(300. + i as f64 * 30.)),
            0.,
        ),
        at(),
        None,
    );
    weak.retrograde[JUPITER] = true;
    weak.speed[JUPITER] = -0.04;
    assert_eq!(weak.house(JUPITER), Some(12));
    assert!(power(&weak, JUPITER) <= 0.6, "{}", power(&weak, JUPITER));
}

#[test]
fn an_applying_aspect_counts_more_than_a_separating_one() {
    let mut places = [0.; 10];
    places[MOON] = 100.;
    places[VENUS] = 104.; // the Moon, faster, is behind: applying
    places[SUN] = 200.;
    let applying = sky(places);
    assert!(super::applying(&applying, MOON, VENUS, 0.));
    places[MOON] = 108.; // the Moon has passed Venus: separating
    let separating = sky(places);
    assert!(!super::applying(&separating, MOON, VENUS, 0.));
    let counts = |s: &Sky| between(s, MOON, VENUS, |_| 1.).unwrap().strength;
    assert!(counts(&applying) > counts(&separating));
}

#[test]
fn parallels_and_contra_parallels_are_found_in_declination() {
    let mut s = sky([0.; 10]);
    let mut declination = [0.; 10];
    declination[JUPITER] = 18.2;
    declination[PLUTO] = 18.9;
    s.declination = Some(declination);
    assert_eq!(
        parallel(&s, JUPITER, PLUTO).unwrap().detail,
        "Jupiter parallel Pluto in declination, 0.7° from exact."
    );
    declination[PLUTO] = -18.;
    s.declination = Some(declination);
    assert!(
        parallel(&s, JUPITER, PLUTO)
            .unwrap()
            .detail
            .contains("contra-parallel")
    );
    declination[PLUTO] = 5.;
    s.declination = Some(declination);
    assert!(parallel(&s, JUPITER, PLUTO).is_none());
}

// ── Career ──────────────────────────────────────────────────────────────────

/// The Midheaven in Capricorn, Saturn rules it from the 10th; Mars in the
/// 12th, close to rising; Mercury in the 10th, Venus rising before the Sun.
fn builder() -> Sky {
    sky([
        320., // Sun in Aquarius, 11th house
        100., // Moon in Cancer, 4th
        275., // Mercury in Capricorn, 10th
        290., // Venus in Capricorn, 10th, 30° before the Sun
        355., // Mars in Pisces, 12th, close to rising
        170., // Jupiter in Virgo, 6th
        280., // Saturn in Capricorn, 10th
        200., // Uranus in Libra, 7th
        230., // Neptune in Scorpio, 8th
        150., // Pluto in Leo, 5th
    ])
}

#[test]
fn the_career_reading_follows_the_planets_that_govern_the_career() {
    let r = serde_json::to_value(career::read(&builder())).unwrap();
    let picked = r["paths"].as_array().unwrap();
    assert_eq!(picked.len(), 3);
    let reasons: Vec<&str> = picked
        .iter()
        .flat_map(|p| p["reasons"].as_array().unwrap())
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(
        reasons
            .contains(&"Saturn rules your Midheaven and stands in Capricorn in your 10th house."),
        "{reasons:?}"
    );
    for pick in picked {
        assert!(
            ["Very strong fit", "Strong fit", "Good fit", "Light fit"]
                .contains(&pick["fit"].as_str().unwrap())
        );
        assert_eq!(pick["roles"].as_array().unwrap().len(), 4);
        assert!(!pick["reasons"].as_array().unwrap().is_empty());
    }
    assert_eq!(
        r["style"],
        "Your Midheaven in Capricorn: you do best climbing a structure and carrying authority."
    );
    let t = career::tally(&builder());
    let first = career::PATHS
        .iter()
        .position(|p| p.id == picked[0]["id"])
        .unwrap();
    assert!(t.scores.iter().all(|&s| s <= t.scores[first]));
}

#[test]
fn a_planet_on_an_angle_is_found_on_either_side() {
    let mut places = [200.; 10];
    places[MARS] = 355.; // 5° before the Ascendant at 0°
    places[JUPITER] = 273.; // 3° past the Midheaven at 270°
    let s = sky(places);
    assert_eq!(career::on_angle(&s, MARS).unwrap().0, "rising");
    assert_eq!(
        career::on_angle(&s, JUPITER).unwrap().0,
        "at the top of the sky"
    );
    assert!(career::on_angle(&s, SUN).is_none());
}

// ── Love ────────────────────────────────────────────────────────────────────

fn finds<T>(rules: &'static [Rule<T>], id: &str, chart: &T) -> Option<String> {
    let rule = rules.iter().find(|s| s.id == id).unwrap();
    (rule.find)(chart).map(|f| f.detail)
}

#[test]
fn the_signs_of_lasting_love_are_found_and_described() {
    // Venus in Libra in the 7th with Jupiter on it and Saturn sextile, the
    // Sun 25° away in Scorpio.
    let s = sky([215., 60., 200., 190., 300., 192., 250., 20., 80., 140.]);
    let love = |id| finds(&love::LOVE, id, &s);
    assert_eq!(
        love("venus-jupiter").as_deref(),
        Some("Venus in Libra conjunct Jupiter in Libra, 2.0° from exact.")
    );
    assert_eq!(
        love("jupiter-seventh").as_deref(),
        Some("Jupiter in Libra, in your 7th house.")
    );
    assert_eq!(
        love("venus-strong").as_deref(),
        Some("Venus in Libra, strong by sign, house and condition.")
    );
    assert_eq!(
        love("venus-saturn").as_deref(),
        Some("Venus in Libra sextile Saturn in Sagittarius, 0.0° from exact.")
    );
    assert_eq!(love("libra").as_deref(), Some("Venus in Libra."));
    assert!(love("uranus-seventh").is_none());
    assert!(love::score(&s) >= 60, "{}", love::score(&s));
}

#[test]
fn ptolemys_sign_against_marriage_needs_the_moon_near_the_sun_and_saturn() {
    let mut places = [0.; 10];
    places[SUN] = 100.;
    places[MOON] = 110.;
    places[SATURN] = 200.;
    places[VENUS] = 60.;
    assert_eq!(
        finds(&love::LOVE, "no-marriage", &sky(places)).as_deref(),
        Some("The Moon 10.0° from the Sun and square Saturn, 0.0° from exact.")
    );
    places[MOON] = 130.;
    places[SATURN] = 220.;
    assert!(finds(&love::LOVE, "no-marriage", &sky(places)).is_none());
}

#[test]
fn contentment_alone_outweighs_loneliness_or_not() {
    // Uranus in the 7th, the Sun and Moon in Aquarius.
    let free = sky([310., 315., 300., 280., 20., 100., 160., 190., 230., 250.]);
    assert!(finds(&love::ALONE, "uranus-seventh", &free).is_some());
    assert!(love::content_alone(&free));
    // The Moon square Saturn, the Sun with Venus in Libra.
    let lonely = sky([190., 100., 170., 195., 20., 300., 10., 250., 230., 140.]);
    assert!(finds(&love::ALONE, "moon-saturn", &lonely).is_some());
    assert!(finds(&love::ALONE, "sun-venus", &lonely).is_some());
    assert!(!love::content_alone(&lonely));
}

#[test]
fn the_verdict_follows_the_score_and_the_two_weighings() {
    use love::verdict;
    assert_eq!(verdict(75, 20., 0., 20.).id, "partner");
    assert_eq!(verdict(60, 20., 30., 0.).id, "partner");
    assert_eq!(verdict(45, 20., 30., 0.).id, "patient");
    assert_eq!(verdict(40, 20., 30., 0.).id, "patient");
    assert_eq!(verdict(39, 20., 12., 4.).id, "sigma");
    assert_eq!(verdict(39, 20., 6., 0.).id, "sigma");
    assert_eq!(verdict(39, 20., 5., 0.).id, "lone");
    assert_eq!(verdict(10, 20., 7., 8.).id, "lone");
    // A chart with almost no signs either way gets no verdict, not a 50.
    assert_eq!(verdict(50, 0., 0., 0.).id, "open");
    assert_eq!(verdict(20, 5., 9., 0.).id, "open");
}

#[test]
fn balance_and_rising_scores_stay_inside_one_to_ninety_nine() {
    assert_eq!(balance(0., 0.), 50);
    assert!(balance(40., 0.) > 85);
    assert!(balance(0., 40.) < 15);
    assert!(balance(10., 5.) > 50 && balance(5., 10.) < 50);
    assert_eq!(rising(0., 30.), 1);
    assert!(rising(30., 30.) > 60 && rising(30., 30.) < 66);
    assert_eq!(rising(1e6, 30.), 99);
}

// ── The Vedic chart ─────────────────────────────────────────────────────────

/// A Vedic chart from sidereal places: Sun, Moon, Mars, Mercury, Jupiter,
/// Venus, Saturn, then Rahu, and the sidereal Ascendant.
fn vedic(sidereal: [f64; 7], rahu: f64, ascendant: f64) -> Vedic {
    let ay = lahiri(at());
    let mut places = [10.; 10];
    for (from, to) in [SUN, MOON, MARS, MERCURY, JUPITER, VENUS, SATURN]
        .into_iter()
        .enumerate()
    {
        places[to] = eph::norm(sidereal[from] + ay);
    }
    let asc = eph::norm(ascendant + ay);
    let cusps: [f64; 12] = std::array::from_fn(|i| eph::norm(asc + i as f64 * 30.));
    let s = Sky::of(&chart(places, cusps, eph::norm(rahu + ay)), at(), None);
    Vedic::of(&s).unwrap()
}

#[test]
fn the_vedic_chart_is_sidereal_with_whole_sign_houses_and_parasharas_aspects() {
    // Lagna in Leo at 20°: Jupiter at 2° Virgo is in the 2nd house.
    let v = vedic([100., 40., 10., 130., 152., 200., 290.], 50., 140.);
    assert_eq!(v.sign(SU), 3);
    assert_eq!(v.house(JU), 2);
    assert_eq!(v.sign_of_house(1), 4);
    assert_eq!(v.lord(10), VE);
    assert_eq!(v.sign(KE), (v.sign(RA) + 6) % 12);
    // Mars in Aries aspects the 4th, 7th and 8th signs from it.
    for (sign, seen) in [(3, true), (6, true), (7, true), (4, false)] {
        assert_eq!(v.aspects_sign(MA, sign), seen, "Mars on {sign}");
    }
    // Jupiter in Virgo aspects the 5th, 7th and 9th: Capricorn, Pisces, Taurus.
    for sign in [9, 11, 1] {
        assert!(v.aspects_sign(JU, sign));
    }
    // Saturn in Capricorn aspects the 3rd, 7th and 10th: Pisces, Cancer, Libra.
    for sign in [11, 3, 6] {
        assert!(v.aspects_sign(SA, sign));
    }
}

#[test]
fn a_planets_vedic_strength_follows_its_sign_house_and_the_sun() {
    // Jupiter exalted in Cancer in a kendra, Venus debilitated in Virgo and
    // combust, the Sun in Virgo next to it.
    let v = vedic([160., 40., 10., 130., 95., 163., 290.], 50., 5.);
    assert!(v.exalted(JU) && v.house(JU) == 4);
    assert!(v.debilitated(VE) && v.combust(VE));
    assert!(v.bala(JU) > 1.2, "{}", v.bala(JU));
    assert!(v.bala(VE) < 0.8, "{}", v.bala(VE));
}

#[test]
fn associations_are_closest_within_six_degrees() {
    // Moon and Mars together in Aries, 4° apart, then 20° apart.
    let close = vedic([100., 12., 16., 130., 200., 230., 290.], 50., 5.);
    assert_eq!(close.joined(MO, MA).unwrap().0, 1.);
    let wide = vedic([100., 2., 22., 130., 200., 230., 290.], 50., 5.);
    let (strength, detail) = wide.joined(MO, MA).unwrap();
    assert!(strength < 1. && strength > 0.5, "{strength}");
    assert_eq!(detail, "The Moon and Mars together in Aries, 20.0° apart.");
    // Mars in Taurus and Venus in Aries: each in the other's sign.
    let exchange = vedic([100., 200., 40., 130., 200., 10., 290.], 50., 5.);
    assert!(
        exchange
            .joined(MA, VE)
            .unwrap()
            .1
            .contains("each in the other's sign")
    );
}

#[test]
fn gaja_kesari_needs_a_benefic_and_a_sound_jupiter() {
    let rule = |id: &str| vedic::wealth::YOGAS.iter().find(|r| r.id == id).unwrap();
    // Moon in Aries, Jupiter in Cancer (4th from the Moon), Venus in Capricorn
    // aspecting it.
    let yes = vedic([150., 10., 200., 160., 100., 280., 330.], 50., 5.);
    assert!((rule("gaja-kesari").find)(&yes).is_some());
    // No benefic with Jupiter or aspecting it.
    let no_help = vedic([150., 10., 200., 160., 100., 220., 330.], 50., 5.);
    assert!((rule("gaja-kesari").find)(&no_help).is_none());
    // Jupiter debilitated in Capricorn, 4th from a Moon in Libra.
    let fallen = vedic([150., 190., 200., 160., 280., 100., 330.], 50., 5.);
    assert!((rule("gaja-kesari").find)(&fallen).is_none());
}

#[test]
fn mangal_dosha_is_cancelled_by_mars_at_home_or_by_jupiter() {
    let rule = vedic::love::LOVE
        .iter()
        .find(|r| r.id == "mangal-dosha")
        .unwrap();
    // Lagna Aries, Mars in Libra in the 7th, Jupiter in Cancer and Venus,
    // the 7th lord, in Taurus: nothing cancels it.
    let dosha = vedic([100., 40., 190., 130., 100., 45., 290.], 50., 5.);
    assert_eq!(dosha.house(MA), 7);
    assert!((rule.find)(&dosha).is_some());
    // Jupiter in Aquarius aspects Libra (its 9th).
    let saved = vedic([100., 40., 190., 130., 310., 45., 290.], 50., 5.);
    assert!((rule.find)(&saved).is_none());
    // Mars in Scorpio, its own sign, in the 8th.
    let home = vedic([100., 40., 220., 130., 70., 230., 290.], 50., 5.);
    assert_eq!(home.house(MA), 8);
    assert!((rule.find)(&home).is_none());
}

#[test]
fn kemadruma_is_a_moon_alone_with_empty_kendras() {
    // Lagna Aries. Moon in Virgo (6th) alone: the Sun in Leo is allowed, the
    // others in the 3rd, 11th and 9th houses, none in a kendra.
    let alone = vedic([130., 160., 70., 60., 250., 300., 310.], 50., 5.);
    assert!(vedic::wealth::kemadruma(&alone).is_some());
    // Venus beside the Moon, in Libra, breaks it.
    let near = vedic([130., 160., 70., 60., 250., 190., 310.], 50., 5.);
    assert!(vedic::wealth::kemadruma(&near).is_none());
}

#[test]
fn a_planet_dignified_in_its_divisional_charts_counts_more() {
    // Mars at 1° Aries: own sign in the rasi, the drekkana (Aries), the
    // navamsa (Aries), the dasamsa (Aries), the dwadasamsa (Aries), the
    // shodasamsa (Aries) and the trimsamsa (Aries).
    let early = vedic([100., 40., 1., 130., 152., 200., 290.], 50., 140.);
    // Mars at 29° Aries: own sign in the rasi only, among a few.
    let late = vedic([100., 40., 29., 130., 152., 200., 290.], 50., 140.);
    assert!(early.varga_count(MA) >= 6, "{}", early.varga_count(MA));
    assert!(early.varga_count(MA) > late.varga_count(MA));
    assert!(early.bala(MA) > late.bala(MA));
}

// ── The whole answer ────────────────────────────────────────────────────────

#[test]
fn the_answer_gives_both_traditions_and_never_the_method() {
    let all = serde_json::to_value(super::all(&builder())).unwrap();
    for part in ["wealth", "career", "love"] {
        assert!(all[part]["western"].is_object(), "{part}");
        assert!(all[part]["vedic"].is_object(), "{part}");
    }
    let mut found = Vec::new();
    keys(&all, &mut found);
    for secret in [
        "points",
        "weight",
        "strength",
        "method",
        "sources",
        "missing",
        "tier",
        "calibration",
    ] {
        assert!(!found.iter().any(|k| k == secret), "{secret} leaks");
    }
    let mut texts = Vec::new();
    strings(&all, &mut texts);
    for rule in love::LOVE.iter().chain(&love::ALONE) {
        texts.push(rule.title.into());
        texts.push(rule.text.into());
        assert!(
            !rule.title.ends_with('.') && rule.text.ends_with('.'),
            "{}",
            rule.id
        );
    }
    for rule in vedic::wealth::YOGAS
        .iter()
        .chain(&vedic::love::LOVE)
        .chain(&vedic::love::ALONE)
    {
        texts.push(rule.title.into());
        texts.push(rule.text.into());
        assert!(
            !rule.title.ends_with('.') && rule.text.ends_with('.'),
            "{}",
            rule.id
        );
    }
    for path in &career::PATHS {
        texts.push(path.title.into());
        texts.push(path.text.into());
    }
    for score in [10, 45, 80] {
        let v = love::verdict(score, 20., 10., 0.);
        texts.push(v.title.into());
        texts.push(v.text.into());
    }
    texts.push(love::verdict(10, 20., 0., 1.).text.into());
    let open = love::verdict(50, 0., 0., 0.);
    texts.push(open.title.into());
    texts.push(open.text.into());
    for text in &texts {
        for banned in ['—', '–', '!', ';'] {
            assert!(!text.contains(banned), "{banned} in {text}");
        }
        assert!(!text.contains("  ") && text.trim() == text, "{text}");
    }
    for rules in [&love::LOVE[..], &love::ALONE[..]] {
        let mut ids: Vec<&str> = rules.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rules.len());
    }
}

/// The answer of the Oracle route for the `builder` chart, for the app's
/// model tests and the site's stand-in:
/// `ORACLE_FIXTURE=<path> cargo test oracle::tests::fixture -- --ignored`.
#[test]
#[ignore]
fn fixture() {
    let path = std::env::var("ORACLE_FIXTURE").unwrap();
    std::fs::write(
        path,
        serde_json::to_string_pretty(&super::all(&builder())).unwrap() + "\n",
    )
    .unwrap();
}

#[test]
fn the_upapada_is_the_arudha_of_the_12th_house() {
    // Lagna Aries: the 12th is Pisces, its lord Jupiter in Cancer, five signs
    // on. Five signs on from Cancer is Scorpio.
    let v = vedic([100., 40., 10., 130., 100., 200., 290.], 50., 5.);
    assert_eq!(v.upapada(), 7);
    // Jupiter in Pisces itself: the pada falls on the 12th, so it moves to
    // the 10th from there, Sagittarius.
    let home = vedic([100., 40., 10., 130., 340., 200., 290.], 50., 5.);
    assert_eq!(home.upapada(), 8);
}

#[test]
fn uranus_soft_is_ease_alone_and_uranus_tense_is_being_torn() {
    let mut places = [200.; 10];
    places[SUN] = 40.;
    places[MOON] = 330.;
    places[VENUS] = 10.;
    places[URANUS] = 130.; // trine Venus
    let soft = sky(places);
    assert!(finds(&love::ALONE, "venus-uranus-soft", &soft).is_some());
    assert!(finds(&love::ALONE, "venus-uranus-torn", &soft).is_none());
    // The trine does not count against a lasting bond.
    assert!(finds(&love::LOVE, "venus-uranus", &soft).is_none());
    places[URANUS] = 100.; // square Venus
    let torn = sky(places);
    assert!(finds(&love::ALONE, "venus-uranus-torn", &torn).is_some());
    assert!(finds(&love::ALONE, "venus-uranus-soft", &torn).is_none());
    assert!(finds(&love::LOVE, "venus-uranus", &torn).is_some());
}

#[test]
fn lahiri_is_swiss_ephemeris_mean_value_plus_nutation() {
    // Swiss Ephemeris' mean Lahiri at J2000 is 23°51'25.5".
    let j2000 = Utc.with_ymd_and_hms(2000, 1, 1, 12, 0, 0).unwrap();
    let mean = lahiri(j2000) - nutation(eph::jd(j2000));
    assert!((mean - 23.857_09).abs() < 0.000_1, "{mean}");
    // In October 1992 the nutation in longitude was near its height, about
    // 16", the error a straight line through one date made.
    let at = Utc.with_ymd_and_hms(1992, 10, 24, 9, 30, 0).unwrap();
    let wobble = nutation(eph::jd(at)) * 3600.;
    assert!((15.0..17.0).contains(&wobble), "{wobble}");
    let straight = 23.8531 + (eph::jd(at) - 2_451_545.) / 365.25 * 0.013_969;
    let off = (lahiri(at) - straight) * 3600.;
    assert!((28.0..33.0).contains(&off), "{off}");
    // A planet 210.000 56° tropical minus the old value sat at 0°00'02"
    // Scorpio, and minus the right one it sits at 29°59'32" Libra.
    let mercury = 210.000_56 + straight;
    assert_eq!(sign_of(mercury - straight), 7);
    assert_eq!(sign_of(mercury - lahiri(at)), 6);
}

#[test]
fn a_tenth_lord_alone_is_not_called_the_strongest() {
    // Lagna Scorpio, Leo on the 10th and nothing in it: the Sun rules it
    // from Libra, in the 12th.
    let v = vedic([187., 40., 100., 195., 152., 200., 290.], 50., 228.);
    assert!(v.in_house(10).is_empty());
    let r = serde_json::to_value(vedic::career::read(&v)).unwrap();
    let reasons: Vec<&str> = r["paths"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["reasons"].as_array().unwrap())
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(
        reasons
            .iter()
            .any(|r| r.starts_with("The Sun rules your empty 10th house")),
        "{reasons:?}"
    );
    assert!(!reasons.iter().any(|r| r.contains("strongest planet")));
}

#[test]
fn the_sun_in_the_10th_is_counted_once() {
    let mut places = [200.; 10];
    places[SUN] = 280.; // the 10th house of equal houses from Aries
    let t = career::tally(&sky(places));
    let all: Vec<&str> = (0..career::PATH_COUNT)
        .flat_map(|i| t.reasons[i].iter().map(|r| r.1.as_str()))
        .collect();
    assert!(all.contains(&"Sun in Capricorn, in your 10th house of career."));
    assert!(!all.contains(&"Your Sun in your 10th house."));
}

#[test]
fn careers_are_rated_varied_and_named_by_their_placement() {
    // Every career is a whole blend of real paths, named once, and every
    // path has careers.
    let mut titles: Vec<&str> = career::JOBS.iter().map(|j| j.title).collect();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), career::JOBS.len());
    for job in &career::JOBS {
        let whole: f64 = job.shares.iter().map(|&(_, part)| part).sum();
        assert!((whole - 1.).abs() < 1e-9, "{}", job.title);
        assert!(job.shares.iter().all(|&(p, _)| p < career::PATH_COUNT));
    }
    for path in 0..career::PATH_COUNT {
        assert!(
            career::JOBS
                .iter()
                .any(|j| j.shares.iter().any(|&(p, _)| p == path)),
            "{}",
            career::PATHS[path].id
        );
    }
    let r = serde_json::to_value(career::read(&builder())).unwrap();
    let careers = r["careers"].as_array().unwrap();
    assert_eq!(careers.len(), 12);
    let ratings: Vec<u64> = careers
        .iter()
        .map(|c| c["rating"].as_u64().unwrap())
        .collect();
    assert!(ratings.windows(2).all(|w| w[0] >= w[1]), "{ratings:?}");
    assert!(ratings.iter().all(|r| (1..=5).contains(r)));
    let mut fields: BTreeMap<&str, usize> = BTreeMap::new();
    for c in careers {
        assert!(!c["why"].as_str().unwrap().is_empty());
        *fields.entry(c["field"].as_str().unwrap()).or_default() += 1;
    }
    assert!(fields.values().all(|&n| n <= 3), "{fields:?}");
}
