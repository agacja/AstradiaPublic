//! Run-only gift growth. A fusion keeps both original gifts and adds one
//! bounded automatic ability. Charm discriminants remain unchanged because
//! old journey records encode pairs with a stride of 32.
use super::{
    road,
    rules::{Charm, Kit},
    tree::{self, Pillar},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Evolution {
    TwinFlame,
    ThornMirror,
    Sanctuary,
    Crownfire,
    TidalArchive,
    Stillwater,
}

#[derive(Debug, Serialize)]
pub(super) struct Recipe {
    #[serde(skip)]
    pub evolution: Evolution,
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub ingredients: [Charm; 2],
}

pub(super) const RECIPES: [Recipe; 6] = [
    Recipe {
        evolution: Evolution::TwinFlame,
        id: "twin-flame",
        name: "Twin Flame",
        text: "The first Strike each turn that spends at least 2 Prepared sends a third, 2-damage echo after its two hits. The echo stops if either side falls.",
        ingredients: [Charm::SplitSeal, Charm::PrismPin],
    },
    Recipe {
        evolution: Evolution::ThornMirror,
        id: "thorn-mirror",
        name: "Thorn Mirror",
        text: "Your first Guard immediately after Strike each turn readies 2 more Counter, up to 8, and gives 1 Prepared. A stronger Counter is kept.",
        ingredients: [Charm::ThornAegis, Charm::Mirror],
    },
    Recipe {
        evolution: Evolution::Sanctuary,
        id: "sanctuary",
        name: "Sanctuary",
        text: "The first Ground each turn that removes at least 2 Pressure heals 1 HP and gives 1 Grace. Healing shares the fight's 6-HP limit; unused healing becomes Block.",
        ingredients: [Charm::RootStone, Charm::ClearWater],
    },
    Recipe {
        evolution: Evolution::Crownfire,
        id: "crownfire",
        name: "Crownfire",
        text: "Your first Exalted Signature each fight gives 2 Prepared and 3 Block after its effects. Prepared still caps at 4.",
        ingredients: [Charm::CrownCircuit, Charm::DawnThread],
    },
    Recipe {
        evolution: Evolution::TidalArchive,
        id: "tidal-archive",
        name: "Tidal Archive",
        text: "The first time Pressure reaches 3 each fight, gain 2 Prepared and 1 Grace. Pressure still needs to be managed; Tide Glass gives its normal Block.",
        ingredients: [Charm::MemoryVessel, Charm::TideGlass],
    },
    Recipe {
        evolution: Evolution::Stillwater,
        id: "stillwater",
        name: "Stillwater",
        text: "After a Ground removes at least 2 Pressure, up to 3 unused Block survives into the next turn. It adds to transit retention, within the normal Block cap.",
        ingredients: [Charm::QuietMirror, Charm::AnchorKnot],
    },
];

impl Evolution {
    pub(super) fn recipe(self) -> &'static Recipe {
        &RECIPES[self as usize]
    }
}

/// Upgrades and fusions use the same stable option contract at a Forge.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Choice {
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    pub text: String,
    pub ingredients: Vec<Charm>,
}

fn upgradable(charm: Charm) -> bool {
    !matches!(
        charm,
        Charm::PathMercy | Charm::PathSeverity | Charm::PathMiddle
    )
}

pub(super) fn rank(charm: Charm, kit: &Kit) -> u8 {
    if kit.has(charm) && upgradable(charm) && kit.upgrades.contains(&charm) {
        2
    } else {
        1
    }
}

pub(super) fn upgrade_text(charm: Charm) -> &'static str {
    match charm {
        Charm::WarmCoal => "Start each fight with 2 extra Grace instead of 1, up to 3.",
        Charm::RestingCup => "Camp heals 5 more HP instead of 3, up to maximum HP.",
        Charm::Hourglass => "Enemies start hitting harder three rounds later instead of two.",
        _ => match tree::family(charm) {
            Pillar::Mercy => {
                "After this gift first activates each fight, gain 2 Block, within the normal cap."
            }
            Pillar::Severity => {
                "After this gift first activates each fight, gain 1 Prepared, up to 4."
            }
            Pillar::Middle => "After this gift first activates each fight, gain 1 Grace, up to 3.",
        },
    }
}

pub(super) fn description(charm: Charm, kit: &Kit) -> String {
    let text = road::trinket_of(charm).text;
    if rank(charm, kit) == 1 {
        return text.into();
    }
    if matches!(
        charm,
        Charm::WarmCoal | Charm::RestingCup | Charm::Hourglass
    ) {
        upgrade_text(charm).into()
    } else {
        format!("{text} {}", upgrade_text(charm))
    }
}

pub(super) fn choices(kit: &Kit) -> Vec<Choice> {
    let mut choices: Vec<_> = RECIPES
        .iter()
        .filter(|recipe| {
            !kit.evolutions.contains(&recipe.evolution)
                && recipe.ingredients.iter().all(|charm| kit.has(*charm))
        })
        .map(|recipe| Choice {
            kind: "evolution",
            id: recipe.id.into(),
            name: recipe.name.into(),
            text: recipe.text.into(),
            ingredients: recipe.ingredients.to_vec(),
        })
        .collect();
    let mut held = kit.charms.clone();
    held.sort_unstable();
    held.dedup();
    choices.extend(
        held.into_iter()
            .filter(|charm| upgradable(*charm) && rank(*charm, kit) == 1)
            .map(|charm| Choice {
                kind: "upgrade",
                id: format!("upgrade-{}", charm as u8),
                name: format!("{} II", road::trinket_of(charm).name),
                text: format!("Keep its current power. {}", upgrade_text(charm)),
                ingredients: vec![charm],
            }),
    );
    choices
}

pub(super) fn apply(kit: &mut Kit, index: usize) -> bool {
    let Some(choice) = choices(kit).into_iter().nth(index) else {
        return false;
    };
    if choice.kind == "evolution" {
        let Some(recipe) = RECIPES.iter().find(|recipe| recipe.id == choice.id) else {
            return false;
        };
        kit.evolutions.push(recipe.evolution);
    } else {
        kit.upgrades.push(choice.ingredients[0]);
    }
    true
}

/// A synergy names an actual recipe and the ingredients already held; a
/// shared pillar alone is not represented as a completed combination.
#[derive(Debug, Serialize)]
pub(super) struct Synergy {
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub with: Vec<Charm>,
}

pub(super) fn synergies(offered: Charm, kit: &Kit) -> Vec<Synergy> {
    RECIPES
        .iter()
        .filter(|recipe| {
            recipe.ingredients.contains(&offered) && !kit.evolutions.contains(&recipe.evolution)
        })
        .filter_map(|recipe| {
            let with: Vec<_> = recipe
                .ingredients
                .iter()
                .copied()
                .filter(|charm| *charm != offered && kit.has(*charm))
                .collect();
            (!with.is_empty()).then_some(Synergy {
                id: recipe.id,
                name: recipe.name,
                text: recipe.text,
                with,
            })
        })
        .collect()
}

pub(super) fn completes(offered: Charm, kit: &Kit) -> bool {
    !kit.has(offered) && !synergies(offered, kit).is_empty()
}

pub(super) fn evolutions(kit: &Kit) -> Vec<&'static Recipe> {
    RECIPES
        .iter()
        .filter(|recipe| kit.evolved(recipe.evolution))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_requires_held_gifts_keeps_ingredients_and_caps_growth() {
        let mut kit = Kit {
            charms: vec![Charm::SplitSeal, Charm::PrismPin, Charm::PathMercy],
            ..Kit::default()
        };
        let original = kit.charms.clone();
        assert_eq!(choices(&kit).len(), 3);
        assert!(apply(&mut kit, 0));
        assert_eq!(kit.evolutions, vec![Evolution::TwinFlame]);
        assert_eq!(kit.charms, original);
        assert!(choices(&kit).iter().all(|choice| choice.kind == "upgrade"));
        assert!(apply(&mut kit, 0));
        assert!(apply(&mut kit, 0));
        assert!(choices(&kit).is_empty());
        assert!(!apply(&mut kit, 0));
        assert_eq!(kit.upgrades.len(), 2);
        assert_eq!(rank(Charm::PathMercy, &kit), 1);
    }

    #[test]
    fn synergies_require_the_actual_other_ingredient() {
        let mut kit = Kit {
            charms: vec![Charm::LanternShard],
            ..Kit::default()
        };
        assert!(
            synergies(Charm::SplitSeal, &kit).is_empty(),
            "same pillar is not a recipe"
        );
        kit.charms.push(Charm::PrismPin);
        let links = synergies(Charm::SplitSeal, &kit);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].with, vec![Charm::PrismPin]);
        assert!(completes(Charm::SplitSeal, &kit));
        kit.charms.push(Charm::SplitSeal);
        assert!(!completes(Charm::SplitSeal, &kit));
        assert!(apply(&mut kit, 0));
        assert!(synergies(Charm::SplitSeal, &kit).is_empty());
    }

    #[test]
    fn malformed_or_legacy_kits_do_not_gain_unearned_evolutions() {
        let old = r#"{"avatar":0,"third":null,"sixth":null,"charms":[],"sky":[]}"#;
        let mut kit: Kit = serde_json::from_str(old).unwrap();
        assert!(kit.upgrades.is_empty() && kit.evolutions.is_empty());
        kit.evolutions.push(Evolution::TwinFlame);
        kit.upgrades.push(Charm::WarmCoal);
        assert!(!kit.evolved(Evolution::TwinFlame));
        assert_eq!(rank(Charm::WarmCoal, &kit), 1);
        assert!(evolutions(&kit).is_empty());
        assert!(choices(&kit).is_empty());
    }
}
