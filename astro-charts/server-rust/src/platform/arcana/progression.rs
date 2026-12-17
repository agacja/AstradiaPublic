//! Earned keepsakes: a small permanent collection of build choices, using
//! the same gifts as a journey. Level unlocks never spend XP. The member
//! equips one gift per pillar, within their unlocked slots, between journeys.
//! Daily Gates and duels do not receive these gifts.
use super::{equipment, road, rules::Charm, store::Profile, tree, view};
use serde_json::{Value, json};

pub(super) const SLOT_LEVELS: [u8; 3] = [2, 8, 16];

pub(super) struct Keepsake {
    pub charm: Charm,
    pub level: u8,
}

pub(super) const CATALOG: [Keepsake; 12] = [
    Keepsake {
        charm: Charm::LanternShard,
        level: 2,
    },
    Keepsake {
        charm: Charm::RootStone,
        level: 2,
    },
    Keepsake {
        charm: Charm::EmberThread,
        level: 2,
    },
    Keepsake {
        charm: Charm::Iron,
        level: 5,
    },
    Keepsake {
        charm: Charm::ClearWater,
        level: 5,
    },
    Keepsake {
        charm: Charm::Feather,
        level: 5,
    },
    Keepsake {
        charm: Charm::SplitSeal,
        level: 9,
    },
    Keepsake {
        charm: Charm::MemoryVessel,
        level: 9,
    },
    Keepsake {
        charm: Charm::QuietMirror,
        level: 9,
    },
    Keepsake {
        charm: Charm::ThornAegis,
        level: 14,
    },
    Keepsake {
        charm: Charm::CrownCircuit,
        level: 14,
    },
    Keepsake {
        charm: Charm::StarSeed,
        level: 14,
    },
];

pub(super) fn slots(level: u8) -> usize {
    SLOT_LEVELS.iter().filter(|at| level >= **at).count()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refused {
    Locked,
    Slots,
    Duplicate,
    Pillar,
}

pub(super) fn validate(xp: u32, chosen: &[Charm]) -> Result<(), Refused> {
    let level = view::level(xp).0;
    if chosen.len() > slots(level) {
        return Err(Refused::Slots);
    }
    for (index, charm) in chosen.iter().enumerate() {
        if chosen[..index].contains(charm) {
            return Err(Refused::Duplicate);
        }
        if !CATALOG
            .iter()
            .any(|entry| entry.charm == *charm && entry.level <= level)
        {
            return Err(Refused::Locked);
        }
        if chosen[..index]
            .iter()
            .any(|other| tree::family(*other) == tree::family(*charm))
        {
            return Err(Refused::Pillar);
        }
    }
    Ok(())
}

/// A malformed or no-longer-supported stored selection is ignored rather
/// than silently becoming another gift. These IDs are append-only enum codes.
pub(super) fn decode(xp: u32, codes: &[i16]) -> Vec<Charm> {
    let Some(charms) = codes
        .iter()
        .map(|code| {
            CATALOG
                .iter()
                .find(|entry| entry.charm as i16 == *code)
                .map(|entry| entry.charm)
        })
        .collect::<Option<Vec<_>>>()
    else {
        return Vec::new();
    };
    if validate(xp, &charms).is_ok() {
        charms
    } else {
        Vec::new()
    }
}

/// Only awards crossed by this committed XP payment are announced.
pub(super) fn unlocks(before: u8, after: u8) -> Vec<Value> {
    let mut earned = Vec::new();
    for level in before.saturating_add(1)..=after {
        if SLOT_LEVELS.contains(&level) {
            let count = slots(level);
            earned.push(json!({
                "id": format!("slot-{count}"), "kind": "slot", "level": level,
                "name": format!("Keepsake slot {count}"),
                "text": format!("Bring {count} keepsake{} into each new journey. Choose one per pillar.", if count == 1 { "" } else { "s" }),
            }));
        }
        for entry in CATALOG.iter().filter(|entry| entry.level == level) {
            let gift = road::trinket_of(entry.charm);
            earned.push(json!({"id": entry.charm, "kind": "keepsake", "level": level, "name": gift.name, "text": gift.text}));
        }
    }
    earned
}

pub(super) fn view(profile: &Profile, active: bool) -> Value {
    let level = view::level(profile.xp).0;
    let next_slot = SLOT_LEVELS.into_iter().find(|at| *at > level);
    let next_gift = CATALOG
        .iter()
        .map(|entry| entry.level)
        .filter(|at| *at > level)
        .min();
    let next_unlock = next_slot.into_iter().chain(next_gift).min();
    json!({
        "level": level,
        "slots": slots(level),
        "maximumSlots": SLOT_LEVELS.len(),
        "nextSlotLevel": next_slot,
        "nextUnlockLevel": next_unlock,
        "nextMilestone": next_unlock.and_then(|at| unlocks(level, at).into_iter().next()),
        "editable": !active,
        "equipped": profile.loadout,
        "equipment": equipment::catalog(profile.equipment, profile.xp, &profile.unlocked_equipment),
        "tarot":super::tarot::catalog(profile.xp),
        "catalog": CATALOG.iter().map(|entry| {
            let gift = road::trinket_of(entry.charm);
            json!({
                "id": entry.charm,
                "name": gift.name,
                "text": gift.text,
                "family": tree::family(entry.charm).name(),
                "level": entry.level,
                "open": level >= entry.level,
                "equipped": profile.loadout.contains(&entry.charm),
            })
        }).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xp(level: u8) -> u32 {
        (1..u32::from(level)).map(|at| 100 + 25 * (at - 1)).sum()
    }

    #[test]
    fn announcements_only_include_crossed_unlocks_and_name_equippable_rewards() {
        assert!(unlocks(2, 2).is_empty());
        assert!(unlocks(30, 30).is_empty());
        let first = unlocks(1, 2);
        assert_eq!(first.len(), 4);
        assert_eq!(first[0]["kind"], "slot");
        assert_eq!(first[1]["name"], "Lantern Shard");
        let late = unlocks(7, 9);
        assert_eq!(late.len(), 4);
        assert_eq!(late[0]["level"], 8);
        assert!(late.iter().all(|item| item["level"].as_u64().unwrap() > 7));
    }

    #[test]
    fn earning_levels_opens_slots_and_build_alternatives_without_spending_xp() {
        assert_eq!(
            (slots(1), slots(2), slots(8), slots(16), slots(30)),
            (0, 1, 2, 3, 3)
        );
        assert_eq!(validate(0, &[]), Ok(()));
        assert_eq!(validate(0, &[Charm::RootStone]), Err(Refused::Slots));
        assert_eq!(validate(xp(2), &[Charm::RootStone]), Ok(()));
        assert_eq!(validate(xp(2), &[Charm::SplitSeal]), Err(Refused::Locked));
        assert_eq!(
            validate(xp(8), &[Charm::RootStone, Charm::EmberThread]),
            Ok(())
        );
        assert_eq!(
            validate(
                xp(16),
                &[Charm::SplitSeal, Charm::MemoryVessel, Charm::QuietMirror]
            ),
            Ok(())
        );
    }

    #[test]
    fn loadouts_cannot_stack_duplicates_families_or_unearned_gifts() {
        assert_eq!(
            validate(xp(30), &[Charm::RootStone, Charm::RootStone]),
            Err(Refused::Duplicate)
        );
        assert_eq!(
            validate(xp(30), &[Charm::LanternShard, Charm::Iron]),
            Err(Refused::Pillar)
        );
        assert_eq!(validate(xp(30), &[Charm::PathMercy]), Err(Refused::Locked));
        assert_eq!(validate(xp(30), &[Charm::WarmCoal]), Err(Refused::Locked));
        assert_eq!(
            validate(
                xp(30),
                &[
                    Charm::RootStone,
                    Charm::EmberThread,
                    Charm::Iron,
                    Charm::Feather
                ]
            ),
            Err(Refused::Slots)
        );
    }

    #[test]
    fn old_empty_selections_and_corrupt_codes_do_not_invent_keepsakes() {
        assert!(decode(0, &[]).is_empty());
        assert!(decode(xp(30), &[-1, 32000]).is_empty());
        assert!(decode(0, &[Charm::SplitSeal as i16]).is_empty());
        assert_eq!(
            decode(
                xp(9),
                &[Charm::SplitSeal as i16, Charm::MemoryVessel as i16]
            ),
            [Charm::SplitSeal, Charm::MemoryVessel]
        );
        for item in &CATALOG {
            let id = serde_json::to_value(item.charm).unwrap();
            assert!(id.is_string());
            assert!(!road::trinket_of(item.charm).text.is_empty());
        }
    }
}
