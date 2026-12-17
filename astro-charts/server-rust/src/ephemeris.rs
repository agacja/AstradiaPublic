//! Private astronomical client. Swiss runs in a separate public-source service;
//! this binary does not link Swiss or the AGPL Rust wrappers.
//! MIT Astronomy Engine C calls are serialized behind a local lock.
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, NaiveTime, Utc};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
};
#[path = "../../ephemeris-service/src/protocol.rs"]
mod protocol;
pub use protocol::Position;
use protocol::{Request as EphemerisRequest, Response as EphemerisResponse};

pub const PLANETS: [&str; 10] = [
    "Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto",
];
pub const SIGNS: [&str; 12] = [
    "Aries",
    "Taurus",
    "Gemini",
    "Cancer",
    "Leo",
    "Virgo",
    "Libra",
    "Scorpio",
    "Sagittarius",
    "Capricorn",
    "Aquarius",
    "Pisces",
];
const SYMBOLS: [&str; 10] = ["☉", "☽", "☿", "♀", "♂", "♃", "♄", "♅", "♆", "♇"];
const SIGN_SYMBOLS: [&str; 12] = [
    "♈", "♉", "♊", "♋", "♌", "♍", "♎", "♏", "♐", "♑", "♒", "♓",
];
static CLIENT: OnceLock<std::result::Result<Remote, String>> = OnceLock::new();
static ASTRONOMY_LOCK: Mutex<()> = Mutex::new(());
/// Requests sent to the astronomy service since the process started.
static REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// How many requests this process has sent to the astronomy service. Tests use
/// it to hold the scorer to its request budget.
pub fn request_count() -> u64 {
    REQUESTS.load(std::sync::atomic::Ordering::Relaxed)
}
type EclipseCache = Mutex<BTreeMap<(i64, u64), Vec<Eclipse>>>;
static ECLIPSE_CACHE: OnceLock<EclipseCache> = OnceLock::new();
struct Remote {
    http: reqwest::blocking::Client,
    url: reqwest::Url,
    secret: SecretString,
    cache: Mutex<BTreeMap<String, EphemerisResponse>>,
    /// Lookups in progress. Threads that need the same moment and place wait
    /// for one request instead of each sending their own.
    flights: crate::flight::Blocking<String, std::result::Result<EphemerisResponse, String>>,
}
fn connect(url: &str, secret: SecretString, allow_loopback: bool) -> Result<Remote> {
    let url = crate::security::backend_url(url, allow_loopback)?;
    anyhow::ensure!(
        secret.expose_secret().len() >= 32,
        "ephemeris credential too short"
    );
    let http = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    Ok(Remote {
        http,
        url,
        secret,
        cache: Mutex::new(BTreeMap::new()),
        flights: crate::flight::Blocking::new(),
    })
}
/// Called on a blocking thread before requests start; no process-environment
/// mutation or credential inheritance into the generic ephemeris process.
pub fn configure(url: String, secret: SecretString) -> Result<()> {
    let client = connect(&url, secret, true)?;
    CLIENT
        .set(Ok(client))
        .map_err(|_| anyhow::anyhow!("ephemeris already initialized"))
}
fn remote() -> Result<&'static Remote> {
    CLIENT
        .get_or_init(|| {
            let create = || -> Result<Remote> {
                connect(
                    &std::env::var("EPHEMERIS_SERVICE_URL")?,
                    std::env::var("EPHEMERIS_SERVICE_SECRET")?.into(),
                    std::env::var("EPHEMERIS_ALLOW_LOOPBACK").as_deref() == Ok("true"),
                )
            };
            create().map_err(|_| "ephemeris configuration unavailable".into())
        })
        .as_ref()
        .map_err(|e| anyhow::anyhow!(e.clone()))
}
pub fn init() -> Result<()> {
    remote().map(|_| ())
}
/// A share of the astronomy service's requests, refilled over time (a token
/// bucket): at most `burst` at once and `per_minute` a minute after that, so
/// in any one minute at most `burst + per_minute`.
pub struct Allowance {
    burst: f64,
    per_minute: f64,
    /// Requests that may still be sent, and when that was last worked out.
    left: Mutex<Option<(f64, std::time::Instant)>>,
}
impl Allowance {
    pub const fn new(burst: f64, per_minute: f64) -> Self {
        Self {
            burst,
            per_minute,
            left: Mutex::new(None),
        }
    }
    /// Takes one request from the allowance at `now`, if one is left.
    fn take(&self, now: std::time::Instant) -> bool {
        let mut left = self.left.lock().unwrap_or_else(|e| e.into_inner());
        let (mut tokens, then) = left.unwrap_or((self.burst, now));
        let refill = now.saturating_duration_since(then).as_secs_f64() * self.per_minute / 60.;
        tokens = (tokens + refill).min(self.burst);
        let allowed = tokens >= 1.;
        if allowed {
            tokens -= 1.;
        }
        *left = Some((tokens, now));
        allowed
    }
    /// What is left, as last worked out.
    #[cfg(test)]
    fn left(&self) -> f64 {
        let left = self.left.lock().unwrap_or_else(|e| e.into_inner());
        left.map_or(self.burst, |(tokens, _)| tokens)
    }
}
/// The astronomy service answers at most 6,000 requests a minute for every
/// caller together, and a trading decision that finds them spent fails.
/// A page's forecast asks for hundreds of new moments, so pages' forecasts
/// may send at most 3,000 in any minute: the other half stays for decisions,
/// readings and the worker's exit plans, which never spend this allowance. A
/// forecast past it fails without sending anything; one within it is not
/// slowed down. Pages' forecasts share their moments on a fixed grid, so
/// even a week-long one costs well under the burst.
static FORECASTS: Allowance = Allowance::new(1_500., 1_500.);
/// What is left of the pages' forecast allowance.
#[cfg(test)]
pub(crate) fn forecasts_left() -> f64 {
    FORECASTS.left()
}
thread_local! {
    /// The allowance this thread's astronomy requests are taken from, while
    /// it runs work for one (see [`spending`]).
    static SPENDING: std::cell::Cell<Option<&'static Allowance>> = const { std::cell::Cell::new(None) };
}
/// Runs `work` on this thread with every astronomy request it sends taken
/// from `allowance`. A moment already known costs nothing. For blocking work,
/// whose requests are sent from the thread that runs it.
pub fn spending<T>(allowance: &'static Allowance, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<&'static Allowance>);
    impl Drop for Restore {
        fn drop(&mut self) {
            SPENDING.set(self.0);
        }
    }
    let _restore = Restore(SPENDING.replace(Some(allowance)));
    work()
}
/// [`spending`] the allowance of pages' forecasts.
pub fn forecasting<T>(work: impl FnOnce() -> T) -> T {
    spending(&FORECASTS, work)
}
/// A birth chart is drawn for anyone who asks, signed in or not, and each new
/// one is a request to the astronomy service. All of them together may send
/// at most 900 in any minute. So that route cannot be used, from however many
/// networks or accounts, to spend the requests a trading decision needs.
static OPEN_CHARTS: Allowance = Allowance::new(300., 600.);
/// [`spending`] the allowance of the birth chart anyone may ask for.
pub fn charting<T>(work: impl FnOnce() -> T) -> T {
    spending(&OPEN_CHARTS, work)
}
/// Takes a request about to be sent from the allowance this thread spends,
/// if it spends one. It is taken before joining a request already in flight,
/// so a refusal is never handed to another caller waiting for the same one.
fn charge() -> Result<()> {
    if let Some(allowance) = SPENDING.get() {
        anyhow::ensure!(
            allowance.take(std::time::Instant::now()),
            "astronomy allowance spent"
        );
    }
    Ok(())
}
fn fetch(at: DateTime<Utc>, coordinates: Option<(f64, f64)>) -> Result<EphemerisResponse> {
    let client = remote()?;
    let key = format!("{}:{coordinates:?}", at.timestamp_millis());
    if let Some(v) = client
        .cache
        .lock()
        .map_err(|_| anyhow::anyhow!("ephemeris cache unavailable"))?
        .get(&key)
    {
        return Ok(v.clone());
    }
    charge()?;
    client
        .flights
        .run(key.clone(), || {
            let response = request(client, at, coordinates).map_err(|e| e.to_string())?;
            let mut cache = client
                .cache
                .lock()
                .map_err(|_| "ephemeris cache unavailable".to_owned())?;
            if cache.len() >= 4096 {
                cache.clear();
            }
            cache.insert(key, response.clone());
            Ok(response)
        })
        .map_err(|e| anyhow::anyhow!(e))
}
/// The sky at one moment, asked for without touching the moment cache: the
/// caller keeps the answer itself. Two callers that want the same moment at
/// once share one request.
pub(crate) fn snapshot(at: DateTime<Utc>) -> Result<([Position; 10], f64)> {
    let client = remote()?;
    charge()?;
    let response = client
        .flights
        .run(format!("grid:{}", at.timestamp_millis()), || {
            request(client, at, None).map_err(|e| e.to_string())
        })
        .map_err(|e| anyhow::anyhow!(e))?;
    Ok((response.planets, norm(response.true_node)))
}
fn request(
    client: &Remote,
    at: DateTime<Utc>,
    coordinates: Option<(f64, f64)>,
) -> Result<EphemerisResponse> {
    REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let request = EphemerisRequest {
        timestamp_ms: at.timestamp_millis(),
        latitude: coordinates.map(|c| c.0),
        longitude: coordinates.map(|c| c.1),
    };
    let url = client
        .url
        .join("/v1/ephemeris")
        .context("invalid ephemeris endpoint")?;
    let response = client
        .http
        .post(url)
        .header("x-ephemeris-secret", client.secret.expose_secret())
        .json(&request)
        .send()
        .map_err(|_| anyhow::anyhow!("ephemeris service unavailable"))?;
    if !response.status().is_success() {
        bail!("ephemeris calculation rejected")
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    response
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| anyhow::anyhow!("ephemeris response unavailable"))?;
    if bytes.len() > 65536 {
        bail!("ephemeris response too large")
    }
    let response: EphemerisResponse = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("invalid ephemeris response"))?;
    if response.planets.iter().any(|p| {
        ![
            p.longitude,
            p.latitude,
            p.speed_longitude,
            p.speed_latitude,
            p.declination,
            p.declination_speed,
        ]
        .iter()
        .all(|n| n.is_finite())
    }) || !response.true_node.is_finite()
        || response
            .chiron
            .is_some_and(|c| !c.longitude.is_finite() || !c.speed_longitude.is_finite())
    {
        bail!("non-finite ephemeris response")
    }
    Ok(response)
}
pub fn norm(n: f64) -> f64 {
    // `rem_euclid` rounds a tiny negative angle up to exactly 360.0, which is
    // not a longitude and would index past the twelfth sign.
    let wrapped = n.rem_euclid(360.);
    if wrapped >= 360. { 0. } else { wrapped }
}
pub fn wrap(n: f64) -> f64 {
    (n + 180.).rem_euclid(360.) - 180.
}
pub fn round(n: f64) -> f64 {
    (n + 0.5).floor()
} // ECMAScript Math.round, including negative ties.
pub fn jd(at: DateTime<Utc>) -> f64 {
    at.timestamp_millis() as f64 / 86_400_000. + 2_440_587.5
}
pub fn sign(lon: f64) -> &'static str {
    SIGNS[(norm(lon) / 30.) as usize]
}
pub fn position(at: DateTime<Utc>, index: usize) -> Result<Position> {
    fetch(at, None)?
        .planets
        .get(index)
        .copied()
        .context("unknown planet")
}
pub fn declination(at: DateTime<Utc>, index: usize) -> Result<(f64, f64)> {
    let p = position(at, index)?;
    Ok((p.declination, p.declination_speed))
}
/// Chiron at a moment, when the astronomy service has its asteroid file:
/// the same cached request as the planets.
pub fn chiron(at: DateTime<Utc>) -> Result<Option<Position>> {
    Ok(fetch(at, None)?.chiron.map(|mut c| {
        c.longitude = norm(c.longitude);
        c
    }))
}
pub fn true_node(at: DateTime<Utc>) -> Result<f64> {
    Ok(norm(fetch(at, None)?.true_node))
}
pub fn sky(at: DateTime<Utc>) -> Result<BTreeMap<String, f64>> {
    let positions = fetch(at, None)?.planets;
    PLANETS
        .iter()
        .enumerate()
        .map(|(i, n)| Ok((n.to_string(), norm(positions[i].longitude))))
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Planet {
    pub name: String,
    pub symbol: String,
    pub longitude: f64,
    pub sign: String,
    pub sign_symbol: String,
    pub degree: f64,
    pub minute: f64,
    pub house: usize,
    pub retrograde: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Aspect {
    pub planet1: String,
    pub planet2: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub angle: f64,
    pub orb: f64,
    pub symbol: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    #[serde(flatten)]
    pub planets: BTreeMap<String, Planet>,
    pub ascendant: f64,
    pub midheaven: f64,
    pub house_cusps: Vec<f64>,
    pub aspects: Vec<Aspect>,
    pub houses: Vec<Value>,
    pub birth_latitude: f64,
    pub birth_longitude: f64,
    /// The Moon's true north node at birth. Known only for a chart built here,
    /// never stored or sent anywhere.
    #[serde(skip)]
    pub true_node: Option<f64>,
}
impl Chart {
    pub fn validate(&self) -> Result<()> {
        if self.house_cusps.len() != 12
            || self
                .house_cusps
                .iter()
                .any(|v| !v.is_finite() || !(0.0..360.0).contains(v))
            || !self.ascendant.is_finite()
            || !self.midheaven.is_finite()
            || self.aspects.len() > 200
        {
            bail!("invalid natal chart")
        }
        for name in PLANETS {
            let p = self.planet(name).context("missing natal planet")?;
            if p.name != name
                || !p.longitude.is_finite()
                || !(0.0..360.0).contains(&p.longitude)
                || !SIGNS.contains(&p.sign.as_str())
                || !(1..=12).contains(&p.house)
            {
                bail!("invalid natal planet")
            }
        }
        if self.aspects.iter().any(|a| {
            !a.orb.is_finite()
                || a.orb < 0.
                || a.orb > 30.
                || !a.angle.is_finite()
                || !PLANETS.contains(&a.planet1.as_str())
                || !PLANETS.contains(&a.planet2.as_str())
        }) {
            bail!("invalid natal aspect")
        }
        Ok(())
    }

    pub fn planet(&self, name: &str) -> Option<&Planet> {
        self.planets.get(&name.to_lowercase())
    }
    pub fn longitude(&self, name: &str) -> f64 {
        match name {
            "Ascendant" => self.ascendant,
            "Midheaven" => self.midheaven,
            _ => self.planet(name).map(|p| p.longitude).unwrap_or(0.),
        }
    }
    pub fn house(&self, lon: f64) -> usize {
        house(lon, &self.house_cusps)
    }
}
pub fn house(lon: f64, cusps: &[f64]) -> usize {
    if cusps.len() != 12 {
        return 1;
    }
    for i in 0..12 {
        if norm(lon - cusps[i]) < norm(cusps[(i + 1) % 12] - cusps[i]) {
            return i + 1;
        }
    }
    1
}
pub fn chart(at: DateTime<Utc>, latitude: f64, longitude: f64) -> Result<Chart> {
    init()?;
    if !latitude.is_finite()
        || !longitude.is_finite()
        || latitude.abs() > 90.
        || longitude.abs() > 180.
    {
        bail!("invalid birth coordinates")
    }
    let located = fetch(at, Some((latitude, longitude)))?;
    let true_node = Some(norm(located.true_node));
    let cusps = located
        .house_cusps
        .unwrap_or_else(|| porphyry(at, latitude, longitude));
    if cusps.len() != 12 || cusps.iter().any(|v| !v.is_finite()) {
        bail!("invalid house cusps")
    }
    let mut planets = BTreeMap::new();
    for (i, name) in PLANETS.iter().enumerate() {
        let p = position(at, i)?;
        let lon = norm(p.longitude);
        let s = (lon / 30.) as usize;
        let deg = (lon % 30.).floor();
        planets.insert(
            name.to_lowercase(),
            Planet {
                name: name.to_string(),
                symbol: SYMBOLS[i].into(),
                longitude: lon,
                sign: SIGNS[s].into(),
                sign_symbol: SIGN_SYMBOLS[s].into(),
                degree: deg,
                minute: ((lon % 30. - deg) * 60.).floor(),
                house: house(lon, &cusps),
                retrograde: i > 1 && p.speed_longitude < 0.,
            },
        );
    }
    let mut aspects = Vec::new();
    for (i, p1) in PLANETS.iter().enumerate() {
        for p2 in PLANETS.iter().skip(i + 1) {
            let d =
                wrap(planets[&p1.to_lowercase()].longitude - planets[&p2.to_lowercase()].longitude)
                    .abs();
            for (kind, angle, max, symbol) in [
                ("Conjunction", 0., 8., "☌"),
                ("Sextile", 60., 6., "⚹"),
                ("Square", 90., 8., "□"),
                ("Trine", 120., 8., "△"),
                ("Opposition", 180., 8., "☍"),
            ] {
                let orb = (d - angle).abs();
                if orb <= max {
                    aspects.push(Aspect {
                        planet1: p1.to_string(),
                        planet2: p2.to_string(),
                        kind: kind.into(),
                        angle,
                        orb,
                        symbol: symbol.into(),
                    });
                }
            }
        }
    }
    let houses=cusps.iter().enumerate().map(|(i,c)|{let si=(norm(*c)/30.)as usize;json!({"number":i+1,"sign":SIGNS[si],"signSymbol":SIGN_SYMBOLS[si],"degree":(c%30.).floor(),"cusp":c,"planets":PLANETS.iter().filter_map(|n|planets.get(&n.to_lowercase())).filter(|p|p.house==i+1).collect::<Vec<_>>()})}).collect();
    Ok(Chart {
        ascendant: cusps[0],
        midheaven: cusps[9],
        house_cusps: cusps,
        aspects,
        planets,
        houses,
        birth_latitude: latitude,
        birth_longitude: longitude,
        true_node,
    })
}
fn porphyry(at: DateTime<Utc>, lat: f64, lon: f64) -> Vec<f64> {
    let j = jd(at);
    let t = (j - 2451545.) / 36525.;
    let lst = norm(
        280.46061837 + 360.98564736629 * (j - 2451545.) + 0.000387933 * t * t
            - t * t * t / 38710000.
            + lon,
    )
    .to_radians();
    let ob = 23.4393_f64.to_radians();
    let asc = norm(
        lst.cos()
            .atan2(-(lst.sin() * ob.cos() + lat.to_radians().tan() * ob.sin()))
            .to_degrees(),
    );
    let mc = norm(lst.sin().atan2(lst.cos() * ob.cos()).to_degrees());
    let mut c = vec![0.; 12];
    c[0] = asc;
    c[3] = norm(mc + 180.);
    c[6] = norm(asc + 180.);
    c[9] = mc;
    for i in [0, 3, 6, 9] {
        let a = norm(c[(i + 3) % 12] - c[i]);
        c[i + 1] = norm(c[i] + a / 3.);
        c[i + 2] = norm(c[i] + 2. * a / 3.);
    }
    c
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Eclipse {
    pub date: DateTime<Utc>,
    #[serde(rename = "type")]
    pub kind: String,
    pub sign: String,
    pub is_total: bool,
    pub degree: f64,
}
const DAY_MS: i64 = 86_400_000;
/// The lunar eclipses, then the solar ones, each kind in order, from `days`
/// before the start of `at`'s UTC day up to and including the first eclipse
/// of each kind after `at`.
///
/// The search runs once per UTC day and every moment of the day takes its
/// part of that day's list: each kind up to its first eclipse after the
/// moment. A search of the moment's own, from `days` before the moment, found
/// the same eclipses near the moment, bit for bit; the day's list can only
/// differ at its far end, `days` back, where it may hold one eclipse more
/// (see the tests). Every reader takes the eclipse nearest to `at`, or the
/// latest one before it, so none reads that end.
pub fn eclipses(at: DateTime<Utc>, days: f64) -> Result<Vec<Eclipse>> {
    #[cfg(test)]
    if tests::PER_MOMENT.get() {
        return search(&astronomy()?, at, days, at);
    }
    let day = at.timestamp_millis().div_euclid(DAY_MS) * DAY_MS;
    let all = day_eclipses(day, days)?;
    let mut out = Vec::with_capacity(all.len());
    for kind in ["LUNAR", "SOLAR"] {
        for e in all.iter().filter(|e| e.kind == kind) {
            out.push(e.clone());
            if e.date > at {
                break;
            }
        }
    }
    Ok(out)
}
/// The eclipses of the UTC day that starts at `day` (milliseconds): from
/// `days` before it to the first of each kind after the day's last moment.
fn day_eclipses(day: i64, days: f64) -> Result<Vec<Eclipse>> {
    let cache = ECLIPSE_CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    let key = (day, days.to_bits());
    let cached = || -> Result<Option<Vec<Eclipse>>> {
        Ok(cache
            .lock()
            .map_err(|_| anyhow::anyhow!("eclipse cache unavailable"))?
            .get(&key)
            .cloned())
    };
    if let Some(found) = cached()? {
        return Ok(found);
    }
    // A day is searched once: callers that missed it together wait for the
    // lock, and then find it searched.
    let held = astronomy()?;
    if let Some(found) = cached()? {
        return Ok(found);
    }
    let start = DateTime::from_timestamp_millis(day).context("day outside timestamp range")?;
    let last =
        DateTime::from_timestamp_millis(day + DAY_MS - 1).context("day outside timestamp range")?;
    let out = search(&held, start, days, last)?;
    let mut cache = cache
        .lock()
        .map_err(|_| anyhow::anyhow!("eclipse cache unavailable"))?;
    if cache.len() >= 4096 {
        cache.clear();
    }
    cache.insert(key, out.clone());
    Ok(out)
}
/// The lock every call into the Astronomy Engine C library is made under.
fn astronomy() -> Result<std::sync::MutexGuard<'static, ()>> {
    ASTRONOMY_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("astronomy cache poisoned"))
}
/// The lunar eclipses, then the solar ones, from `days` before `from` until
/// the first of each kind after `until`. `_held` is [`astronomy`]'s guard:
/// the search runs only while the lock is held.
fn search(
    _held: &std::sync::MutexGuard<'static, ()>,
    from: DateTime<Utc>,
    days: f64,
    until: DateTime<Utc>,
) -> Result<Vec<Eclipse>> {
    let mut out = vec![];
    // SAFETY: all Astronomy Engine C entry points are serialized; value structs
    // originate from the same library, and every returned status is checked.
    unsafe {
        use astronomy_engine_bindings::*;
        let start = Astronomy_TimeFromDays(jd(from) - 2451545. - days);
        let mut lunar = Astronomy_SearchLunarEclipse(start);
        for _ in 0..16 {
            if lunar.status != 0 {
                bail!("lunar eclipse calculation failed")
            };
            out.push(eclipse(lunar.peak, true, lunar.kind as i32)?);
            if out.last().is_some_and(|e| e.date > until) {
                break;
            }
            lunar = Astronomy_NextLunarEclipse(lunar.peak);
        }
        let mut solar = Astronomy_SearchGlobalSolarEclipse(start);
        for _ in 0..16 {
            if solar.status != 0 {
                bail!("solar eclipse calculation failed")
            };
            out.push(eclipse(solar.peak, false, solar.kind as i32)?);
            if out.last().is_some_and(|e| e.date > until) {
                break;
            }
            solar = Astronomy_NextGlobalSolarEclipse(solar.peak);
        }
    }
    Ok(out)
}
/// One eclipse: its peak, its kind, and the sign and
/// degree of the Moon (lunar) or the Sun (solar) at the peak.
///
/// # Safety
///
/// The caller must hold `ASTRONOMY_LOCK` for the whole call: the Astronomy
/// Engine C library keeps global state (its own source marks a global cache
/// as not thread-safe), so no two of its calls may run at once. `time` must
/// be the `peak` of an eclipse search result whose `status` the caller has
/// checked to be success, so that it is a time value the library produced.
unsafe fn eclipse(
    time: astronomy_engine_bindings::astro_time_t,
    lunar: bool,
    kind: i32,
) -> Result<Eclipse> {
    use astronomy_engine_bindings::*;
    // SAFETY: caller holds ASTRONOMY_LOCK; time is a successful eclipse result.
    let ec = unsafe {
        if lunar {
            Astronomy_Ecliptic(Astronomy_GeoMoon(time))
        } else {
            Astronomy_SunPosition(time)
        }
    };
    if ec.status != 0 {
        bail!("eclipse longitude calculation failed")
    }
    let degree = norm(ec.elon);
    let ms = ((time.ut + 10957.5) * 86400000.).trunc() as i64;
    Ok(Eclipse {
        date: DateTime::from_timestamp_millis(ms).context("eclipse outside timestamp range")?,
        kind: if lunar { "LUNAR" } else { "SOLAR" }.into(),
        sign: sign(degree).into(),
        is_total: kind == 4,
        degree,
    })
}
/// The first moment at or after `after` when the Moon stands `angle` degrees
/// ahead of the Sun (0 is new, 180 full), and the Moon's longitude then.
pub fn moon_phase(after: DateTime<Utc>, angle: f64) -> Result<(DateTime<Utc>, f64)> {
    let _held = astronomy()?;
    // SAFETY: all Astronomy Engine C entry points are serialized by the lock
    // held here, the time given to the search is made by the same library, and
    // the search's own time is used only once its status is success.
    let (ut, sun) = unsafe {
        use astronomy_engine_bindings::*;
        let start = Astronomy_TimeFromDays(jd(after) - 2451545.);
        // A phase comes round within 30 days.
        let found = Astronomy_SearchMoonPhase(angle, start, 40.);
        if found.status != 0 {
            bail!("moon phase calculation failed")
        }
        let sun = Astronomy_SunPosition(found.time);
        if sun.status != 0 {
            bail!("sun position calculation failed")
        }
        (found.time.ut, sun.elon)
    };
    let ms = ((ut + 10957.5) * 86400000.).trunc() as i64;
    let at = DateTime::from_timestamp_millis(ms).context("phase outside timestamp range")?;
    Ok((at, norm(sun + angle)))
}
/// 12:00:00 UTC on the day of `at`.
pub fn noon(at: DateTime<Utc>) -> DateTime<Utc> {
    const NOON: NaiveTime = match NaiveTime::from_hms_opt(12, 0, 0) {
        Some(noon) => noon,
        None => panic!("12:00:00 is a time of day"),
    };
    at.date_naive().and_time(NOON).and_utc()
}
pub fn utc_day(at: DateTime<Utc>) -> String {
    format!("{:04}-{:02}-{:02}", at.year(), at.month(), at.day())
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// Makes `eclipses` search from each moment, as it did before the
        /// search was made once per day, on this thread only.
        pub(super) static PER_MOMENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    fn per_moment<T>(work: impl FnOnce() -> T) -> T {
        PER_MOMENT.set(true);
        let out = work();
        PER_MOMENT.set(false);
        out
    }
    fn utc(raw: &str) -> DateTime<Utc> {
        raw.parse().unwrap()
    }
    /// What the readers of the list take from it: the eclipse nearest to
    /// `at`, the latest one before it and the latest solar one before it. In
    /// JSON, which writes every float so that it reads back to the same bits.
    fn read(list: &[Eclipse], at: DateTime<Utc>) -> String {
        let nearest = list
            .iter()
            .min_by_key(|e| (at - e.date).num_milliseconds().unsigned_abs());
        let latest = list.iter().filter(|e| e.date <= at).max_by_key(|e| e.date);
        let solar = list
            .iter()
            .filter(|e| e.kind == "SOLAR" && e.date <= at)
            .max_by_key(|e| e.date);
        serde_json::to_string(&(nearest, latest, solar)).unwrap()
    }
    /// Moments at many distances from real eclipses: every ten minutes for
    /// six hours either side of each peak of 2025 to 2028; around the moments
    /// whose search, 400 days back, starts right at a peak; the first and the
    /// last millisecond of each of those days; and a broad sweep with odd
    /// milliseconds.
    fn moments() -> Vec<DateTime<Utc>> {
        let (from, until) = (utc("2025-01-01T00:00:00Z"), utc("2028-12-31T00:00:00Z"));
        let peaks = search(&astronomy().unwrap(), from, 0., until).unwrap();
        assert!(peaks.len() >= 16, "{}", peaks.len());
        let mut out = Vec::new();
        for peak in &peaks {
            let peak = peak.date;
            for step in -36..=36 {
                out.push(
                    peak + chrono::Duration::minutes(step * 10)
                        + chrono::Duration::milliseconds(17),
                );
            }
            let back = peak + chrono::Duration::days(400);
            for step in -18..=18 {
                out.push(
                    back + chrono::Duration::minutes(step * 10) + chrono::Duration::milliseconds(3),
                );
            }
            let day = peak.timestamp_millis().div_euclid(DAY_MS) * DAY_MS;
            for edge in [day, day + DAY_MS - 1] {
                out.push(DateTime::from_timestamp_millis(edge).unwrap());
            }
        }
        let start = utc("2025-01-01T00:00:00Z");
        for k in 0..600 {
            out.push(
                start + chrono::Duration::milliseconds(k * 210_000_017 + (k * 7919) % 86_399_999),
            );
        }
        out
    }

    #[test]
    fn every_moment_reads_from_its_days_search_what_its_own_search_found() {
        for at in moments() {
            let own = search(&astronomy().unwrap(), at, 400., at).unwrap();
            let day = eclipses(at, 400.).unwrap();
            assert_eq!(read(&day, at), read(&own, at), "{at}");
            // The list still reaches past the moment, for both kinds.
            for kind in ["LUNAR", "SOLAR"] {
                assert!(
                    day.iter().any(|e| e.kind == kind && e.date > at),
                    "{at} {kind}"
                );
            }
            // The two lists agree bit for bit on every eclipse of the last 250
            // days and after. Further back they may not: a search that starts
            // at another moment can find the first eclipses of its chain a
            // fraction of a millisecond apart (the youngest such difference
            // seen from 2024 to 2032 was 311 days back). No reader looks that
            // far: the latest eclipse before any moment is at most about six
            // months old.
            let recent = |list: &[Eclipse]| -> Vec<String> {
                list.iter()
                    .filter(|e| e.date > at - chrono::Duration::days(250))
                    .map(|e| serde_json::to_string(e).unwrap())
                    .collect()
            };
            assert_eq!(recent(&day), recent(&own), "{at}");
        }
    }

    #[test]
    fn an_allowance_lets_out_its_burst_then_its_rate_and_never_more_in_a_minute() {
        let start = std::time::Instant::now();
        let at = |seconds: f64| start + std::time::Duration::from_secs_f64(seconds);
        // Four at once, then one every ten seconds.
        let allowance = Allowance::new(4., 6.);
        for _ in 0..4 {
            assert!(allowance.take(at(0.)));
        }
        assert!(!allowance.take(at(0.)));
        assert!(!allowance.take(at(9.9)));
        assert!(allowance.take(at(10.)));
        assert!(!allowance.take(at(10.)));
        // Asked ten times a second for a minute: never more than the burst
        // plus a minute's rate.
        let busy = Allowance::new(4., 6.);
        let sent = (0..600)
            .filter(|tick| busy.take(at(f64::from(*tick) / 10.)))
            .count();
        assert!((9..=10).contains(&sent), "{sent}");
        // Pages' forecasts leave at least half of the service's 6,000 a
        // minute to decisions, readings and the worker's exit plans.
        assert!(FORECASTS.burst + FORECASTS.per_minute <= 3_000.);
        // With the charts anyone may ask for, a third of the service's 6,000
        // is still left to decisions and readings in the worst minute.
        let charts = OPEN_CHARTS.burst + OPEN_CHARTS.per_minute;
        assert!(FORECASTS.burst + FORECASTS.per_minute + charts <= 4_000.);
    }

    #[test]
    fn only_work_run_for_an_allowance_spends_it() {
        static ONE: Allowance = Allowance::new(1., 0.);
        // Moments no other test asks for.
        let at = |ms: i64| utc("2033-06-01T00:00:00Z") + chrono::Duration::milliseconds(ms);
        spending(&ONE, || {
            assert!(sky(at(101)).is_ok());
            // A moment already known costs nothing.
            assert!(sky(at(101)).is_ok());
            // A new one is past the allowance and is refused.
            assert!(sky(at(202)).is_err());
            assert!(snapshot(at(303)).is_err());
        });
        // Outside that work (a decision, a reading) nothing is taken.
        assert!(sky(at(202)).is_ok());
        assert!(snapshot(at(303)).is_ok());
        // Work that panics does not leave its thread spending.
        let failed = std::panic::catch_unwind(|| spending(&ONE, || panic!("forecast failed")));
        assert!(failed.is_err());
        assert!(SPENDING.get().is_none());
    }

    #[test]
    fn a_normalised_longitude_is_never_a_full_circle() {
        // Before the clamp the first of these came back as exactly 360.0.
        for angle in [-1e-17, -1e-300, -0.0, 0., 360., 720., -360.] {
            assert_eq!(norm(angle), 0., "{angle}");
        }
        assert_eq!(norm(-90.), 270.);
        assert_eq!(norm(450.), 90.);
        assert!(norm(359.999_999_999_999_9) < 360.);
        // The sign lookup indexes by longitude / 30 and must stay in range.
        assert_eq!(sign(-1e-17), "Aries");
        assert_eq!(sign(359.99), "Pisces");
    }
}
