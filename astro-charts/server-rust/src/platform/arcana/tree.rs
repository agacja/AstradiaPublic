//! The game's Tree of Life correspondences use Astradia's existing seven
//! classical channels. They identify the natal point touched by a real
//! selected transit, not a newly invented natal pillar score. The assignment
//! of gifts to build families is a rule of this game.
use super::{rules::Charm, sky::Sky};
use crate::{display::kabbalah, ephemeris};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pillar {
    Mercy,
    Severity,
    Middle,
}

impl Pillar {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Mercy => "Giving",
            Self::Severity => "Structure",
            Self::Middle => "Middle",
        }
    }
}

/// Shared channel() accepts only classical planets. Guard here before calling
/// it: Uranus, Neptune and Pluto can make a transit but have no natal channel
/// in this seven-planet correspondence system.
fn channel(point: u8) -> Option<(&'static str, Pillar)> {
    let planet = *ephemeris::PLANETS.get(usize::from(point))?;
    if !matches!(
        planet,
        "Sun" | "Moon" | "Mercury" | "Venus" | "Mars" | "Jupiter" | "Saturn"
    ) {
        return None;
    }
    let (_, sefirah, pillar) = kabbalah::channel(planet);
    let pillar = match pillar {
        "mercy" => Pillar::Mercy,
        "severity" => Pillar::Severity,
        "middle" => Pillar::Middle,
        _ => return None,
    };
    Some((sefirah, pillar))
}

pub(super) const fn family(charm: Charm) -> Pillar {
    use Charm::*;
    match charm {
        EmberThread | Feather | QuietBell | RestingCup | StarSeed | Hourglass | QuietMirror
        | PathMercy => Pillar::Mercy,
        Iron | LanternShard | Mirror | SilverScale | SealedLetter | TwinCoin | Whetstone
        | PrismPin | BriarLoop | SplitSeal | ThornAegis | EmberBalance | PathSeverity => {
            Pillar::Severity
        }
        RootStone | ClearWater | TideGlass | WarmCoal | GildedThread | AnchorKnot | DawnThread
        | MemoryVessel | CrownCircuit | PathMiddle => Pillar::Middle,
    }
}

/// The first eligible journey offer is drawn from this family pool, if any.
/// No planet or aspect is generated when the real snapshot has none.
pub(super) fn resonates(charm: Charm, sky: &Sky) -> bool {
    sky.active_aspects()
        .iter()
        .any(|aspect| channel(aspect.point).is_some_and(|(_, pillar)| pillar == family(charm)))
}

pub(super) fn resonance(charm: Charm, sky: &Sky) -> Option<String> {
    sky.active_aspects().iter().find_map(|aspect| {
        let (sefirah, pillar) = channel(aspect.point)?;
        (pillar == family(charm)).then(|| {
            format!(
                "Tree resonance: {sefirah}, the {} pillar. {}.",
                pillar.name().to_lowercase(),
                aspect.source()
            )
        })
    })
}

pub(super) fn channel_notes(sky: &Sky) -> Vec<String> {
    sky.active_aspects()
        .iter()
        .filter_map(|aspect| {
            let (sefirah, pillar) = channel(aspect.point)?;
            Some(format!(
                "{sefirah} · {}. {}.",
                pillar.name(),
                aspect.source()
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::arcana::{
        rules::Weather,
        sky::{Aspect, Influence},
    };

    fn sky(planet: u8, point: u8) -> Sky {
        Sky {
            lunar: None,
            at: 100,
            hash: "test".into(),
            stale: false,
            others: vec![],
            transits: vec![],
            transit_revision: 0,
            influences: vec![Influence {
                weather: Weather::Heat,
                aspect: Aspect {
                    planet,
                    point,
                    kind: 2,
                    orb: 42,
                    applying: true,
                },
            }],
        }
    }

    #[test]
    fn the_natal_target_selects_the_shared_channel_not_the_transiting_planet() {
        let sky = sky(4, 0); // Mars to the natal Sun, not natal Mars.
        assert!(resonates(Charm::MemoryVessel, &sky));
        assert!(!resonates(Charm::SplitSeal, &sky));
        let text = resonance(Charm::MemoryVessel, &sky).unwrap();
        assert!(text.contains("Tiferet") && text.contains("natal Sun"));
        assert_eq!(channel_notes(&sky).len(), 1);
    }

    #[test]
    fn outer_or_invalid_natal_points_do_not_invent_classical_channels() {
        for point in [7, 8, 9, 255] {
            let sky = sky(0, point);
            assert!(channel_notes(&sky).is_empty());
            assert!(resonance(Charm::PathMercy, &sky).is_none());
        }
        assert!(
            resonance(Charm::PathMiddle, &sky(8, 0)).is_some(),
            "an outer transiting planet can still touch a classical natal point"
        );
    }
}
