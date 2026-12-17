//! The native API of the Astradia platform, as published.
//!
//! This is the service's own source with three parts left out: the signal
//! engine, the strategies and decisions built on it, and the trading worker.
//! See [`withheld`] for how their places are kept.
//!
//! A few helpers are called only by the parts that are left out. They are
//! published where they stand, so this build does not call them.
#![allow(dead_code)]

// The Astronomy Engine FFI is the only unsafe code in the crate.
#[allow(unsafe_code)]
pub mod ephemeris;

pub mod api;
pub mod closes;
pub mod engine;
pub mod exchange;
pub mod flight;
pub mod model;
pub mod order_ids;
pub mod security;
pub mod signing;
pub mod state;
pub mod strategy;
pub mod transits;
pub mod withheld;

pub mod runtime;

pub mod platform;
pub mod vault;

pub mod display;
