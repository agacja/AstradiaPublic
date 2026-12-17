//! What a page is told about a chart, a place or a day.
//!
//! The market models (the weighted analysis, the asset readings, the Kabbalah
//! and sidereal market scores, the personal calendar) and the module that
//! turns their raw output into what a browser may see are WITHHELD FROM THE
//! PUBLIC SOURCE (see [`crate::withheld`]). `calendar` and `kabbalah` keep
//! the plain helpers the rest of the service shares.
pub mod calendar;
pub mod cartography;
pub mod celestial;
pub mod kabbalah;
pub mod life_themes;
