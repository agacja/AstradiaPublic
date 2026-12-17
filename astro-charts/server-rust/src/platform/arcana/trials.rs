//! A small, optional Kabbalah-inspired action puzzle. The three pillars use
//! the names and balance/giving/structure reading already shown by Astradia.
//! These are game mechanics, not claims about religious practice or a quiz.
//!
//! The player moves light between visible vessels and holds back a visible
//! wave. Every consequence is previewed, there is more than one safe route,
//! and leaving or failing never takes HP. The caller owns the XP ledger and
//! permanent unlock transaction; this module never pays a reward itself.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const MOVES_MOST: u8 = 4;
pub(super) const LIGHT_MOST: u8 = 9;
pub(super) const WARD_MOST: u8 = 14;
pub(super) const LANTERN_GOAL: u8 = 6;
pub(super) const WON_XP: u32 = 8;
pub(super) const BALANCED_XP: u32 = 4;
pub(super) const ATTEMPT_XP: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Pattern {
    Mercy,
    Severity,
    Middle,
}

impl Pattern {
    pub(super) const fn of(variant: u8) -> Self {
        match variant % 3 {
            0 => Self::Mercy,
            1 => Self::Severity,
            _ => Self::Middle,
        }
    }

    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::Mercy => "chesed-overflow",
            Self::Severity => "gevurah-gate",
            Self::Middle => "tiferet-crossing",
        }
    }

    pub(super) const fn path(self) -> &'static str {
        match self {
            Self::Mercy => "mercy",
            Self::Severity => "severity",
            Self::Middle => "middle",
        }
    }

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Mercy => "Chesed's Overflow",
            Self::Severity => "Gevurah's Gate",
            Self::Middle => "Tiferet's Crossing",
        }
    }

    const fn story(self) -> &'static str {
        match self {
            Self::Mercy => {
                "The spring is full, but its wall is thin. Carry its light to the lantern before the waves break through."
            }
            Self::Severity => {
                "A strong wall surrounds an empty spring. Bring in light, then guide it to the lantern."
            }
            Self::Middle => {
                "A lantern waits between the spring and the wall. Feed it while keeping the crossing safe."
            }
        }
    }

    pub(super) const fn unlock(self) -> &'static str {
        match self {
            Self::Mercy => "mercy-vessel",
            Self::Severity => "boundary-seal",
            Self::Middle => "fate-spindle",
        }
    }

    pub(super) const fn unlock_name(self) -> &'static str {
        match self {
            Self::Mercy => "Mercy Vessel",
            Self::Severity => "Boundary Seal",
            Self::Middle => "Fate Spindle",
        }
    }

    const fn starting(self) -> (u8, u8) {
        match self {
            Self::Mercy => (6, 4),
            Self::Severity => (0, 13),
            Self::Middle => (2, 10),
        }
    }

    const fn pulses(self) -> [u8; 4] {
        match self {
            Self::Mercy => [2, 3, 2, 2],
            Self::Severity => [3, 2, 3, 2],
            Self::Middle => [2, 3, 2, 3],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Outcome {
    Active,
    Won,
    Lost,
    Left,
}

/// The saved board, including its fixed future waves. A deployment never
/// changes a started puzzle's pattern and there is no clock or random draw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Trial {
    pub pattern: Pattern,
    pub moves: u8,
    pub light: u8,
    pub ward: u8,
    pub lantern: u8,
    pub pulses: [u8; 4],
    pub outcome: Outcome,
    pub last_move: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refused {
    Finished,
    NoSuchChoice,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Resolution {
    /// A terminal transition's nominal XP, not permission to pay repeatedly.
    /// The caller applies its permanent/account and run/node ledger rules.
    pub xp: Option<u32>,
    pub won: bool,
    pub balanced: bool,
    pub finished: bool,
    pub narration: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Choice {
    pub choice: u8,
    pub title: &'static str,
    /// Alias used by the native board. The ordinary encounter uses `title`.
    pub label: &'static str,
    pub text: String,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<&'static str>,
    pub light_after: u8,
    pub ward_after: u8,
    pub lantern_after: u8,
}

/// One deterministic search per displayed board. Only the move number and
/// resources can change within it. The saved pattern, mode, tools, waves and
/// move cap are constant, so the three previews can share their results.
/// Search never renders choices, builds narration or resolves rewards.
pub(super) trait Forecast: Sized {
    type State: Ord;
    fn state(&self) -> Self::State;
    fn outcome(&self) -> Outcome;
    fn preview(&self, choice: u8) -> Option<Self>;

    fn can_win(&self, memo: &mut BTreeMap<Self::State, bool>) -> bool {
        match self.outcome() {
            Outcome::Won => return true,
            Outcome::Active => {}
            _ => return false,
        }
        let state = self.state();
        if let Some(&answer) = memo.get(&state) {
            return answer;
        }
        let answer =
            (0..3).any(|action| self.preview(action).is_some_and(|next| next.can_win(memo)));
        memo.insert(state, answer);
        answer
    }
}

impl Forecast for Trial {
    type State = (u8, u8, u8, u8);
    fn state(&self) -> Self::State {
        (self.moves, self.light, self.ward, self.lantern)
    }
    fn outcome(&self) -> Outcome {
        self.outcome
    }
    fn preview(&self, choice: u8) -> Option<Self> {
        if choice >= 3 || !self.available(choice) {
            return None;
        }
        let mut next = Self {
            last_move: None,
            ..*self
        };
        next.advance(choice);
        Some(next)
    }
}

impl Trial {
    pub(super) fn new(variant: u8) -> Self {
        let pattern = Pattern::of(variant);
        Self::with_waves(pattern, pattern.pulses())
    }

    /// Practice always starts with the original waves, including a saved
    /// board from an earlier version of this pattern.
    pub(super) fn fresh(&self) -> Self {
        Self::with_waves(self.pattern, self.pulses)
    }

    /// A balanced channel transforms the two pillars into the central lamp.
    /// Each intrusion consumes one point of the ward left at the crossing.
    pub(super) fn clear_rite(&mut self, injuries: u8, narration: String) -> Resolution {
        self.outcome = Outcome::Won;
        self.moves = MOVES_MOST;
        self.lantern = LANTERN_GOAL;
        self.light = 0;
        self.ward = 3u8.saturating_sub(injuries);
        self.last_move = Some(narration.clone());
        Resolution {
            xp: Some(WON_XP + if self.balanced() { BALANCED_XP } else { 0 }),
            won: true,
            balanced: self.balanced(),
            finished: true,
            narration,
        }
    }

    fn with_waves(pattern: Pattern, pulses: [u8; 4]) -> Self {
        let (light, ward) = pattern.starting();
        Self {
            pattern,
            moves: 0,
            light,
            ward,
            lantern: 0,
            pulses,
            outcome: Outcome::Active,
            last_move: None,
        }
    }

    pub(super) const fn finished(&self) -> bool {
        !matches!(self.outcome, Outcome::Active)
    }

    pub(super) const fn won(&self) -> bool {
        matches!(self.outcome, Outcome::Won)
    }

    pub(super) const fn balanced(&self) -> bool {
        self.won() && self.ward >= 3 && self.light <= 3
    }

    pub(super) const fn unlock(&self) -> &'static str {
        self.pattern.unlock()
    }

    pub(super) const fn path(&self) -> &'static str {
        self.pattern.path()
    }

    pub(super) fn pulse(&self) -> u8 {
        if self.finished() {
            0
        } else {
            self.pulses
                .get(usize::from(self.moves))
                .copied()
                .unwrap_or(0)
        }
    }

    fn available(&self, choice: u8) -> bool {
        !self.finished()
            && self.moves < MOVES_MOST
            && match choice {
                0 => self.light < LIGHT_MOST,
                1 => self.ward < WARD_MOST,
                2 => self.light > 0 && self.lantern < LANTERN_GOAL,
                3 => true,
                _ => false,
            }
    }

    /// The exact board after the player's action AND the disclosed wave.
    /// The UI does not calculate the puzzle, odds or rewards itself.
    fn projected(&self, choice: u8) -> (u8, u8, u8) {
        let (mut light, mut ward, mut lantern) = (self.light, self.ward, self.lantern);
        match choice {
            0 => light = light.saturating_add(4).min(LIGHT_MOST),
            1 => ward = ward.saturating_add(5).min(WARD_MOST),
            2 => {
                let carried = light.min(3).min(LANTERN_GOAL.saturating_sub(lantern));
                light -= carried;
                lantern += carried;
            }
            _ => return (light, ward, lantern),
        }
        ward = ward.saturating_sub(self.pulse());
        (light, ward, lantern)
    }

    fn advance(&mut self, choice: u8) {
        (self.light, self.ward, self.lantern) = self.projected(choice);
        self.moves += 1;
        self.outcome = if self.ward == 0 {
            Outcome::Lost
        } else if self.lantern >= LANTERN_GOAL {
            Outcome::Won
        } else if self.moves >= MOVES_MOST {
            Outcome::Lost
        } else {
            Outcome::Active
        };
    }

    pub(super) fn choices(&self) -> Vec<Choice> {
        if self.finished() {
            return (0..4)
                .map(|choice| Choice {
                    choice,
                    title: if choice == 3 {
                        "Continue journey"
                    } else {
                        "Complete"
                    },
                    label: if choice == 3 {
                        "Continue journey"
                    } else {
                        "Complete"
                    },
                    text: if choice == 3 {
                        "Carry your progress onward.".into()
                    } else {
                        String::new()
                    },
                    enabled: choice == 3,
                    warning: None,
                    light_after: self.light,
                    ward_after: self.ward,
                    lantern_after: self.lantern,
                })
                .collect();
        }
        let mut memo = BTreeMap::new();
        [
            "Draw light",
            "Raise a shield",
            "Carry the light",
            "Keep walking",
        ]
        .into_iter()
        .enumerate()
        .map(|(index, title)| {
            let choice = u8::try_from(index).unwrap_or(3);
            let next = self.preview(choice);
            let (light_after, ward_after, lantern_after) = next.as_ref().map_or_else(
                || self.projected(choice),
                |board| (board.light, board.ward, board.lantern),
            );
            let warning = next.and_then(|board| {
                if board.ward == 0 {
                    Some("Shield breaks")
                } else if board.outcome == Outcome::Lost {
                    Some("Last move falls short")
                } else if !board.can_win(&mut memo) {
                    Some("Goal out of reach")
                } else {
                    None
                }
            });
            let effect = match choice {
                0 => format!("Gather {} light", light_after.saturating_sub(self.light)),
                1 => format!(
                    "Raise {} Shield",
                    WARD_MOST.saturating_sub(self.ward).min(5)
                ),
                2 if self.light == 0 => "The spring needs light first".to_owned(),
                2 => format!(
                    "Carry {} light to the lantern",
                    lantern_after.saturating_sub(self.lantern)
                ),
                _ => "Leave safely. No XP or equipment from this trial.".to_owned(),
            };
            let text = if choice == 3 {
                effect
            } else {
                format!(
                    "{effect}. Then the wave takes {} Shield; {ward_after} remains.",
                    self.pulse()
                )
            };
            Choice {
                choice,
                title,
                label: title,
                text,
                enabled: self.available(choice),
                warning,
                light_after,
                ward_after,
                lantern_after,
            }
        })
        .collect()
    }

    pub(super) fn play(&mut self, choice: u8) -> Result<Resolution, Refused> {
        if self.finished() {
            return Err(Refused::Finished);
        }
        if choice > 3 {
            return Err(Refused::NoSuchChoice);
        }
        if !self.available(choice) {
            return Err(Refused::Unavailable);
        }
        if choice == 3 {
            self.outcome = Outcome::Left;
            let narration =
                "You leave the lantern for another traveler. Your HP stays safe.".to_owned();
            self.last_move = Some(narration.clone());
            return Ok(Resolution {
                xp: Some(0),
                won: false,
                balanced: false,
                finished: true,
                narration,
            });
        }

        let before_light = self.light;
        let before_lantern = self.lantern;
        let raised = WARD_MOST.saturating_sub(self.ward).min(5);
        let pulse = self.pulse();
        self.advance(choice);
        let moved = match choice {
            0 => format!("{} light gathered", self.light.saturating_sub(before_light)),
            1 => format!("{raised} Shield raised"),
            _ => format!(
                "{} light reaches the lantern",
                self.lantern.saturating_sub(before_lantern)
            ),
        };
        let end = match self.outcome {
            Outcome::Won if self.balanced() => "The lantern shines and the crossing holds.",
            Outcome::Won => "The lantern shines. You make it across.",
            Outcome::Lost if self.ward == 0 => "The wall gives way. You step back safely.",
            Outcome::Lost => {
                "The last wave passes before the lantern is ready. You step back safely."
            }
            _ => "",
        };
        let narration = format!("{moved}. The wave takes {pulse} Shield. {end}")
            .trim()
            .to_owned();
        self.last_move = Some(narration.clone());
        let xp = match self.outcome {
            Outcome::Won => Some(WON_XP + if self.balanced() { BALANCED_XP } else { 0 }),
            Outcome::Lost => Some(ATTEMPT_XP),
            _ => None,
        };
        Ok(Resolution {
            xp,
            won: self.won(),
            balanced: self.balanced(),
            finished: self.finished(),
            narration,
        })
    }

    pub(super) fn view(&self) -> Value {
        let reward = match self.outcome {
            Outcome::Active => format!(
                "Clear: 8 XP. Finish with at least 3 Shield and no more than 3 unused light for 4 more XP. Your first clear unlocks {} for future journeys. An unsuccessful attempt gives 2 XP. Each new journey can earn XP again. Leaving gives none. Your Health is safe.",
                self.pattern.unlock_name()
            ),
            Outcome::Won => format!(
                "{} XP earned. {} is available for future journeys. Equip it after this journey.",
                WON_XP + if self.balanced() { BALANCED_XP } else { 0 },
                self.pattern.unlock_name()
            ),
            Outcome::Lost => "2 XP earned for trying. Your Health is safe.".to_owned(),
            Outcome::Left => "0 XP. You left safely.".to_owned(),
        };
        json!({
            "id": self.pattern.id(),
            "path": self.path(),
            "title": self.pattern.title(),
            "story": self.pattern.story(),
            "detail": "In Astradia's Tree of Life reading, Chesed gives, Gevurah shapes, and Tiferet balances. Here those ideas become a game of light, protection and passage.",
            "move": self.moves,
            "movesMost": MOVES_MOST,
            "light": self.light,
            "lightMost": LIGHT_MOST,
            "ward": self.ward,
            "wardMost": WARD_MOST,
            "lantern": self.lantern,
            "lanternGoal": LANTERN_GOAL,
            "pulse": self.pulse(),
            "pulses": self.pulses,
            "outcome": self.outcome,
            "balanced": self.balanced(),
            "goal": "Light the lantern to 6 within four moves. Keep your shield above 0.",
            "reward": reward,
            "unlock": self.unlock(),
            "unlockName": self.pattern.unlock_name(),
            "lastMove": self.last_move,
            "choices": self.choices(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_keeps_saved_waves_and_previews_warn_without_blocking_a_choice() {
        fn wins(board: &Trial) -> bool {
            board.won()
                || (!board.finished()
                    && (0..3).any(|pick| {
                        let mut next = board.clone();
                        next.play(pick).is_ok() && wins(&next)
                    }))
        }
        for variant in 0..3 {
            let start = Trial::new(variant);
            let mut pending = vec![start.clone()];
            while let Some(board) = pending.pop() {
                assert_eq!(board.fresh(), start);
                if board.finished() {
                    continue;
                }
                let actions = board.choices();
                assert!(actions[3].warning.is_none());
                assert!(actions[..3].iter().any(|a| a.enabled));
                for action in &actions[..3] {
                    let mut next = board.clone();
                    let legal = next.play(action.choice).is_ok();
                    assert_eq!(action.enabled, legal);
                    assert_eq!(action.warning.is_some(), legal && !wins(&next));
                    if legal {
                        pending.push(next);
                    }
                }
            }
        }
        let mut saved = Trial::new(0);
        saved.pulses = [1, 3, 2, 1];
        let mut played = saved.clone();
        played.play(0).unwrap();
        assert_eq!(played.fresh(), saved);
        let view = played.view();
        assert_eq!(view["choices"][2]["warning"], "Shield breaks");
        assert_eq!(view["choices"][2]["enabled"], true);
        assert!(view["choices"][1].get("warning").is_none());
    }

    fn solved(variant: u8, choices: &[u8]) -> (Trial, Resolution) {
        let mut trial = Trial::new(variant);
        let mut last = None;
        for &choice in choices {
            last = Some(trial.play(choice).expect("a legal saved move"));
        }
        (trial, last.expect("at least one move"))
    }

    #[test]
    fn all_three_boards_have_multiple_safe_solutions_and_a_balanced_solution() {
        for variant in 0..3 {
            let mut solutions = std::collections::BTreeSet::new();
            let mut balanced = false;
            for code in 0..81u8 {
                let mut trial = Trial::new(variant);
                let mut sequence = Vec::new();
                let mut code = code;
                for _ in 0..MOVES_MOST {
                    let choice = code % 3;
                    code /= 3;
                    sequence.push(choice);
                    let Ok(result) = trial.play(choice) else {
                        break;
                    };
                    if result.won {
                        balanced |= result.balanced;
                        solutions.insert(sequence.clone());
                    }
                    if result.finished {
                        break;
                    }
                }
            }
            assert!(
                solutions.len() >= 2,
                "variant {variant} has more than one route"
            );
            assert!(
                balanced,
                "variant {variant} offers the disclosed balance reward"
            );
        }
    }

    #[test]
    fn preview_is_exact_for_every_reachable_board_and_legal_action() {
        let mut pending = (0..3).map(Trial::new).collect::<Vec<_>>();
        while let Some(trial) = pending.pop() {
            if trial.finished() {
                continue;
            }
            for preview in trial.choices().into_iter().filter(|choice| choice.enabled) {
                let mut next = trial.clone();
                let result = next.play(preview.choice).unwrap();
                assert_eq!(
                    (next.light, next.ward, next.lantern),
                    (
                        preview.light_after,
                        preview.ward_after,
                        preview.lantern_after
                    )
                );
                assert!(next.moves <= MOVES_MOST);
                assert!(next.light <= LIGHT_MOST && next.ward <= WARD_MOST);
                assert!(next.lantern <= LANTERN_GOAL);
                if !result.finished {
                    pending.push(next);
                }
            }
        }
    }

    #[test]
    fn ordinary_and_balanced_success_are_different_disclosed_rewards() {
        let (_, ordinary) = solved(0, &[1, 2, 2]);
        assert!(ordinary.won && !ordinary.balanced);
        assert_eq!(ordinary.xp, Some(WON_XP));
        let (_, balanced) = solved(0, &[1, 1, 2, 2]);
        assert!(balanced.won && balanced.balanced);
        assert_eq!(balanced.xp, Some(WON_XP + BALANCED_XP));
    }

    #[test]
    fn lighting_a_lantern_does_not_ignore_a_wave_that_breaks_its_wall() {
        let (trial, result) = solved(0, &[2, 2]);
        assert_eq!(trial.lantern, LANTERN_GOAL);
        assert_eq!(trial.ward, 0);
        assert!(!result.won && result.finished);
        assert_eq!(result.xp, Some(ATTEMPT_XP));
    }

    #[test]
    fn a_failed_attempt_never_creates_a_repeatable_payment() {
        let (mut trial, result) = solved(0, &[0, 1, 1, 1]);
        assert!(!result.won && result.finished);
        assert_eq!(result.xp, Some(ATTEMPT_XP));
        let saved = trial.clone();
        for choice in 0..=u8::MAX {
            assert_eq!(trial.play(choice), Err(Refused::Finished));
            assert_eq!(trial, saved);
        }
    }

    #[test]
    fn leaving_before_or_after_play_is_optional_and_has_no_xp() {
        for before in [vec![], vec![1]] {
            let mut trial = Trial::new(0);
            for choice in before {
                trial.play(choice).unwrap();
            }
            let board = (trial.light, trial.ward, trial.lantern, trial.moves);
            let result = trial.play(3).unwrap();
            assert_eq!(result.xp, Some(0));
            assert!(!result.won && result.finished);
            assert_eq!(trial.outcome, Outcome::Left);
            assert_eq!((trial.light, trial.ward, trial.lantern, trial.moves), board);
        }
    }

    #[test]
    fn invalid_or_empty_actions_do_not_advance_the_trial() {
        let mut trial = Trial::new(1);
        let before = trial.clone();
        assert_eq!(trial.play(2), Err(Refused::Unavailable));
        for choice in 4..=u8::MAX {
            assert_eq!(trial.play(choice), Err(Refused::NoSuchChoice));
        }
        assert_eq!(trial, before);
        assert!(!trial.choices()[2].enabled);
    }

    #[test]
    fn reloading_mid_trial_preserves_every_future_move_and_reward() {
        for variant in 0..3 {
            let mut original = Trial::new(variant);
            original.play(1).unwrap();
            let json = serde_json::to_value(&original).unwrap();
            let mut restored: Trial = serde_json::from_value(json).unwrap();
            assert_eq!(original.view(), restored.view());
            for choice in [0, 2, 2] {
                assert_eq!(original.play(choice), restored.play(choice));
                assert_eq!(original, restored);
            }
        }
    }

    #[test]
    fn all_view_choices_and_unlocks_have_stable_identifiers() {
        for (variant, path, item) in [
            (0, "mercy", "mercy-vessel"),
            (1, "severity", "boundary-seal"),
            (2, "middle", "fate-spindle"),
        ] {
            let trial = Trial::new(variant);
            let view = trial.view();
            assert_eq!(view["path"], path);
            assert_eq!(view["unlock"], item);
            assert_eq!(view["choices"].as_array().unwrap().len(), 4);
            assert_eq!(view["pulses"].as_array().unwrap().len(), 4);
            for (index, choice) in view["choices"].as_array().unwrap().iter().enumerate() {
                assert_eq!(choice["choice"], index);
                assert_eq!(choice["title"], choice["label"]);
            }
        }
    }

    #[test]
    fn terminal_reward_copy_survives_reload_without_ephemeral_response_awards() {
        for (choices, amount, gear) in [
            (vec![1, 2, 2], "8 XP earned", true),
            (vec![1, 1, 2, 2], "12 XP earned", true),
            (vec![2, 2], "2 XP earned", false),
            (vec![3], "0 XP", false),
        ] {
            let (trial, _) = solved(0, &choices);
            let restored: Trial =
                serde_json::from_value(serde_json::to_value(&trial).unwrap()).unwrap();
            let view = restored.view();
            let reward = view["reward"].as_str().unwrap();
            assert!(reward.contains(amount), "{reward}");
            assert_eq!(
                reward.contains("Mercy Vessel is available for future journeys"),
                gear
            );
            assert_eq!(trial.view()["reward"], restored.view()["reward"]);
        }
    }
}
