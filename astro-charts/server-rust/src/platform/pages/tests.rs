use super::*;
use std::collections::BTreeSet;

const BUILT: &str = "<!doctype html><head><!--head--><title>Built</title><!--/head--><style></style></head><body><div id=\"root\"><!--root--><i>boot</i><!--/root--></div><script src=\"/a.js\"></script></body>";

fn template() -> Template {
    Template::cut(BUILT).unwrap()
}
/// Everything a page says, in one text.
fn words(page: &Page) -> String {
    serde_json::to_string(page).unwrap()
}

#[test]
fn every_page_has_its_own_title_description_and_text() {
    assert_eq!(WRITTEN.as_ref().unwrap().len(), 12);
    assert_eq!(PAGES.len(), 12 + 1 + 60);
    let (mut titles, mut descriptions) = (BTreeSet::new(), BTreeSet::new());
    for (path, page) in PAGES.iter() {
        assert_eq!(path, &page.path);
        assert!(titles.insert(page.title.clone()), "twice: {}", page.title);
        assert!(
            descriptions.insert(page.description.clone()),
            "twice: {path}"
        );
        // What a search engine shows before it cuts.
        assert!(page.title.chars().count() <= 66, "{path}: {}", page.title);
        let length = page.description.chars().count();
        assert!((90..=230).contains(&length), "{path}: {length}");
        assert!(page.faq.len() >= 2 && !page.sections.is_empty(), "{path}");
        for text in page
            .sections
            .iter()
            .flat_map(|s| s.text.iter().chain([&s.head]))
            .chain(page.faq.iter().flat_map(|f| [&f.q, &f.a]))
            .chain(page.sky.iter().map(|s| &s.text))
            .chain([&page.title, &page.description, &page.h1, &page.lead])
        {
            assert!(
                !text.contains(['!', ';', '—', '–', '\'', '"']),
                "{path}: {text}"
            );
            assert!(
                !text.contains("  ") && !text.contains(".."),
                "{path}: {text}"
            );
        }
        // Every link goes to a page there is.
        for link in page.groups.iter().flat_map(|g| &g.links) {
            assert!(PAGES.contains_key(&link.path), "{path} -> {}", link.path);
            assert_ne!(&link.path, path);
        }
    }
    for (path, title, description) in SCREENS {
        assert!(titles.insert(title.to_owned()), "twice: {title}");
        assert!(descriptions.insert(description.to_owned()), "twice: {path}");
        assert!(
            title.chars().count() <= 66 && description.chars().count() <= 200,
            "{path}"
        );
    }
}

#[test]
fn a_return_is_the_next_one() {
    let at = |text: &str| charts::date(text).unwrap();
    let (born, now) = (at("1999-01-22T12:00:00Z"), at("2026-12-01T12:00:00Z"));
    assert_eq!(next_return(born, 29.457, now), 2028);
    assert_eq!(next_return(born, 11.862, now), 2034);
    assert_eq!(next_return(at("2026-11-19T12:00:00Z"), 11.862, now), 2038);
    assert_eq!(next_return(at("1892-06-23T12:00:00Z"), 29.457, now), 2039);
}

#[test]
fn a_path_gets_its_own_head_and_a_found_page_its_text() {
    let template = template();
    let page = template.at("/birth-chart-calculator");
    assert!(
        page.contains("<title>Free birth chart calculator, read in plain words · Astradia</title>")
    );
    assert!(
        page.contains(
            "<link rel=\"canonical\" href=\"https://astradia.xyz/birth-chart-calculator\">"
        )
    );
    assert!(page.contains("<h1>Birth chart calculator</h1>") && page.contains("id=\"page\""));
    assert!(page.contains("application/ld+json") && page.contains("FAQPage"));
    assert!(!page.contains("Built") && !page.contains("<i>boot</i>") && page.contains("/a.js"));
    let screen = template.at("/today");
    assert!(
        screen.contains("Your day, read from your own birth chart")
            && screen.contains("<i>boot</i>")
    );
    assert!(!screen.contains("id=\"page\""));
    // Any other path is the built page as it is.
    assert_eq!(
        template.at("/wellbeing"),
        BUILT
            .replace("<!--head-->", "")
            .replace("<!--/head-->", "")
            .replace("<!--root-->", "")
            .replace("<!--/root-->", "")
    );
    assert!(Template::cut("<!doctype html><title>local</title>").is_none());
}

#[test]
fn a_members_link_shows_who_it_is_from_and_is_not_listed() {
    let page = template().with("0123456789", Some("ana\"><script>"));
    assert!(page.contains("Compare your chart with @ana&quot;&gt;&lt;script&gt;"));
    assert!(page.contains("<meta name=\"robots\" content=\"noindex\">"));
    assert!(!page.contains("<script>") && page.contains("<i>boot</i>"));
    let ended = template().with("0123456789", None);
    assert!(ended.contains("Compare your chart with a friend"));
}

#[test]
fn nothing_in_a_pages_text_can_end_the_script_it_is_in() {
    let text = embedded(&json!({"a": "</script><script>alert(1)</script>"}));
    assert!(!text.contains('<'));
    let back: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(back["a"], "</script><script>alert(1)</script>");
}

#[test]
fn the_sitemap_lists_every_page_once() {
    let map = sitemap();
    let listed: Vec<&str> = map
        .split("<loc>")
        .skip(1)
        .filter_map(|rest| rest.split("</loc>").next())
        .collect();
    let unique: BTreeSet<&str> = listed.iter().copied().collect();
    assert_eq!(unique.len(), listed.len());
    assert_eq!(listed.len(), PAGES.len() + SCREENS.len() + 3);
    assert!(unique.contains("https://astradia.xyz/birth-charts/nvidia"));
    assert!(!map.contains("/with/") && !map.contains("/dashboard"));
    // Every screen it lists is one the application answers.
    for (path, ..) in SCREENS {
        assert!(
            path == "/compare" || super::super::hosting::CLIENT.contains(&path),
            "{path}"
        );
    }
}

#[test]
fn search_pages_distinguish_free_readings_from_pro() {
    let medical = &PAGES["/medical-astrology-chart"];
    assert!(medical.description.contains("Astradia Pro"));
    assert!(medical.button.as_ref().unwrap().contains("Pro"));
    assert_eq!(
        schema(medical)["@graph"][1]["offers"]["price"],
        format!("{:.2}", crate::platform::access::Plan::Pro.dollars())
    );
    let tarot = &PAGES["/tarot-spreads-online"];
    assert!(tarot.title.contains("four free"));
    assert!(tarot.description.contains("eight more"));
    assert_eq!(schema(tarot)["@graph"][1]["offers"]["price"], "0");
    for path in ["/birth-chart-calculator", "/daily-horoscope-by-birth-chart"] {
        assert!(words(&PAGES[path]).contains("Pro adds detailed transit interpretations"));
    }
}
