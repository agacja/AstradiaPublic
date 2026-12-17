//! Companions are selected only from the run's real, saved sky. A lunar
//! familiar needs a valid phase at exactly the sky snapshot time; its
//! temperament and extra channel come only from an actual selected Sun or
//! Moon contact to the natal chart. Other selected planets cannot masquerade
//! as a lunation contact. The rules engine applies the stated effects.
use super::sky::{Sky, Transit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(super) const SKY_XP_MOST: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Kind {
    NewMoonMoth,
    FullMoonWolf,
    JupiterStag,
    VenusDove,
    SaturnTortoise,
}

impl Kind {
    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::NewMoonMoth => "new-moon-moth",
            Self::FullMoonWolf => "full-moon-wolf",
            Self::JupiterStag => "jupiter-stag",
            Self::VenusDove => "venus-dove",
            Self::SaturnTortoise => "saturn-tortoise",
        }
    }

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::NewMoonMoth => "New Moon Moth",
            Self::FullMoonWolf => "Full Moon Wolf",
            Self::JupiterStag => "Jupiter Stag",
            Self::VenusDove => "Venus Dove",
            Self::SaturnTortoise => "Saturn Tortoise",
        }
    }

    const fn benefit(self) -> &'static str {
        match self {
            Self::NewMoonMoth => {
                "Once each fight, your first Steady gains 1 Special charge and 2 Shield."
            }
            Self::FullMoonWolf => {
                "Once each fight, your first Attack gains a 2-point damage boost."
            }
            Self::JupiterStag => {
                "Once each fight, your first Shield adds 1 to your next attack and 1 Special charge."
            }
            Self::VenusDove => {
                "Once each fight, your first Shield heals up to 1 Health and adds 1 Shield."
            }
            Self::SaturnTortoise => "Once each fight, your first Shield adds 3 Shield.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Companion {
    pub kind: Kind,
    pub source: String,
    pub tense: bool,
    /// Total clear bonus, including the hard-sky bonus, not added to it.
    pub bonus_xp: u32,
    /// The actual natal target of the chosen source. An uncontacted phase
    /// familiar has no target and receives no invented natal channel.
    #[serde(default)]
    pub point: Option<u8>,
}

impl Companion {
    pub(super) const fn id(&self) -> &'static str {
        self.kind.id()
    }

    pub(super) const fn name(&self) -> &'static str {
        self.kind.name()
    }

    pub(super) fn view(&self) -> Value {
        let point_name = self
            .point
            .and_then(|point| crate::ephemeris::PLANETS.get(usize::from(point)).copied());
        let extra = match self.point {
            Some(0) => "Your natal Sun restores up to 1 Health when the companion helps.",
            Some(1) => "Your natal Moon clears 1 Stress when the companion helps.",
            Some(2) => {
                "Your natal Mercury returns 1 Energy when the companion helps, up to 2 Energy."
            }
            Some(3) => "Your natal Venus adds 1 Special charge when the companion helps.",
            Some(4) => "Your natal Mars adds 1 to your attack boost when the companion helps.",
            Some(5) => {
                "Your natal Jupiter adds up to 2 clear XP, within the total sky-bonus limit of 12."
            }
            Some(6) => "Your natal Saturn adds 2 Shield when the companion helps.",
            Some(7) => {
                "Your natal Uranus readies 1 counter damage when the companion helps. A stronger counter stays."
            }
            Some(8) => "Your natal Neptune adds 1 Shield when the companion helps.",
            Some(9) => "Your natal Pluto restores up to 1 Health when the companion helps.",
            _ => "",
        };
        let cost = if self.tense {
            " Its help also attempts 1 Stress, once each fight."
        } else {
            ""
        };
        let text = format!("{} {extra}{cost}", self.kind.benefit())
            .trim()
            .to_owned();
        let mitigation = if self.tense {
            "Use Steady before its help in the same round to prevent the extra Stress; the Moth’s own Steady counts. Sky costs add at most 1 Stress per round, and Steady afterward clears it normally."
        } else {
            "Your companion stays for this journey. Its help uses the usual healing and resource limits."
        };
        json!({
            "id": self.id(),
            "name": self.name(),
            "source": self.source,
            "text": text,
            "mitigation": mitigation,
            "temperament": if self.tense { "tense" } else { "calm" },
            "bonusXp": self.bonus_xp,
            "point": self.point,
            "pointName": point_name,
        })
    }
}

/// The selected game transits already have a strict count bound. Keep a
/// defensive upper bound here as older cached snapshots can be deserialized.
/// Invalid transit identities cannot award XP or become companion sources.
fn selected(sky: &Sky) -> impl Iterator<Item = Transit> + '_ {
    sky.transits
        .iter()
        .copied()
        .filter(|transit| transit.valid())
        .take(3)
}

pub(super) fn sky_bonus(sky: &Sky) -> u32 {
    let hard = selected(sky)
        .filter(|transit| transit.challenging())
        .count();
    u32::try_from(hard)
        .unwrap_or(3)
        .saturating_mul(4)
        .min(SKY_XP_MOST)
}

fn closest(transits: impl Iterator<Item = Transit>) -> Option<Transit> {
    transits.min_by_key(|transit| {
        (
            transit.aspect.orb,
            transit.aspect.planet,
            transit.aspect.point,
            transit.aspect.kind,
        )
    })
}

fn chosen(kind: Kind, source: String, contact: Option<Transit>, sky: &Sky) -> Companion {
    let point = contact.map(|transit| transit.aspect.point);
    Companion {
        kind,
        source,
        tense: contact.is_some_and(|transit| transit.challenging()),
        bonus_xp: (sky_bonus(sky) + if point == Some(5) { 2 } else { 0 }).min(SKY_XP_MOST),
        point,
    }
}

/// One companion for this saved journey. Full/New Moon take precedence over
/// a planetary visitor. All other phases may have a Jupiter, Venus or Saturn
/// visitor, but an ordinary Mars/Mercury/outer-planet transit summons none.
pub(super) fn select(sky: &Sky) -> Option<Companion> {
    let lunar_kind = sky.lunar.as_ref().and_then(|lunar| {
        if lunar.at != sky.at || lunar.angle_hundredths >= 36_000 || lunar.illumination > 100 {
            return None;
        }
        match lunar.angle_hundredths {
            0..=1_124 | 34_875..=35_999 => Some(Kind::NewMoonMoth),
            16_875..=19_124 => Some(Kind::FullMoonWolf),
            _ => None,
        }
    });
    if let Some(kind) = lunar_kind {
        let contact = closest(selected(sky).filter(|transit| transit.aspect.planet <= 1));
        let phase = if kind == Kind::NewMoonMoth {
            "New Moon"
        } else {
            "Full Moon"
        };
        let source = if let Some(contact) = contact {
            format!(
                "{phase} at this journey's sky snapshot. {}.",
                contact.aspect.source()
            )
        } else {
            format!(
                "{phase} at this journey's sky snapshot. No selected Sun or Moon contact changes this familiar."
            )
        };
        return Some(chosen(kind, source, contact, sky));
    }
    let contact =
        closest(selected(sky).filter(|transit| matches!(transit.aspect.planet, 3 | 5 | 6)))?;
    let kind = match contact.aspect.planet {
        5 => Kind::JupiterStag,
        3 => Kind::VenusDove,
        _ => Kind::SaturnTortoise,
    };
    let source = format!(
        "{} at this journey's sky snapshot.",
        contact.aspect.source()
    );
    Some(chosen(kind, source, Some(contact), sky))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::arcana::sky::{Aspect, Lunar};

    fn transit(planet: u8, point: u8, kind: u8, orb: u16) -> Transit {
        Transit {
            aspect: Aspect {
                planet,
                point,
                kind,
                orb,
                applying: true,
            },
        }
    }

    fn sky(angle: Option<u16>, transits: Vec<Transit>) -> Sky {
        Sky {
            at: 100,
            hash: "companions-test".into(),
            influences: vec![],
            others: vec![],
            stale: false,
            transit_revision: 1,
            transits,
            lunar: angle.map(|angle_hundredths| Lunar {
                phase: "phase label is not the selector".into(),
                angle_hundredths,
                illumination: 50,
                at: 100,
            }),
        }
    }

    #[test]
    fn lunar_windows_use_real_angle_including_the_zero_degree_wrap() {
        for (angle, kind) in [
            (0, Some(Kind::NewMoonMoth)),
            (1_124, Some(Kind::NewMoonMoth)),
            (1_125, None),
            (16_874, None),
            (16_875, Some(Kind::FullMoonWolf)),
            (18_000, Some(Kind::FullMoonWolf)),
            (19_124, Some(Kind::FullMoonWolf)),
            (19_125, None),
            (34_874, None),
            (34_875, Some(Kind::NewMoonMoth)),
            (35_999, Some(Kind::NewMoonMoth)),
            (36_000, None),
            (u16::MAX, None),
        ] {
            assert_eq!(
                select(&sky(Some(angle), vec![])).map(|ally| ally.kind),
                kind,
                "angle {angle}"
            );
        }
    }

    #[test]
    fn no_phase_is_fabricated_from_missing_old_or_invalid_lunar_data() {
        assert!(select(&sky(None, vec![])).is_none());
        let mut wrong_time = sky(Some(0), vec![]);
        wrong_time.lunar.as_mut().unwrap().at = 99;
        assert!(select(&wrong_time).is_none());
        let mut wrong_light = sky(Some(0), vec![]);
        wrong_light.lunar.as_mut().unwrap().illumination = 101;
        assert!(select(&wrong_light).is_none());
        // Missing phase does not hide a real, independent visitor.
        assert_eq!(
            select(&sky(None, vec![transit(5, 0, 3, 10)])).unwrap().kind,
            Kind::JupiterStag
        );
    }

    #[test]
    fn an_unrelated_hard_transit_never_becomes_a_lunation_contact() {
        let ally = select(&sky(Some(18_000), vec![transit(6, 1, 2, 1)])).unwrap();
        assert_eq!(ally.kind, Kind::FullMoonWolf);
        assert!(!ally.tense);
        assert_eq!(ally.point, None);
        assert!(!ally.source.contains("Saturn"));
        assert!(ally.source.contains("No selected Sun or Moon contact"));
        assert_eq!(
            ally.bonus_xp, 4,
            "the real separate hard sky still rewards a clear"
        );
    }

    #[test]
    fn actual_luminary_contact_controls_mood_and_natal_channel() {
        let ally = select(&sky(
            Some(0),
            vec![
                transit(6, 4, 2, 1),
                transit(1, 3, 2, 20),
                transit(0, 6, 3, 30),
            ],
        ))
        .unwrap();
        assert_eq!(ally.kind, Kind::NewMoonMoth);
        assert!(ally.tense);
        assert_eq!(ally.point, Some(3));
        assert!(ally.source.contains("Moon") && ally.source.contains("natal Venus"));
        assert!(!ally.source.contains("Saturn"));
        assert!(
            ally.view()["text"]
                .as_str()
                .unwrap()
                .contains("natal Venus adds 1 Special charge")
        );
    }

    #[test]
    fn a_phase_visitor_takes_precedence_and_no_ordinary_contact_summons_one() {
        let ally = select(&sky(Some(0), vec![transit(5, 0, 3, 1)])).unwrap();
        assert_eq!(ally.kind, Kind::NewMoonMoth);
        for planet in [0, 1, 2, 4, 7, 8, 9] {
            assert!(select(&sky(None, vec![transit(planet, 0, 3, 1)])).is_none());
        }
    }

    #[test]
    fn planetary_visitors_use_the_closest_real_eligible_contact() {
        for (planet, kind) in [
            (5, Kind::JupiterStag),
            (3, Kind::VenusDove),
            (6, Kind::SaturnTortoise),
        ] {
            let ally = select(&sky(
                None,
                vec![transit(4, 4, 2, 1), transit(planet, 6, 2, 30)],
            ))
            .unwrap();
            assert_eq!(ally.kind, kind);
            assert_eq!(ally.point, Some(6));
            assert!(ally.tense);
        }
        let source = sky(
            None,
            vec![
                transit(5, 0, 3, 50),
                transit(6, 4, 2, 20),
                transit(3, 6, 1, 20),
            ],
        );
        let selected = select(&source).unwrap();
        assert_eq!(
            selected.kind,
            Kind::VenusDove,
            "stable planet-index tie break"
        );
        let mut reordered = source.clone();
        reordered.transits.reverse();
        assert_eq!(selected, select(&reordered).unwrap());
    }

    #[test]
    fn invalid_identity_cannot_summon_a_familiar_or_award_xp() {
        for bad in [
            transit(255, 0, 2, 0),
            transit(5, 255, 2, 0),
            transit(5, 0, 255, 0),
        ] {
            let source = sky(None, vec![bad]);
            assert!(select(&source).is_none());
            assert_eq!(sky_bonus(&source), 0);
        }
    }

    #[test]
    fn clear_bonus_counts_only_selected_hard_transits_and_is_bounded() {
        let source = sky(
            None,
            vec![
                transit(5, 5, 2, 0),
                transit(4, 4, 4, 0),
                transit(6, 6, 2, 0),
            ],
        );
        assert_eq!(sky_bonus(&source), SKY_XP_MOST);
        assert_eq!(select(&source).unwrap().bonus_xp, SKY_XP_MOST);
        let source = sky(None, vec![transit(5, 5, 3, 0)]);
        assert_eq!(sky_bonus(&source), 0);
        assert_eq!(select(&source).unwrap().bonus_xp, 2);
        let source = sky(None, vec![transit(5, 0, 2, 0), transit(3, 0, 3, 0)]);
        assert_eq!(sky_bonus(&source), 4);
        assert_eq!(select(&source).unwrap().bonus_xp, 4);
    }

    #[test]
    fn source_and_channel_survive_a_round_trip_and_all_named_ids_are_stable() {
        for point in 0..10 {
            let ally = select(&sky(Some(18_000), vec![transit(1, point, 2, 12)])).unwrap();
            let encoded = serde_json::to_value(&ally).unwrap();
            let restored: Companion = serde_json::from_value(encoded).unwrap();
            assert_eq!(ally, restored);
            assert_eq!(ally.view(), restored.view());
            assert_eq!(ally.view()["point"], point);
        }
        for (kind, id) in [
            (Kind::NewMoonMoth, "new-moon-moth"),
            (Kind::FullMoonWolf, "full-moon-wolf"),
            (Kind::JupiterStag, "jupiter-stag"),
            (Kind::VenusDove, "venus-dove"),
            (Kind::SaturnTortoise, "saturn-tortoise"),
        ] {
            assert_eq!(kind.id(), id);
            assert_eq!(serde_json::to_value(kind).unwrap(), id);
        }
    }
}
