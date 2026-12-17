//! The pages people find by searching, and what a shared link shows.
//!
//! The site is one application drawn in the browser. A search engine and a
//! messenger that previews a link read what the server sends, so for every
//! path this sends the same application with that path's own title and
//! description, and for the pages made to be found (the calculators and the
//! birth charts of the sixty markets) with their text too, as plain HTML the
//! application replaces once it runs. The text is kept here once: the
//! application gets it as JSON, inside the page or from `/api/pages`.
//!
//! An asset's page says on which day it was born, where, and in which sign
//! each planet stood. That is public history and any almanac. It never gives
//! the hour, a degree, a house or anything a signal is read from.
use super::{Error, Platform, Result, charts, compare};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{DateTime, Datelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write as _, sync::LazyLock};

const SITE: &str = "https://astradia.xyz";

// ── What a page says ────────────────────────────────────────────────────────

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Section {
    head: String,
    text: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Question {
    q: String,
    a: String,
}
/// A page as `data/pages.json` keeps it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    path: String,
    /// The screen of the application the calculator opens.
    opens: String,
    button: String,
    title: String,
    description: String,
    h1: String,
    lead: String,
    sections: Vec<Section>,
    faq: Vec<Question>,
    related: Vec<String>,
}
/// A planet's place in a page about a market: the sign, and what is said of it.
#[derive(Clone, Debug, Serialize)]
struct Stands {
    planet: &'static str,
    sign: String,
    text: String,
}
/// A link to another page, with a few words on it.
#[derive(Clone, Debug, Serialize)]
struct Link {
    path: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    /// The market it is about, for its mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    symbol: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
struct Group {
    head: String,
    links: Vec<Link>,
}
/// A page as it is shown.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Page {
    path: String,
    title: String,
    description: String,
    h1: String,
    lead: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    opens: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    button: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    symbol: Option<String>,
    sky: Vec<Stands>,
    sections: Vec<Section>,
    groups: Vec<Group>,
    faq: Vec<Question>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sky {
    slug: String,
    /// In `eph::PLANETS`' order.
    signs: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Skies {
    /// What each planet says in each sign, Sun to Saturn.
    texts: BTreeMap<String, BTreeMap<String, String>>,
    assets: BTreeMap<String, Sky>,
}

static SKIES: LazyLock<std::result::Result<Skies, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/asset-skies.json")).map_err(|e| e.to_string())
});
static WRITTEN: LazyLock<std::result::Result<Vec<Written>, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/pages.json")).map_err(|e| e.to_string())
});

/// The kinds of market, as the list of all sixty is grouped.
const KINDS: [(&str, &str); 4] = [
    ("crypto", "Crypto"),
    ("stock", "Companies"),
    ("index", "Indices"),
    ("commodity", "Commodities"),
];
const CHARTS: &str = "/birth-charts";
const CHARTS_NAME: &str = "Birth charts of the markets";

fn chart_path(slug: &str) -> String {
    format!("{CHARTS}/{slug}")
}
/// "an Aquarius", "a Leo".
fn article(word: &str) -> &'static str {
    if word.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

/// A market as its page needs it.
struct Asset {
    symbol: String,
    name: String,
    kind: String,
    slug: String,
    born: DateTime<Utc>,
    /// "First traded".
    event: String,
    place: Option<String>,
    /// Whether the place is a company's headquarters.
    seat: bool,
    signs: Vec<String>,
}
impl Asset {
    fn day(&self) -> String {
        self.born.format("%-d %B %Y").to_string()
    }
    /// "Nvidia first traded on 22 January 1999, with the company based in Santa Clara".
    fn birth(&self) -> String {
        let name = &self.name;
        let day = self.day();
        if self.kind == "crypto" {
            return format!("{name} was born on {day}");
        }
        let event = self.event.to_lowercase();
        let verb = match event.as_str() {
            "launched" | "first published" => format!("was {event}"),
            _ => event,
        };
        match (&self.place, self.seat) {
            (Some(place), true) => {
                format!("{name} {verb} on {day}, with the company based in {place}")
            }
            (Some(place), false) => format!("{name} {verb} in {place} on {day}"),
            (None, _) => format!("{name} {verb} on {day}"),
        }
    }
    fn sign(&self, planet: usize) -> &str {
        self.signs.get(planet).map_or("", String::as_str)
    }
}

fn assets() -> Result<Vec<Asset>> {
    let skies = SKIES.as_ref().map_err(|_| Error::Unavailable)?;
    let data = charts::assets_data();
    skies
        .assets
        .iter()
        .map(|(symbol, sky)| {
            let a = &data[symbol];
            let text = |key: &str| a[key].as_str().map(str::to_owned);
            let kind = text("kind").ok_or(Error::Unavailable)?;
            Ok(Asset {
                symbol: symbol.clone(),
                name: text("name").ok_or(Error::Unavailable)?,
                slug: sky.slug.clone(),
                // The day as the place of birth counted it.
                born: charts::date(
                    a["civilDate"]
                        .as_str()
                        .or(a["birthDate"].as_str())
                        .ok_or(Error::Unavailable)?,
                )?,
                event: text("event").unwrap_or_else(|| {
                    if kind == "crypto" {
                        "Born".into()
                    } else {
                        "First traded".into()
                    }
                }),
                kind,
                place: text("place"),
                seat: a["locationConfidence"] == "headquarters",
                signs: sky.signs.clone(),
            })
        })
        .collect()
}

/// The year in which a planet with a round of `years` is next where it was.
fn next_return(born: DateTime<Utc>, years: f64, now: DateTime<Utc>) -> i32 {
    let birth = f64::from(born.year()) + f64::from(born.ordinal()) / 365.25;
    let today = f64::from(now.year()) + f64::from(now.ordinal()) / 365.25;
    let rounds = ((today - birth) / years).floor().max(0.) + 1.;
    (birth + rounds * years).floor() as i32
}

fn asset_page(asset: &Asset, all: &[Asset], now: DateTime<Utc>) -> Result<Page> {
    let skies = SKIES.as_ref().map_err(|_| Error::Unavailable)?;
    let name = &asset.name;
    let (sun, moon) = (asset.sign(0), asset.sign(1));
    let sky = crate::ephemeris::PLANETS
        .iter()
        .zip(&asset.signs)
        .map(|(planet, sign)| Stands {
            planet,
            sign: sign.clone(),
            text: skies
                .texts
                .get(*planet)
                .and_then(|signs| signs.get(sign))
                .cloned()
                .unwrap_or_default(),
        })
        .collect();
    let link = |other: &Asset, note: String| Link {
        path: chart_path(&other.slug),
        name: other.name.clone(),
        note: Some(note),
        symbol: Some(other.symbol.clone()),
    };
    let alike: Vec<Link> = all
        .iter()
        .filter(|other| other.symbol != asset.symbol && other.sign(0) == sun)
        .map(|other| link(other, other.day()))
        .collect();
    let same: Vec<Link> = all
        .iter()
        .filter(|other| {
            other.symbol != asset.symbol && other.kind == asset.kind && other.sign(0) != sun
        })
        .take(8)
        .map(|other| link(other, format!("{} Sun", other.sign(0))))
        .collect();
    let mut groups = Vec::new();
    if !alike.is_empty() {
        groups.push(Group {
            head: format!("Also born under {sun}"),
            links: alike,
        });
    }
    if !same.is_empty() {
        groups.push(Group {
            head: "More birth charts".into(),
            links: same,
        });
    }
    let what = match asset.kind.as_str() {
        "stock" => {
            "A company is born, for an astrologer of the markets, on the day its shares are first traded, in the city it is run from."
        }
        "crypto" => {
            "A coin is born when its network starts. There is no city to it, so astrologers of the markets cast its chart by convention."
        }
        "index" => {
            "An index is born on the day it is first published or traded, in the city of its exchange."
        }
        _ => {
            "A commodity has been there for ever. Astrologers of the markets take the day its trading began in the form it has today."
        }
    };
    let jupiter = next_return(asset.born, 11.862, now);
    let saturn = next_return(asset.born, 29.457, now);
    Ok(Page {
        path: chart_path(&asset.slug),
        title: format!("{name} birth chart and zodiac sign: {sun}"),
        description: format!(
            "{}, under {} {sun} Sun and {} {moon} Moon. The sky of that day, planet by planet, in plain words.",
            asset.birth(),
            article(sun),
            article(moon),
        ),
        h1: format!("{name}’s birth chart"),
        lead: format!(
            "{}. {name} is {} {sun}, with the Moon in {moon}. This is the sky it was born under.",
            asset.birth(),
            article(sun),
        ),
        opens: Some("signals".into()),
        button: Some("See what Astradia reads for it today".into()),
        symbol: Some(asset.symbol.clone()),
        sky,
        sections: vec![
            Section {
                head: "When a market is born".into(),
                text: vec![
                    what.into(),
                    format!("For {name} that day is {}.", asset.day()),
                ],
            },
            Section {
                head: "Its rounds".into(),
                text: vec![format!(
                    "Jupiter takes not quite twelve years around the zodiac and Saturn twenty-nine and a half. {name}’s next Jupiter return, read as a year that opens, comes around {jupiter}. Its next Saturn return, read as a year that tests, comes around {saturn}."
                )],
            },
            Section {
                head: "How Astradia reads it".into(),
                text: vec![
                    format!("Astradia reads {name}’s chart against the sky of every day by two systems, Western astrology and Kabbalah, and shows members both with their reasons. The market’s weather is free."),
                    "It is a symbolic reading, for entertainment and education. No trading advantage has been established for it, and nothing here is financial advice.".into(),
                ],
            },
        ],
        groups,
        faq: vec![
            Question {
                q: format!("When was {name} born?"),
                a: format!("{}. That is the day this chart is read from.", asset.birth()),
            },
            Question {
                q: format!("What is {name}’s zodiac sign?"),
                a: format!("{sun}. The Sun was in {sun} on {}, and the Moon in {moon}.", asset.day()),
            },
            Question {
                q: format!("Can a birth chart say where {name}’s price goes?"),
                a: "Nobody has shown that it can. Read it as symbolism and not as a forecast, and do not trade on it.".into(),
            },
        ],
    })
}

fn charts_page(all: &[Asset]) -> Page {
    let groups = KINDS
        .iter()
        .map(|(kind, head)| Group {
            head: (*head).into(),
            links: all
                .iter()
                .filter(|asset| asset.kind == *kind)
                .map(|asset| Link {
                    path: chart_path(&asset.slug),
                    name: asset.name.clone(),
                    note: Some(format!("{} Sun, {}", asset.sign(0), asset.day())),
                    symbol: Some(asset.symbol.clone()),
                })
                .collect(),
        })
        .collect();
    Page {
        path: CHARTS.into(),
        title: "Birth charts of the markets, from Bitcoin to Nvidia".into(),
        description: "The birth charts and zodiac signs of coins, companies, indices and commodities: when each was born, under which Sun and Moon, and what the sky of that day says in plain words.".into(),
        h1: CHARTS_NAME.into(),
        lead: "Every market has a day it was born. Here is the sky of that day for each of them: coins, companies, indices and commodities.".into(),
        opens: Some("market".into()),
        button: Some("See the market’s weather today".into()),
        symbol: None,
        sky: Vec::new(),
        sections: vec![Section {
            head: "Why a market has a birth chart".into(),
            text: vec![
                "Astrologers have read the charts of cities, ships and companies for as long as those of people. A company’s is cast for the first trade in its shares, a coin’s for the start of its network.".into(),
                "It is symbolism, shown for interest and education. No trading advantage has been established for any of it.".into(),
            ],
        }],
        groups,
        faq: vec![
            Question {
                q: "What is the zodiac sign of Bitcoin?".into(),
                a: "Capricorn. Its first block is dated 3 January 2009.".into(),
            },
            Question {
                q: "Is this financial advice?".into(),
                a: "No. It is a symbolic reading, for entertainment and education.".into(),
            },
        ],
    }
}

/// Every page made to be found, by its path.
static PAGES: LazyLock<BTreeMap<String, Page>> = LazyLock::new(|| {
    let mut pages = BTreeMap::new();
    if let Ok(written) = WRITTEN.as_ref() {
        let names: BTreeMap<&str, &str> = written
            .iter()
            .map(|page| (page.path.as_str(), page.h1.as_str()))
            .collect();
        for page in written {
            let mut links: Vec<Link> = page
                .related
                .iter()
                .filter_map(|path| {
                    Some(Link {
                        path: path.clone(),
                        name: (*names.get(path.as_str())?).to_owned(),
                        note: None,
                        symbol: None,
                    })
                })
                .collect();
            links.push(Link {
                path: CHARTS.into(),
                name: CHARTS_NAME.into(),
                note: None,
                symbol: None,
            });
            pages.insert(
                page.path.clone(),
                Page {
                    path: page.path.clone(),
                    title: page.title.clone(),
                    description: page.description.clone(),
                    h1: page.h1.clone(),
                    lead: page.lead.clone(),
                    opens: Some(page.opens.clone()),
                    button: Some(page.button.clone()),
                    symbol: None,
                    sky: Vec::new(),
                    sections: page.sections.clone(),
                    groups: vec![Group {
                        head: "Also here".into(),
                        links,
                    }],
                    faq: page.faq.clone(),
                },
            );
        }
    }
    if let Ok(all) = assets() {
        pages.insert(CHARTS.into(), charts_page(&all));
        for asset in &all {
            if let Ok(page) = asset_page(asset, &all, Utc::now()) {
                pages.insert(page.path.clone(), page);
            }
        }
    }
    pages
});

/// The application's own screens a visitor may land on: their title and what
/// a search engine says of them.
const SCREENS: [(&str, &str, &str); 16] = [
    (
        "/",
        "Astradia: For Finance Bros and Astro Girls",
        "Explore your birth chart, live transits, tarot and synastry. Compare market signals and backtests, or use the Magician trading bot on desktop.",
    ),
    (
        "/markets",
        "Astradia for the markets: asset charts and backtests",
        "Compare Western astrology and Kabbalah readings for the same asset. Explore the market overview and historical backtests for free.",
    ),
    (
        "/today",
        "Your day, read from your own birth chart",
        "One sentence for your day from your own birth chart, with the reason it was chosen and your best hours. Free, and no account needed.",
    ),
    (
        "/personal",
        "Your birth chart, read in plain words",
        "See your birth chart and today’s planetary positions for free. Astradia Pro adds detailed readings of how today’s transits affect your chart.",
    ),
    (
        "/compare",
        "Compare two birth charts",
        "Two birth charts side by side: attraction, feelings, talk, staying power, growth and fire between you, every contact in plain words. Free, no account needed.",
    ),
    (
        "/tarot",
        "Tarot readings with four free spreads and eight more in Pro",
        "Try Three Cards, Four Elements and both Moon spreads for free. Astradia Pro adds eight more, including the Celtic Cross and Year Ahead. No charge per draw.",
    ),
    (
        "/birth-cards",
        "Your tarot birth cards",
        "The cards of the Major Arcana that belong to your date of birth, what each gives and asks, and the path they make. Free.",
    ),
    (
        "/kabbalah",
        "Your Kabbalah birth chart",
        "Your planets on the Tree of Life, the day and hour you were born in, and what the sky of today does on your tree. Free.",
    ),
    (
        "/chinese",
        "Your Chinese astrology: animal, Four Pillars, today",
        "Your animal by the true Lunar New Year, your Four Pillars by the solar terms, your Day Master, your five elements and your day. Free.",
    ),
    (
        "/medical",
        "Medical astrology with Astradia Pro",
        "Explore the traditional symbolism of the zodiac and the body with Astradia Pro. This reading is for reflection only.",
    ),
    (
        "/native-american",
        "Earth Astrology of Sun Bear and Wabun Wind",
        "Your birth animal, your clan, your spirit keeper and your path on the Medicine Wheel of Sun Bear and Wabun Wind, as set out in their published wheel. Free.",
    ),
    (
        "/oracle",
        "The Oracle: your wealth, career and love",
        "Three readings of your own birth chart: the signatures astrologers link to great wealth, the paths of work your chart points to, and how it leans in love. With Astradia Pro.",
    ),
    (
        "/astromap",
        "Your astrocartography map",
        "The lines where each planet was rising, setting, overhead or underfoot when you were born, on a map you can zoom to a street. Free.",
    ),
    (
        "/market",
        "The market’s weather, read from the sky",
        "What the sky’s standing indicators add up to for the markets today, with each of them shown. Free, for entertainment and education.",
    ),
    (
        "/backtest",
        "Backtests, with the misses shown",
        "How the readings would have done on past prices, shown plainly. No trading advantage has been established. Free.",
    ),
    (
        "/upgrade",
        "Astradia Pro and Markets",
        "What the two Astradia memberships open, and what they cost.",
    ),
];

// ── As HTML ─────────────────────────────────────────────────────────────────

/// Text as it may stand in HTML, inside an element or an attribute.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
/// JSON as it may stand inside a `script` element: nothing in it can end one.
fn embedded(value: &Value) -> String {
    value.to_string().replace('<', "\\u003c")
}

/// What goes into a page's head.
struct Head<'a> {
    path: &'a str,
    title: &'a str,
    description: &'a str,
    /// Whether a search engine may list it.
    listed: bool,
    /// What it is, in schema.org's words.
    data: Option<Value>,
}
fn head_html(head: &Head<'_>) -> String {
    let title = esc(&if head.title.contains("Astradia") {
        head.title.to_owned()
    } else {
        format!("{} · Astradia", head.title)
    });
    let (name, description) = (esc(head.title), esc(head.description));
    let address = esc(&format!("{SITE}{}", head.path));
    let mut out = format!(
        "<title>{title}</title>\
         <meta name=\"description\" content=\"{description}\">\
         <link rel=\"canonical\" href=\"{address}\">\
         <meta property=\"og:site_name\" content=\"Astradia\">\
         <meta property=\"og:type\" content=\"website\">\
         <meta property=\"og:url\" content=\"{address}\">\
         <meta property=\"og:title\" content=\"{name}\">\
         <meta property=\"og:description\" content=\"{description}\">\
         <meta property=\"og:image\" content=\"{SITE}/og.jpg\">\
         <meta property=\"og:image:width\" content=\"1200\">\
         <meta property=\"og:image:height\" content=\"630\">\
         <meta property=\"og:image:alt\" content=\"Astradia\">\
         <meta name=\"twitter:card\" content=\"summary_large_image\">"
    );
    if !head.listed {
        out.push_str("<meta name=\"robots\" content=\"noindex\">");
    }
    if let Some(data) = &head.data {
        let _ = write!(
            out,
            "<script type=\"application/ld+json\">{}</script>",
            embedded(data)
        );
    }
    out
}

/// What a page is, for a search engine: its questions with their answers, and
/// where it stands.
fn schema(page: &Page) -> Value {
    let questions: Vec<Value> = page
        .faq
        .iter()
        .map(|f| json!({"@type":"Question","name":f.q,"acceptedAnswer":{"@type":"Answer","text":f.a}}))
        .collect();
    let mut graph = vec![json!({"@type":"FAQPage","mainEntity":questions})];
    if page.path.starts_with("/birth-charts/") {
        graph.push(json!({"@type":"BreadcrumbList","itemListElement":[
            {"@type":"ListItem","position":1,"name":CHARTS_NAME,"item":format!("{SITE}{CHARTS}")},
            {"@type":"ListItem","position":2,"name":page.h1,"item":format!("{SITE}{}", page.path)},
        ]}));
    } else if page.path != CHARTS {
        let offer = if page.opens.as_deref() == Some("medical") {
            json!({"@type":"Offer","name":"Astradia Pro monthly",
                "price":format!("{:.2}", super::access::Plan::Pro.dollars()), "priceCurrency":"USD"})
        } else {
            json!({"@type":"Offer","price":"0","priceCurrency":"USD"})
        };
        graph.push(json!({"@type":"WebApplication","name":page.h1,"url":format!("{SITE}{}", page.path),
            "applicationCategory":"LifestyleApplication","operatingSystem":"Any","browserRequirements":"Requires JavaScript",
            "description":page.description,"offers":offer}));
    }
    json!({"@context":"https://schema.org","@graph":graph})
}

/// A page's text as plain HTML, until the application draws it.
fn body_html(page: &Page) -> String {
    let mut out = format!(
        "<main class=\"found\"><p><a href=\"/\">Astradia</a></p><h1>{}</h1><p>{}</p>",
        esc(&page.h1),
        esc(&page.lead)
    );
    if !page.sky.is_empty() {
        out.push_str("<h2>The sky of that day</h2><ul>");
        for at in &page.sky {
            let _ = write!(
                out,
                "<li><b>{} in {}</b>{}{}</li>",
                at.planet,
                esc(&at.sign),
                if at.text.is_empty() { "" } else { ". " },
                esc(&at.text)
            );
        }
        out.push_str("</ul>");
    }
    for section in &page.sections {
        let _ = write!(out, "<h2>{}</h2>", esc(&section.head));
        for text in &section.text {
            let _ = write!(out, "<p>{}</p>", esc(text));
        }
    }
    if !page.faq.is_empty() {
        out.push_str("<h2>Questions</h2>");
        for f in &page.faq {
            let _ = write!(out, "<h3>{}</h3><p>{}</p>", esc(&f.q), esc(&f.a));
        }
    }
    for group in &page.groups {
        let _ = write!(out, "<h2>{}</h2><ul>", esc(&group.head));
        for link in &group.links {
            let _ = write!(
                out,
                "<li><a href=\"{}\">{}</a>{}</li>",
                esc(&link.path),
                esc(&link.name),
                link.note
                    .as_ref()
                    .map(|note| format!(", {}", esc(note)))
                    .unwrap_or_default()
            );
        }
        out.push_str("</ul>");
    }
    out.push_str("</main>");
    out
}

/// The built page, cut where a path's own head and text go.
#[derive(Clone)]
pub(super) struct Template {
    before: String,
    between: String,
    after: String,
    /// What the built page itself has in those places.
    head: String,
    root: String,
}
impl Template {
    /// Cuts the built `index.html` at its marks. `None` for a page without
    /// them, which is then served as it is.
    pub(super) fn cut(html: &str) -> Option<Self> {
        let (before, rest) = html.split_once("<!--head-->")?;
        let (head, rest) = rest.split_once("<!--/head-->")?;
        let (between, rest) = rest.split_once("<!--root-->")?;
        let (root, after) = rest.split_once("<!--/root-->")?;
        Some(Self {
            before: before.to_owned(),
            between: between.to_owned(),
            after: after.to_owned(),
            head: head.to_owned(),
            root: root.to_owned(),
        })
    }
    fn fill(&self, head: &str, root: &str) -> String {
        [&self.before, head, &self.between, root, &self.after].concat()
    }
    /// The application at a path: with the path's own head, and its text if it
    /// is a page made to be found.
    fn at(&self, path: &str) -> String {
        if let Some(page) = PAGES.get(path) {
            let head = head_html(&Head {
                path,
                title: &page.title,
                description: &page.description,
                listed: true,
                data: Some(schema(page)),
            });
            let text = format!(
                "{}<script type=\"application/json\" id=\"page\">{}</script>",
                body_html(page),
                embedded(&json!(page))
            );
            return self.fill(&head, &text);
        }
        match SCREENS.iter().find(|screen| screen.0 == path) {
            Some((path, title, description)) => self.fill(
                &head_html(&Head {
                    path,
                    title,
                    description,
                    listed: true,
                    data: None,
                }),
                &self.root,
            ),
            None => self.fill(&self.head, &self.root),
        }
    }
    /// A member's link: the visitor's messenger shows who it is from. One that
    /// has ended is from nobody any more.
    fn with(&self, code: &str, nick: Option<&str>) -> String {
        let who = nick.map_or_else(|| "a friend".to_owned(), |nick| format!("@{nick}"));
        let title = format!("Compare your chart with {who}");
        self.fill(
            &head_html(&Head {
                path: &format!("/with/{code}"),
                title: &title,
                description: "Enter when and where you were born, and see how your two charts meet. No account needed, and neither of you sees the other’s birth details.",
                listed: false,
                data: None,
            }),
            &self.root,
        )
    }
}

fn html(status: StatusCode, body: String) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body,
    )
        .into_response()
}

/// Messengers can preview a dated question without a visitor's chart or answer.
pub(super) fn shared_challenge(date: &str, template: Option<&Template>, index: &str) -> Response {
    let Some(day) = super::challenge::challenge_date(date) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let body = match template {
        Some(template) => template.fill(
            &head_html(&Head {
                path: &format!("/challenge/v1/{date}"),
                title: &format!("Read Your Chart · {}", day.format("%-d %B %Y")),
                description: &format!(
                    "{} Play using your own birth chart.",
                    super::challenge::shared_question(day)
                ),
                listed: false,
                data: None,
            }),
            &template.root,
        ),
        None => index.to_owned(),
    };
    html(StatusCode::OK, body)
}

/// Everything made to be found, for the crawlers.
fn sitemap() -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    let screens = SCREENS.iter().map(|screen| screen.0);
    let more = ["/signals", "/privacy", "/terms"];
    for path in screens.chain(PAGES.keys().map(String::as_str)).chain(more) {
        let _ = writeln!(out, "  <url><loc>{SITE}{path}</loc></url>");
    }
    out.push_str("</urlset>\n");
    out
}

/// The application's paths served by this module: each with its own head.
/// `paths` are the application's other client routes, which keep the built
/// page's head unless they are among the screens above.
pub(super) fn routes(template: Template, paths: &[&str], platform: Platform) -> Router {
    let mut router = Router::new();
    let found = PAGES.keys().map(String::as_str);
    let mut seen = std::collections::BTreeSet::new();
    for path in paths.iter().copied().chain(["/compare"]).chain(found) {
        if !seen.insert(path.to_owned()) {
            continue;
        }
        let template = template.clone();
        // A path with a parameter has no head of its own.
        let own = path.to_owned();
        router = router.route(
            path,
            get(move || {
                let page = template.at(&own);
                async move { html(StatusCode::OK, page) }
            }),
        );
    }
    let with = Router::new()
        .route(
            "/with/{code}",
            get(
                move |State(s): State<Platform>, Path(code): Path<String>| async move {
                    // A link that has ended still opens the application, which
                    // says so.
                    match compare::owner(&s, &code).await {
                        Ok(Some((_, nick))) => {
                            html(StatusCode::OK, template.with(&code, Some(&nick)))
                        }
                        _ => html(StatusCode::OK, template.with(&esc(&code), None)),
                    }
                },
            ),
        )
        .with_state(platform);
    router
        .route(
            "/sitemap.xml",
            get(|| async { ([(header::CONTENT_TYPE, "application/xml")], sitemap()) }),
        )
        .merge(with)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    path: String,
}
/// A page's text for the application, when it goes to one by itself.
pub fn router() -> Router<Platform> {
    Router::new().route(
        "/api/pages",
        get(
            |crate::security::strict::Query(asked): crate::security::strict::Query<Asked>| async move {
                match PAGES.get(asked.path.trim_end_matches('/')) {
                    Some(page) => Ok(Json(json!({"success": true, "page": page}))),
                    None => Err(Error::NotFound),
                }
            },
        ),
    )
}

#[cfg(test)]
mod tests;
