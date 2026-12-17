use super::*;
use chrono::{Duration, TimeZone};
use deck::Tone;
use reading::{Context, Reading};
use spreads::Role;
use std::collections::{HashMap, HashSet};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap()
}

/// Numbers that look random and are the same each time (xorshift).
fn dice(seed: u32) -> impl FnMut() -> Option<u32> {
    let mut x = seed.max(1);
    move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        Some(x)
    }
}

fn card(name: &str) -> &'static deck::Card {
    deck::deck().cards.iter().find(|c| c.name == name).unwrap()
}

fn drawn(name: &str, reversed: bool) -> Drawn {
    Drawn {
        card: card(name),
        reversed,
    }
}

fn open(sign: &'static str) -> Window {
    Window {
        open: true,
        opens_at: now() - Duration::hours(36),
        exact_at: now(),
        closes_at: now() + Duration::hours(36),
        sign,
    }
}

fn context(area: Option<&str>) -> Context {
    Context {
        area: area.map(|id| deck::deck().area(id).unwrap()),
        now: now(),
        moon: Some(open("Gemini")),
    }
}

/// Everything a reading says.
fn words_of(r: &Reading) -> Vec<String> {
    let mut out = vec![r.headline.clone(), r.balance.clone()];
    for s in &r.story {
        out.extend([s.title.clone(), s.text.clone()]);
    }
    for a in &r.advice {
        out.extend([a.when.clone(), a.text.clone()]);
    }
    for c in &r.cards {
        out.extend([
            c.place.clone(),
            c.asks.clone(),
            c.mark.text.to_owned(),
            c.headline.clone(),
            c.meaning.to_owned(),
            c.here.clone(),
            c.question.to_owned(),
            c.picture.to_owned(),
            c.why.clone(),
        ]);
    }
    out
}

#[test]
fn every_spread_reads_every_deal_in_the_house_style() {
    for spread in &SPREADS {
        for seed in 1..400 {
            let cards = deal(spread, &mut dice(seed * 7919)).unwrap();
            assert_eq!(cards.len(), spread.cards);
            let area = (spread.area && seed % 2 == 0)
                .then(|| deck::deck().areas[seed as usize % 12].id.as_str());
            let reading = reading::read(spread, &cards, &context(area));
            assert_eq!(reading.cards.len(), spread.cards);
            assert!(reading.story.len() >= 3, "{}", spread.id);
            // The pages tell the passages and the advice apart by their titles.
            let titles: HashSet<_> = reading.story.iter().map(|s| &s.title).collect();
            let whens: HashSet<_> = reading.advice.iter().map(|a| &a.when).collect();
            assert_eq!(titles.len(), reading.story.len(), "{} {seed}", spread.id);
            assert_eq!(whens.len(), reading.advice.len(), "{} {seed}", spread.id);
            assert!(
                reading.advice.len() >= 2
                    || spread.kind == Kind::Chakras
                    || spread.kind == Kind::Elements
            );
            for text in words_of(&reading) {
                let at = format!("{} {seed}: {text}", spread.id);
                assert!(!text.trim().is_empty(), "{at}");
                assert!(!text.contains([';', '!', '—', '–']), "{at}");
                assert!(
                    !text.contains("  ") && !text.contains(" .") && !text.contains(".."),
                    "{at}"
                );
                assert!(
                    text.chars()
                        .next()
                        .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()),
                    "{at}"
                );
            }
            for text in [&reading.headline, &reading.balance]
                .into_iter()
                .chain(reading.story.iter().map(|s| &s.text))
                .chain(
                    reading
                        .cards
                        .iter()
                        .flat_map(|c| [&c.headline, &c.here, &c.why]),
                )
            {
                assert!(text.ends_with(['.', '?']), "{}: {text}", spread.id);
            }
        }
    }
}

/// Every card, both ways up, in every place of every spread.
#[test]
fn every_card_can_lie_in_every_place() {
    for spread in &SPREADS {
        for (i, place) in spread.places(now()).iter().enumerate() {
            let mut said = HashSet::new();
            for card in &deck::deck().cards {
                if spread.kind == Kind::Majors && !card.is_major() {
                    continue;
                }
                for reversed in [false, true] {
                    let mut cards = deal(spread, &mut dice(11)).unwrap();
                    cards[i] = Drawn { card, reversed };
                    let reading = reading::read(spread, &cards, &context(None));
                    let out = &reading.cards[i];
                    assert_eq!(out.name, card.name);
                    assert!(
                        out.headline.len() > 15 && out.here.len() > 15,
                        "{} {}",
                        spread.id,
                        place.title
                    );
                    said.insert(out.headline.clone());
                }
            }
            // A place says something of its own for each card: for a card both
            // ways up, or at least for each card where it names both its sides.
            let cards = if spread.kind == Kind::Majors { 22 } else { 78 };
            assert!(
                said.len() >= cards,
                "{} {}: {}",
                spread.id,
                place.title,
                said.len()
            );
        }
    }
}

#[test]
fn a_deal_holds_each_card_once_and_is_fair() {
    let celtic = spreads::named("celtic-cross").unwrap();
    let mut firsts: HashMap<&str, u32> = HashMap::new();
    let mut reversed = 0;
    let deals = 39_000;
    let mut next = dice(20_261_201);
    for _ in 0..deals {
        let cards = deal(celtic, &mut next).unwrap();
        let names: HashSet<&str> = cards.iter().map(|d| d.card.name.as_str()).collect();
        assert_eq!(names.len(), 10);
        *firsts.entry(&cards[0].card.name).or_default() += 1;
        reversed += u32::from(cards[0].reversed);
    }
    // 500 of each expected: five standard deviations either way.
    assert_eq!(firsts.len(), 78);
    assert!(
        firsts.values().all(|&n| (390..=610).contains(&n)),
        "{firsts:?}"
    );
    assert!((19_000..=20_000).contains(&reversed), "{reversed}");
}

#[test]
fn a_thrown_number_favours_none() {
    // Numbers from the top of the range are thrown again.
    let mut thrown = [u32::MAX, u32::MAX - 1, 77].into_iter();
    assert_eq!(below(78, &mut || thrown.next()), Some(77));
    assert_eq!(below(78, &mut || None), None);
    assert!(deal(spreads::named("houses").unwrap(), &mut || None).is_none());
}

#[test]
fn the_major_arcana_spread_finds_its_fifth_card() {
    // Wirth: add the four, and take 22 away while more than 22 is left.
    assert_eq!(reading::wirth([4, 8, 18, 1]).0, 9);
    assert_eq!(reading::wirth([4, 8, 5, 5]).0, 0, "22 is the Fool");
    assert_eq!(reading::wirth([0, 1, 2, 3]).0, 6);
    assert_eq!(reading::wirth([21, 20, 3, 0]).0, 0, "44 is 22, the Fool");
    assert_eq!(reading::wirth([21, 20, 19, 18]).0, 12);
    assert!(
        reading::wirth([4, 8, 18, 1])
            .1
            .contains("4 + 8 + 18 + 1 = 31, and 9")
    );
    assert!(
        reading::wirth([21, 20, 19, 18])
            .1
            .contains("12 once 22 is taken away three times")
    );
    let majors = spreads::named("majors").unwrap();
    let mut next = dice(5);
    let mut keys = HashSet::new();
    for _ in 0..2_000 {
        let cards = deal(majors, &mut next).unwrap();
        assert!(cards.iter().all(|d| d.card.is_major()));
        let four: HashSet<&str> = cards[..4].iter().map(|d| d.card.name.as_str()).collect();
        assert_eq!(four.len(), 4);
        assert!(!cards[4].reversed, "a card that is worked out lies upright");
        let sum: usize = cards[..4]
            .iter()
            .map(|d| {
                deck::deck()
                    .cards
                    .iter()
                    .position(|c| c.name == d.card.name)
                    .unwrap()
            })
            .sum();
        let left = if sum > 22 { (sum - 1) % 22 + 1 } else { sum };
        assert_eq!(cards[4].card.name, deck::deck().cards[left % 22].name);
        keys.insert(&cards[4].card.name);
    }
    assert_eq!(keys.len(), 22, "every key comes up");
}

#[test]
fn the_hope_is_the_kinder_side_of_the_card() {
    let celtic = spreads::named("celtic-cross").unwrap();
    let read = |name: &str, reversed: bool| {
        let mut cards = deal(celtic, &mut dice(3)).unwrap();
        cards[8] = drawn(name, reversed);
        let r = reading::read(celtic, &cards, &context(None));
        (r.cards[8].headline.clone(), r.cards[8].mark.text)
    };
    // The Sun is hopeful upright, the Three of Swords reversed.
    let (text, mark) = read("The Sun", false);
    assert!(
        text.contains("On the side of hope is joy, success and clarity"),
        "{text}"
    );
    assert_eq!(mark, "Hope is louder");
    assert_eq!(read("The Sun", true).1, "Fear is louder");
    let (text, mark) = read("Three of Swords", false);
    assert!(
        text.contains("On the side of hope is healing and forgiveness"),
        "{text}"
    );
    assert!(
        text.ends_with("on the side of fear is heartbreak and a painful truth."),
        "{text}"
    );
    assert_eq!(mark, "Fear is louder");
    assert_eq!(read("Three of Swords", true).1, "Hope is louder");
}

#[test]
fn a_card_is_read_by_the_place_it_lies_in() {
    let celtic = spreads::named("celtic-cross").unwrap();
    let mut cards = deal(celtic, &mut dice(3)).unwrap();
    for (i, d) in [
        (0, drawn("The Tower", false)),
        (1, drawn("The Sun", false)),
        (9, drawn("The Star", false)),
    ] {
        // Wherever the deal put this card, it lies in one place only.
        if let Some(j) = cards.iter().position(|c| c.card.name == d.card.name) {
            cards.swap(i, j);
        }
        cards[i] = d;
    }
    let r = reading::read(celtic, &cards, &context(Some("career")));
    assert_eq!(r.about, Some("Career & reputation"));
    assert!(
        r.headline
            .starts_with("It is hard right now, and it gets better."),
        "{}",
        r.headline
    );
    let [heart, challenge] = [&r.cards[0], &r.cards[1]];
    assert_eq!(
        heart.headline,
        "Something that looked solid is coming down, or is about to."
    );
    assert_eq!(heart.mark.text, "A hard place");
    assert!(
        heart.here.contains(
            "The Tower stands for sudden upheaval that reveals the truth. Here that is about career"
        ),
        "{}",
        heart.here
    );
    // The Sun crosses: a good thing overdone.
    assert_eq!(
        challenge.headline,
        "Everything looks so good that a small, real problem goes unseen."
    );
    assert_eq!(challenge.mark.text, "A mild challenge");
    assert_eq!(r.cards[9].mark.text, "A good outcome");
    assert_eq!(r.advice[0].when, "To get past the challenge");
    assert_eq!(
        r.advice[0].text,
        "Use a little less of it, and look at what it hides from you."
    );
    assert!(
        heart.why.contains("The Tower is the card of Mars"),
        "{}",
        heart.why
    );
}

#[test]
fn a_minor_card_is_read_by_its_suit_and_rank_in_the_area() {
    let horseshoe = spreads::named("horseshoe").unwrap();
    let mut cards = deal(horseshoe, &mut dice(9)).unwrap();
    cards[1] = drawn("Five of Swords", false);
    let r = reading::read(horseshoe, &cards, &context(Some("career")));
    assert!(
        r.cards[1].here.contains("In career and reputation, Swords are about strategy at work: decisions, competition and office politics. The Five brings conflict or loss into it."),
        "{}",
        r.cards[1].here
    );
    // Without an area there is nothing to read it in.
    let bare = reading::read(horseshoe, &cards, &context(None));
    assert!(
        !bare.cards[1].here.contains("Swords"),
        "{}",
        bare.cards[1].here
    );
    assert_eq!(bare.about, None);
}

#[test]
fn a_house_knows_its_own_card() {
    let houses = spreads::named("houses").unwrap();
    let mut cards = deal(houses, &mut dice(2)).unwrap();
    cards[0] = drawn("The Emperor", false);
    let r = reading::read(houses, &cards, &context(None));
    // The Emperor is the card of Aries, the first house's sign.
    assert!(
        r.cards[0].here.contains("belongs to this house"),
        "{}",
        r.cards[0].here
    );
    assert!(
        r.story
            .iter()
            .any(|s| s.title == "Where the cards speak loudest"
                && s.text.contains("The Emperor in the 1st"))
    );
    assert_eq!(r.cards[0].place, "Self & identity");
}

#[test]
fn an_element_is_strong_or_strained_by_what_lies_in_it() {
    let elements = spreads::named("elements").unwrap();
    let mut cards = deal(elements, &mut dice(2)).unwrap();
    cards[0] = drawn("Ten of Pentacles", false); // Earth in Earth, kind.
    cards[1] = drawn("Five of Cups", false); // Water in Fire, hard.
    cards[2] = drawn("Two of Swords", false); // Air in Air, open.
    cards[3] = drawn("Ace of Pentacles", true); // Earth in Water, open.
    let r = reading::read(elements, &cards, &context(None));
    assert_eq!(r.cards[0].mark.text, "Strong");
    assert_eq!(r.cards[1].mark.text, "Strained");
    assert!(
        r.cards[1].here.starts_with("Water works against Fire"),
        "{}",
        r.cards[1].here
    );
    assert_eq!(
        r.headline,
        "Your practical life is strongest right now, and your drive needs you most."
    );
}

#[test]
fn the_energy_is_followed_up_from_the_root() {
    let chakras = spreads::named("chakras").unwrap();
    let cards: Vec<Drawn> = [
        ("The Sun", false),
        ("Ace of Cups", false),
        ("Ten of Swords", false),
        ("Two of Cups", false),
        ("Two of Swords", true),
        ("The Star", false),
        ("The World", false),
    ]
    .map(|(name, reversed)| drawn(name, reversed))
    .to_vec();
    let r = reading::read(chakras, &cards, &context(None));
    let marks: Vec<&str> = r.cards.iter().map(|c| c.mark.text).collect();
    assert_eq!(
        marks,
        ["Open", "Open", "Blocked", "Open", "Blocked", "Open", "Open"]
    );
    assert_eq!(
        r.headline,
        "Five of your seven centres are open. You are strongest at the root, and the solar plexus needs you most."
    );
    assert!(
        r.story[3]
            .text
            .contains("first meets resistance at the solar plexus")
    );
}

#[test]
fn the_year_names_its_months_and_its_turning_points() {
    let year = spreads::named("year").unwrap();
    let mut cards = vec![drawn("Two of Pentacles", false); 13];
    cards[2] = drawn("The Sun", false);
    cards[7] = drawn("The Tower", false);
    cards[12] = drawn("The Star", false);
    let r = reading::read(year, &cards, &context(None));
    assert_eq!(
        r.headline,
        "A kind year, with February 2027 as its high point and July 2027 as the month to go gently."
    );
    let turns = r.story.last().unwrap();
    assert_eq!(
        turns.text,
        "The Major Arcana cards fall on February 2027 and July 2027, and those are the turning points of your year."
    );
    assert_eq!(r.cards[0].place, "December 2026");
    assert_eq!(r.story[1].title, "December 2026 to February 2027");
}

#[test]
fn a_spread_that_waits_for_the_moon_opens_with_it() {
    let closed = Window {
        open: false,
        ..open("Cancer")
    };
    let ask = |spread: &str, moons: Option<(Window, Window)>| {
        let asked = Asked {
            spread: spread.to_owned(),
            area: None,
        };
        answer(&asked, now(), moons, &mut dice(1))
    };
    let full = (closed, open("Cancer"));
    let new = (open("Sagittarius"), closed);
    let Ok(Outcome::Read(read)) = ask("full-moon", Some(full)) else {
        panic!("the full Moon is there")
    };
    assert_eq!(read.reading.story[0].title, "Full Moon in Cancer");
    assert!(matches!(ask("full-moon", Some(new)), Ok(Outcome::Closed)));
    let Ok(Outcome::Read(read)) = ask("new-moon", Some(new)) else {
        panic!("the new Moon is there")
    };
    assert_eq!(read.reading.story[0].title, "New Moon in Sagittarius");
    assert!(matches!(ask("new-moon", Some(full)), Ok(Outcome::Closed)));
    // Without knowing where the Moon is, a Moon's spread is not read.
    assert!(matches!(ask("new-moon", None), Err(Error::Unavailable)));
    assert!(matches!(ask("celtic-cross", None), Ok(Outcome::Read(_))));
}

#[test]
fn what_is_asked_is_checked() {
    let ask = |spread: &str, area: Option<&str>| {
        let asked = Asked {
            spread: spread.to_owned(),
            area: area.map(str::to_owned),
        };
        answer(&asked, now(), None, &mut dice(1))
    };
    assert!(matches!(ask("three", None), Err(Error::Invalid)));
    assert!(matches!(ask("", None), Err(Error::Invalid)));
    assert!(matches!(
        ask("celtic-cross", Some("career")),
        Ok(Outcome::Read(_))
    ));
    assert!(matches!(
        ask("celtic-cross", Some("weather")),
        Err(Error::Invalid)
    ));
    // Only the spreads that can be about an area take one.
    assert!(matches!(
        ask("chakras", Some("career")),
        Err(Error::Invalid)
    ));
}

#[test]
fn the_offer_says_what_a_page_needs() {
    let new = open("Sagittarius");
    let full = Window {
        open: false,
        ..open("Cancer")
    };
    let value = serde_json::to_value(offer(now(), (new, full))).unwrap();
    let spreads = value["spreads"].as_array().unwrap();
    assert_eq!(spreads.len(), 11);
    assert_eq!(spreads[0]["id"], "celtic-cross");
    assert_eq!(spreads[0]["places"].as_array().unwrap().len(), 10);
    assert_eq!(spreads[0]["places"][1]["turned"], true);
    assert!(spreads[0]["window"].is_null() && spreads[0]["moon"].is_null());
    let find = |id: &str| spreads.iter().find(|s| s["id"] == id).unwrap();
    assert_eq!(find("new-moon")["moon"], "new");
    assert_eq!(find("new-moon")["window"]["open"], true);
    assert_eq!(find("full-moon")["window"]["open"], false);
    assert_eq!(find("full-moon")["window"]["sign"], "Cancer");
    assert!(find("full-moon")["window"]["opensAt"].is_string());
    for s in spreads {
        let short = s["short"].as_str().unwrap();
        assert!((10..=32).contains(&short.len()), "{short}");
        assert!(short.starts_with(char::is_uppercase) && !short.ends_with('.'));
    }
}

/// The apps read the times as "2026-12-22T13:28:45Z", without fractions.
#[test]
fn the_moons_times_are_whole_seconds() {
    let (new, full) = moon::windows(now()).unwrap();
    for window in [new, full] {
        let value = serde_json::to_value(window).unwrap();
        for key in ["opensAt", "exactAt", "closesAt"] {
            let text = value[key].as_str().unwrap();
            assert!(text.len() == 20 && text.ends_with('Z'), "{key}: {text}");
        }
    }
}

/// The tone of a card decides the mark of its place, and a place never marks
/// a hard card as one that flows, but where the place itself turns it.
#[test]
fn a_hard_card_flows_only_where_its_place_turns_it() {
    let mut seen = HashSet::new();
    for spread in &SPREADS {
        for place in spread.places(now()) {
            if words::say(place.role, Tone::Heavy).0 == words::Mark::Flow {
                seen.insert(format!("{:?}", place.role));
            }
        }
    }
    // A hard time that is passing is good news.
    assert_eq!(seen, HashSet::from([format!("{:?}", Role::Passing)]));
}

/// Card names stand in a sentence as they are spoken.
#[test]
fn a_card_is_called_by_its_name() {
    assert_eq!(drawn("The Fool", false).label(), "the Fool");
    assert_eq!(
        drawn("Ten of Cups", true).label(),
        "the Ten of Cups reversed"
    );
    assert_eq!(drawn("Strength", false).label(), "Strength");
    assert_eq!(
        drawn("Wheel of Fortune", true).label(),
        "the Wheel of Fortune reversed"
    );
    for spread in &SPREADS {
        for seed in 1..60 {
            let cards = deal(spread, &mut dice(seed * 101)).unwrap();
            let r = reading::read(spread, &cards, &context(None));
            let told = r.story.iter().map(|s| &s.text);
            for text in [&r.headline, &r.balance].into_iter().chain(told) {
                // Never "is Ten of Cups", always "is the Ten of Cups".
                for card in &deck::deck().cards[MAJORS..] {
                    for (at, _) in text.match_indices(card.name.as_str()) {
                        let before = &text[..at];
                        assert!(
                            before.ends_with("the ") || before.ends_with("The "),
                            "{text}"
                        );
                    }
                }
            }
        }
    }
}

/// A kind card in the way is a good thing overdone, so it is not told to be
/// enjoyed there.
#[test]
fn advice_fits_the_place() {
    let full = spreads::named("full-moon").unwrap();
    let mut cards = deal(full, &mut dice(6)).unwrap();
    cards[2] = drawn("Nine of Cups", false);
    let r = reading::read(full, &cards, &context(None));
    assert_eq!(r.advice[0].when, "To let go");
    assert_eq!(
        r.advice[0].text,
        "Keep the good in it, and put down the part you overdo."
    );
    assert_eq!(r.cards[2].advice, r.advice[0].text);
    // A hard card keeps its own advice, and so does a kind one that helps.
    cards[2] = drawn("The Devil", false);
    cards[3] = drawn("Nine of Cups", false);
    let r = reading::read(full, &cards, &context(None));
    assert_eq!(
        r.advice[0].text,
        "Name what binds you, and what it costs you."
    );
    assert_eq!(
        r.cards[3].advice,
        "Enjoy the wish that came true, and be grateful."
    );
}

/// The legacy client cannot distinguish a preview from a drawable spread.
#[tokio::test]
async fn guests_can_preview_every_spread_but_only_draw_the_free_ones() {
    use crate::platform::tests::{call, platform};
    use serde_json::json;
    let app = crate::platform::router(platform());
    let guest = ("x-none", "x");
    let list = "/api/tarot/spreads";
    let (status, legacy) = call(&app, "GET", list, guest, json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let free: Vec<_> = legacy["spreads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(free, ["elements", "full-moon", "new-moon"]);

    let (status, preview) = call(
        &app,
        "GET",
        "/api/tarot/spreads?includePro=true",
        guest,
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let offers = preview["spreads"].as_array().unwrap();
    assert_eq!(offers.len(), 11);
    for spread in offers {
        let id = spread["id"].as_str().unwrap();
        let paid = !free.contains(&id);
        assert_eq!(spread["requiresPro"], paid);
        let (status, body) = call(
            &app,
            "POST",
            "/api/tarot/reading",
            guest,
            json!({"spread":id}),
        )
        .await;
        if paid {
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{id}");
        } else if status == StatusCode::CONFLICT {
            assert!(id.ends_with("-moon"));
            assert_eq!(body["code"], "MOON_NOT_THERE");
        } else {
            assert_eq!(status, StatusCode::OK, "{id}");
        }
    }
}

/// A preview is never proof of access. Paid draws use the current membership.
#[tokio::test]
async fn advanced_spreads_check_the_account_at_draw_time() {
    use crate::platform::tests::{call, database, drop_database, platform_on};
    use serde_json::json;
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    let (s, _) = platform_on(db.clone());
    let auth = s.core.auth.clone();
    let app = crate::platform::router(s);
    for (id, status, expires, markets, enabled) in [
        ("free", "none", 7, None, false),
        ("pro", "active", 7, Some("epoch"), true),
        ("markets", "active", 7, None, true),
        ("expired", "active", -1, None, false),
    ] {
        sqlx::query("INSERT INTO users(id,email,subscription_status,subscription_expires_at,markets_until) VALUES($1,$1||'@example.test',$2,now()+$3::int*interval '1 day',$4::timestamp)")
            .bind(id).bind(status).bind(expires).bind(markets)
            .execute(&db.pool).await.unwrap();
        let token = format!(
            "Bearer {}",
            auth.issue_session(id, "m@example.test").unwrap()
        );
        let header = ("authorization", token.as_str());
        let (status, list) = call(&app, "GET", "/api/tarot/spreads", header, json!({})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            list["spreads"].as_array().unwrap().len(),
            if enabled { 11 } else { 3 }
        );
        let (status, body) = call(
            &app,
            "POST",
            "/api/tarot/reading",
            header,
            json!({"spread":"celtic-cross"}),
        )
        .await;
        if enabled {
            assert_eq!(status, StatusCode::OK, "{id}");
            assert_eq!(body["cards"].as_array().unwrap().len(), 10);
        } else {
            assert_eq!(status, StatusCode::PAYMENT_REQUIRED, "{id}");
            assert_eq!(body["plan"], "pro");
        }
    }
    drop_database(db).await;
}
