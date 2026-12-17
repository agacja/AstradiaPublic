//! The Kabbalah display model.
//!
//! WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]): how the model
//! scores a market. The traditional correspondences of the seven classical
//! planets, which other modules name, are here as they are.
const CLASSICAL: [&str; 7] = [
    "Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn",
];
const CHANNELS: [(&str, &str, &str); 7] = [
    ("Chamah", "Tiferet", "middle"),
    ("Levanah", "Yesod", "middle"),
    ("Kochav", "Hod", "severity"),
    ("Nogah", "Netzach", "mercy"),
    ("Ma'adim", "Gevurah", "severity"),
    ("Tzedek", "Chesed", "mercy"),
    ("Shabbatai", "Binah", "severity"),
];
#[expect(
    clippy::expect_used,
    reason = "every caller passes one of the seven classical planet names"
)]
pub(crate) fn channel(planet: &str) -> (&'static str, &'static str, &'static str) {
    CHANNELS[CLASSICAL
        .iter()
        .position(|p| *p == planet)
        .expect("classical planet")]
}
