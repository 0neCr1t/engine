use crate::choices::{Choice, Choices, MoveCategory, MOVES};
use crate::define_enum_with_from_str;
use crate::engine::abilities::Abilities;
use crate::engine::items::Items;
use crate::engine::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::instruction::{
    BoostInstruction, ChangeVolatileStatusDurationInstruction, EnableMoveInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions,
};
use crate::pokemon::PokemonName;
use std::fmt;
use std::ops::{Index, IndexMut};
use std::str::FromStr;

#[cfg(feature = "doubles")]
use crate::engine::state::SlotTarget;
#[cfg(feature = "doubles")]
pub use slots::{ActiveSlot, BattlePosition, DOUBLES_SIDE_FIELDS, SINGLES_SIDE_FIELDS};

#[cfg(not(any(feature = "gen1", feature = "gen2")))]
pub(crate) fn reset_yawn_duration(
    duration: &mut i8,
    side_ref: SideReference,
    instructions: &mut Vec<Instruction>,
) {
    reset_volatile_duration(
        duration,
        PokemonVolatileStatus::YAWN,
        side_ref,
        instructions,
    );
}

fn reset_volatile_duration(
    duration: &mut i8,
    volatile_status: PokemonVolatileStatus,
    side_ref: SideReference,
    instructions: &mut Vec<Instruction>,
) {
    let mut remaining = -i16::from(*duration);
    loop {
        let amount = remaining.clamp(-127, 127) as i8;
        instructions.push(Instruction::ChangeVolatileStatusDuration(
            ChangeVolatileStatusDurationInstruction {
                side_ref,
                volatile_status,
                amount,
            },
        ));
        *duration += amount;
        remaining -= i16::from(amount);
        if remaining == 0 {
            break;
        }
    }
}

const MAX_CONFUSION_ATTEMPTS: i8 = 5;

pub(crate) fn reset_confusion_duration(
    duration: &mut i8,
    side_ref: SideReference,
    instructions: &mut Vec<Instruction>,
) {
    if *duration != 0 {
        reset_volatile_duration(
            duration,
            PokemonVolatileStatus::CONFUSION,
            side_ref,
            instructions,
        );
    }
}

#[cfg(not(feature = "champions"))]
pub const DEFAULT_EVS: (u8, u8, u8, u8, u8, u8) = (85, 85, 85, 85, 85, 85);

#[cfg(feature = "champions")]
pub const DEFAULT_EVS: (u8, u8, u8, u8, u8, u8) = (11, 11, 11, 11, 11, 11);

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum SideReference {
    SideOne,
    SideTwo,
}
impl SideReference {
    pub fn get_other_side(&self) -> SideReference {
        match self {
            SideReference::SideOne => SideReference::SideTwo,
            SideReference::SideTwo => SideReference::SideOne,
        }
    }
}

#[derive(Debug, Eq, PartialEq, Hash, Copy, Clone)]
pub enum PokemonSideCondition {
    AuroraVeil,
    CraftyShield,
    HealingWish,
    LightScreen,
    LuckyChant,
    LunarDance,
    MatBlock,
    Mist,
    Protect,
    QuickGuard,
    Reflect,
    Safeguard,
    Spikes,
    Stealthrock,
    StickyWeb,
    Tailwind,
    ToxicCount,
    ToxicSpikes,
    WideGuard,
    #[cfg(feature = "doubles")]
    AllySwitchStreak,
    #[cfg(feature = "doubles")]
    LastFaint,
    #[cfg(feature = "doubles")]
    LeechSeedSource,
    #[cfg(feature = "doubles")]
    SyrupBombTurns,
    #[cfg(feature = "doubles")]
    SyrupBombSource,
    #[cfg(feature = "doubles")]
    OctolockSource,
    #[cfg(feature = "doubles")]
    ResidualSwitch,
    #[cfg(feature = "doubles")]
    FutureStrikeTurns(u8),
    #[cfg(feature = "doubles")]
    FutureStrikeSource(u8),
    #[cfg(feature = "doubles")]
    SlotHealingWish(u8),
    #[cfg(feature = "doubles")]
    SlotLunarDance(u8),
    #[cfg(feature = "doubles")]
    BoosterActivated,
    #[cfg(feature = "doubles")]
    HarvestBerry(PokemonIndex),
    #[cfg(feature = "doubles")]
    TrapSource,
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum LastUsedMove {
    Move(PokemonMoveIndex),
    Switch(PokemonIndex),
    None,
    Attempted,
}
impl LastUsedMove {
    #[cfg(not(any(feature = "gen1", feature = "gen2")))]
    pub(crate) fn has_attempted_move(self) -> bool {
        matches!(self, Self::Move(_) | Self::Attempted)
    }

    pub fn serialize(&self) -> String {
        match self {
            LastUsedMove::Move(move_index) => format!("move:{}", move_index.serialize()),
            LastUsedMove::Switch(pkmn_index) => format!("switch:{}", pkmn_index.serialize()),
            LastUsedMove::None => "move:none".to_string(),
            LastUsedMove::Attempted => "move:none;attempted".to_string(),
        }
    }
    pub fn deserialize(serialized: &str) -> LastUsedMove {
        let split: Vec<&str> = serialized.split(":").collect();
        match split[0] {
            "move" => {
                if split[1] == "none;attempted" {
                    LastUsedMove::Attempted
                } else if split[1] == "none" {
                    LastUsedMove::None
                } else {
                    LastUsedMove::Move(PokemonMoveIndex::deserialize(split[1]))
                }
            }
            "switch" => LastUsedMove::Switch(PokemonIndex::deserialize(split[1])),
            _ => panic!("Invalid LastUsedMove: {}", serialized),
        }
    }
}

#[derive(Debug, Copy, PartialEq, Clone, Eq, Hash)]
pub enum PokemonMoveIndex {
    M0,
    M1,
    M2,
    M3,
}
impl PokemonMoveIndex {
    const ALL: [PokemonMoveIndex; 4] = [
        PokemonMoveIndex::M0,
        PokemonMoveIndex::M1,
        PokemonMoveIndex::M2,
        PokemonMoveIndex::M3,
    ];

    pub fn serialize(&self) -> String {
        match self {
            PokemonMoveIndex::M0 => "0".to_string(),
            PokemonMoveIndex::M1 => "1".to_string(),
            PokemonMoveIndex::M2 => "2".to_string(),
            PokemonMoveIndex::M3 => "3".to_string(),
        }
    }
    pub fn deserialize(serialized: &str) -> PokemonMoveIndex {
        match serialized {
            "0" => PokemonMoveIndex::M0,
            "1" => PokemonMoveIndex::M1,
            "2" => PokemonMoveIndex::M2,
            "3" => PokemonMoveIndex::M3,
            _ => panic!("Invalid PokemonMoveIndex: {}", serialized),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum PokemonBoostableStat {
    Attack,
    Defense,
    SpecialAttack,
    SpecialDefense,
    Speed,
    Evasion,
    Accuracy,
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, PartialEq, Copy, Clone)]
    PokemonStatus {
        NONE,
        BURN,
        SLEEP,
        FREEZE,
        PARALYZE,
        POISON,
        TOXIC,
    }
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, PartialEq, Copy, Clone)]
    SideMovesFirst {
        SideOne,
        SideTwo,
        SpeedTie
    }
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, PartialEq, Clone)]
    PokemonNature {
        HARDY,
        LONELY,
        ADAMANT,
        NAUGHTY,
        BRAVE,
        BOLD,
        DOCILE,
        IMPISH,
        LAX,
        RELAXED,
        MODEST,
        MILD,
        BASHFUL,
        RASH,
        QUIET,
        CALM,
        GENTLE,
        CAREFUL,
        QUIRKY,
        SASSY,
        TIMID,
        HASTY,
        JOLLY,
        NAIVE,
        SERIOUS
    }
}

impl PokemonVolatileStatus {
    #[inline(always)]
    pub fn bit(self) -> u128 {
        debug_assert!(
            (self as u8) < 128,
            "PokemonVolatileStatus variant index exceeds u128 bit width"
        );
        1u128 << (self as u8)
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct VolatileStatusBitset(pub u128);

impl VolatileStatusBitset {
    #[inline(always)]
    pub fn contains(&self, vs: &PokemonVolatileStatus) -> bool {
        self.0 & vs.bit() != 0
    }

    #[inline(always)]
    pub fn insert(&mut self, vs: PokemonVolatileStatus) {
        self.0 |= vs.bit();
    }

    #[inline(always)]
    pub fn remove(&mut self, vs: &PokemonVolatileStatus) {
        self.0 &= !vs.bit();
    }

    #[inline(always)]
    pub fn remove_with_check(&mut self, vs: &PokemonVolatileStatus) -> bool {
        if !self.contains(vs) {
            return false;
        }
        self.0 &= !vs.bit();
        true
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    pub fn serialize(&self) -> String {
        let mut vs_string = String::new();
        let mut remaining = self.0;
        while remaining != 0 {
            let bit_index = remaining.trailing_zeros() as u8;
            let vs = PokemonVolatileStatus::from(bit_index);
            vs_string.push_str(&vs.to_string());
            vs_string.push_str(":");
            remaining &= remaining - 1;
        }
        vs_string
    }

    pub fn retain<F: FnMut(&PokemonVolatileStatus) -> bool>(&mut self, f: &mut F) {
        let mut remaining = self.0;
        while remaining != 0 {
            let bit_index = remaining.trailing_zeros() as u8;
            let vs = PokemonVolatileStatus::from(bit_index);
            if !f(&vs) {
                self.0 &= !(1u128 << bit_index);
            }
            remaining &= remaining - 1;
        }
    }
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, Clone, Copy, PartialEq)]
    PokemonType {
        NORMAL,
        FIRE,
        WATER,
        ELECTRIC,
        GRASS,
        ICE,
        FIGHTING,
        POISON,
        GROUND,
        FLYING,
        PSYCHIC,
        BUG,
        ROCK,
        GHOST,
        DRAGON,
        DARK,
        STEEL,
        FAIRY,
        STELLAR,
        TYPELESS,
    },
    default = TYPELESS
}

impl Index<&PokemonMoveIndex> for PokemonMoves {
    type Output = Move;

    fn index(&self, index: &PokemonMoveIndex) -> &Self::Output {
        match index {
            PokemonMoveIndex::M0 => &self.m0,
            PokemonMoveIndex::M1 => &self.m1,
            PokemonMoveIndex::M2 => &self.m2,
            PokemonMoveIndex::M3 => &self.m3,
        }
    }
}

impl IndexMut<&PokemonMoveIndex> for PokemonMoves {
    fn index_mut(&mut self, index: &PokemonMoveIndex) -> &mut Self::Output {
        match index {
            PokemonMoveIndex::M0 => &mut self.m0,
            PokemonMoveIndex::M1 => &mut self.m1,
            PokemonMoveIndex::M2 => &mut self.m2,
            PokemonMoveIndex::M3 => &mut self.m3,
        }
    }
}

pub struct PokemonMoveIterator<'a> {
    pub pokemon_move: &'a PokemonMoves,
    pub pokemon_move_index: PokemonMoveIndex,
    pub index: usize,
}

impl<'a> Iterator for PokemonMoveIterator<'a> {
    type Item = &'a Move;

    fn next(&mut self) -> Option<Self::Item> {
        match self.index {
            0 => {
                self.index += 1;
                self.pokemon_move_index = PokemonMoveIndex::M0;
                Some(&self.pokemon_move.m0)
            }
            1 => {
                self.index += 1;
                self.pokemon_move_index = PokemonMoveIndex::M1;
                Some(&self.pokemon_move.m1)
            }
            2 => {
                self.index += 1;
                self.pokemon_move_index = PokemonMoveIndex::M2;
                Some(&self.pokemon_move.m2)
            }
            3 => {
                self.index += 1;
                self.pokemon_move_index = PokemonMoveIndex::M3;
                Some(&self.pokemon_move.m3)
            }
            _ => None,
        }
    }
}

impl PokemonMoves {
    pub fn each_mut(&mut self) -> [&mut Move; 4] {
        [&mut self.m0, &mut self.m1, &mut self.m2, &mut self.m3]
    }
}

impl<'a> IntoIterator for &'a PokemonMoves {
    type Item = &'a Move;
    type IntoIter = PokemonMoveIterator<'a>;

    fn into_iter(self) -> Self::IntoIter {
        PokemonMoveIterator {
            pokemon_move: &self,
            pokemon_move_index: PokemonMoveIndex::M0,
            index: 0,
        }
    }
}

#[derive(Debug, Copy, PartialEq, Clone, Eq, Hash)]
#[repr(u8)]
pub enum PokemonIndex {
    P0,
    P1,
    P2,
    P3,
    P4,
    P5,
}
impl PokemonIndex {
    pub fn serialize(&self) -> String {
        match self {
            PokemonIndex::P0 => "0".to_string(),
            PokemonIndex::P1 => "1".to_string(),
            PokemonIndex::P2 => "2".to_string(),
            PokemonIndex::P3 => "3".to_string(),
            PokemonIndex::P4 => "4".to_string(),
            PokemonIndex::P5 => "5".to_string(),
        }
    }
    pub fn deserialize(serialized: &str) -> PokemonIndex {
        match serialized {
            "0" => PokemonIndex::P0,
            "1" => PokemonIndex::P1,
            "2" => PokemonIndex::P2,
            "3" => PokemonIndex::P3,
            "4" => PokemonIndex::P4,
            "5" => PokemonIndex::P5,
            _ => panic!("Invalid PokemonIndex: {}", serialized),
        }
    }
}

pub fn pokemon_index_iter() -> PokemonIndexIterator {
    PokemonIndexIterator { index: 0 }
}

pub struct PokemonIndexIterator {
    index: usize,
}

impl Iterator for PokemonIndexIterator {
    type Item = PokemonIndex;

    fn next(&mut self) -> Option<Self::Item> {
        match self.index {
            0 => {
                self.index += 1;
                Some(PokemonIndex::P0)
            }
            1 => {
                self.index += 1;
                Some(PokemonIndex::P1)
            }
            2 => {
                self.index += 1;
                Some(PokemonIndex::P2)
            }
            3 => {
                self.index += 1;
                Some(PokemonIndex::P3)
            }
            4 => {
                self.index += 1;
                Some(PokemonIndex::P4)
            }
            5 => {
                self.index += 1;
                Some(PokemonIndex::P5)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SidePokemon {
    pub pkmn: [Pokemon; 6],
}

impl<'a> IntoIterator for &'a SidePokemon {
    type Item = &'a Pokemon;
    type IntoIter = SidePokemonIterator<'a>;

    fn into_iter(self) -> Self::IntoIter {
        SidePokemonIterator {
            side_pokemon: &self,
            pokemon_index: PokemonIndex::P0,
            index: 0,
        }
    }
}

pub struct SidePokemonIterator<'a> {
    pub side_pokemon: &'a SidePokemon,
    pub pokemon_index: PokemonIndex,
    pub index: usize,
}

impl<'a> Iterator for SidePokemonIterator<'a> {
    type Item = &'a Pokemon;

    fn next(&mut self) -> Option<Self::Item> {
        match self.index {
            0 => {
                self.index += 1;
                self.pokemon_index = PokemonIndex::P0;
                Some(&self.side_pokemon.pkmn[0])
            }
            1 => {
                self.index += 1;
                self.pokemon_index = PokemonIndex::P1;
                Some(&self.side_pokemon.pkmn[1])
            }
            2 => {
                self.index += 1;
                self.pokemon_index = PokemonIndex::P2;
                Some(&self.side_pokemon.pkmn[2])
            }
            3 => {
                self.index += 1;
                self.pokemon_index = PokemonIndex::P3;
                Some(&self.side_pokemon.pkmn[3])
            }
            4 => {
                self.index += 1;
                self.pokemon_index = PokemonIndex::P4;
                Some(&self.side_pokemon.pkmn[4])
            }
            5 => {
                self.index += 1;
                self.pokemon_index = PokemonIndex::P5;
                Some(&self.side_pokemon.pkmn[5])
            }
            _ => None,
        }
    }
}

impl Index<PokemonIndex> for SidePokemon {
    type Output = Pokemon;

    fn index(&self, index: PokemonIndex) -> &Self::Output {
        &self.pkmn[index as usize]
    }
}

impl Index<&PokemonIndex> for SidePokemon {
    type Output = Pokemon;

    fn index(&self, index: &PokemonIndex) -> &Self::Output {
        &self.pkmn[*index as usize]
    }
}

impl IndexMut<PokemonIndex> for SidePokemon {
    fn index_mut(&mut self, index: PokemonIndex) -> &mut Self::Output {
        &mut self.pkmn[index as usize]
    }
}

impl Default for Side {
    fn default() -> Side {
        Side {
            active_index: PokemonIndex::P0,
            baton_passing: false,
            shed_tailing: false,
            pokemon: SidePokemon {
                pkmn: [
                    Pokemon::default(),
                    Pokemon::default(),
                    Pokemon::default(),
                    Pokemon::default(),
                    Pokemon::default(),
                    Pokemon::default(),
                ],
            },
            substitute_health: 0,
            attack_boost: 0,
            defense_boost: 0,
            special_attack_boost: 0,
            special_defense_boost: 0,
            speed_boost: 0,
            accuracy_boost: 0,
            side_conditions: SideConditions {
                ..Default::default()
            },
            volatile_status_durations: VolatileStatusDurations::default(),
            volatile_statuses: VolatileStatusBitset::default(),
            wish: (0, 0),
            future_sight: (0, PokemonIndex::P0),
            force_switch: false,
            slow_uturn_move: false,
            force_trapped: false,
            last_used_move: LastUsedMove::None,
            damage_dealt: DamageDealt::default(),
            switch_out_move_second_saved_move: Choices::NONE,
            evasion_boost: 0,
            #[cfg(feature = "doubles")]
            slot_b: None,
            #[cfg(feature = "doubles")]
            saved_move_target: SlotTarget::None,
            #[cfg(feature = "doubles")]
            doubles_effects: DoublesSideEffects::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Move {
    pub id: Choices,
    pub disabled: bool,
    pub pp: i8,
    pub choice: Choice,
}
impl Move {
    pub fn serialize(&self) -> String {
        format!("{:?};{};{}", self.id, self.disabled, self.pp)
    }
    pub fn deserialize(serialized: &str) -> Move {
        let split: Vec<&str> = serialized.split(";").collect();
        Move {
            id: Choices::from_str(split[0]).unwrap(),
            disabled: split[1].parse::<bool>().unwrap(),
            pp: split[2].parse::<i8>().unwrap(),
            choice: MOVES
                .get(&Choices::from_str(split[0]).unwrap())
                .unwrap()
                .to_owned(),
        }
    }
}
impl Default for Move {
    fn default() -> Move {
        Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            choice: Choice::default(),
        }
    }
}

#[cfg(feature = "doubles")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReceivedHit {
    pub source_slot: u8,
    pub recipient_index: PokemonIndex,
    pub amount: i16,
}

#[cfg(feature = "doubles")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageReceived {
    pub physical: Option<ReceivedHit>,
    pub special: Option<ReceivedHit>,
    pub latest: MoveCategory,
}

#[cfg(feature = "doubles")]
impl DamageReceived {
    const HP_MASK: u16 = (1 << 11) - 1;
    const SPECIAL_LATEST: u16 = 1 << 15;

    fn encode_hit(hit: Option<ReceivedHit>) -> u16 {
        hit.map_or(0, |hit| {
            (hit.amount as u16 & Self::HP_MASK)
                | (((hit.recipient_index as u16) + 1) << 11)
                | (u16::from(hit.source_slot) << 14)
        })
    }

    fn decode_hit(bits: u16) -> Option<ReceivedHit> {
        let amount = (bits & Self::HP_MASK) as i16;
        let recipient_index = match (bits >> 11) & 7 {
            1 => PokemonIndex::P0,
            2 => PokemonIndex::P1,
            3 => PokemonIndex::P2,
            4 => PokemonIndex::P3,
            5 => PokemonIndex::P4,
            6 => PokemonIndex::P5,
            _ => return None,
        };
        Some(ReceivedHit {
            recipient_index,
            source_slot: ((bits >> 14) & 1) as u8,
            amount,
        })
    }

    fn encoded(self) -> [u16; 2] {
        let latest = if self.latest == MoveCategory::Special {
            Self::SPECIAL_LATEST
        } else {
            0
        };
        [
            Self::encode_hit(self.physical),
            Self::encode_hit(self.special) | latest,
        ]
    }

    pub(crate) fn difference(self, other: Self) -> [u16; 2] {
        let [physical, special] = self.encoded();
        let [other_physical, other_special] = other.encoded();
        [physical ^ other_physical, special ^ other_special]
    }

    fn apply_difference(&mut self, [physical_change, special_change]: [u16; 2]) {
        let [physical, special] = self.encoded();
        let special = special ^ special_change;
        self.physical = Self::decode_hit(physical ^ physical_change);
        self.special = Self::decode_hit(special);
        self.latest = if special & Self::SPECIAL_LATEST == 0 {
            MoveCategory::Physical
        } else {
            MoveCategory::Special
        };
    }
}

#[cfg(feature = "doubles")]
impl Default for DamageReceived {
    fn default() -> Self {
        Self {
            physical: None,
            special: None,
            latest: MoveCategory::Physical,
        }
    }
}

#[cfg(feature = "doubles")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DoublesOccupantEffects {
    pub leech_seed_source: i8,
    pub syrup_bomb_turns: i8,
    pub syrup_bomb_source: i8,
    pub octolock_source: i8,
    pub booster_activated: bool,
}

#[cfg(feature = "doubles")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DoublesSideEffects {
    pub last_faint: bool,
    pub residual_switch: bool,
    pub harvest_berries: [i8; 6],
    pub healing_wish: [bool; 2],
    pub lunar_dance: [bool; 2],
    pub future_strike_turns: [i8; 2],
    pub future_strike_source: [i8; 2],
}

#[derive(Debug, Clone)]
pub struct DamageDealt {
    #[cfg(feature = "doubles")]
    pub received: DamageReceived,
    #[cfg(feature = "doubles")]
    pub occupant_effects: DoublesOccupantEffects,
    pub damage: i16,
    pub move_category: MoveCategory,
    pub hit_substitute: bool,
}

impl Default for DamageDealt {
    fn default() -> DamageDealt {
        DamageDealt {
            #[cfg(feature = "doubles")]
            received: DamageReceived::default(),
            #[cfg(feature = "doubles")]
            occupant_effects: DoublesOccupantEffects::default(),
            damage: 0,
            move_category: MoveCategory::Physical,
            hit_substitute: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PokemonMoves {
    pub m0: Move,
    pub m1: Move,
    pub m2: Move,
    pub m3: Move,
}

#[derive(Debug, PartialEq, Clone)]
pub struct SideConditions {
    pub aurora_veil: i8,
    pub crafty_shield: i8,
    pub healing_wish: i8,
    pub light_screen: i8,
    pub lucky_chant: i8,
    pub lunar_dance: i8,
    pub mat_block: i8,
    pub mist: i8,
    pub protect: i8,
    pub quick_guard: i8,
    pub reflect: i8,
    pub safeguard: i8,
    pub spikes: i8,
    pub stealth_rock: i8,
    pub sticky_web: i8,
    pub tailwind: i8,
    pub toxic_count: i8,
    pub toxic_spikes: i8,
    pub wide_guard: i8,
}
impl SideConditions {
    pub fn pprint(&self) -> String {
        let conditions = [
            ("aurora_veil", self.aurora_veil),
            ("crafty_shield", self.crafty_shield),
            ("healing_wish", self.healing_wish),
            ("light_screen", self.light_screen),
            ("lucky_chant", self.lucky_chant),
            ("lunar_dance", self.lunar_dance),
            ("mat_block", self.mat_block),
            ("mist", self.mist),
            ("protect", self.protect),
            ("quick_guard", self.quick_guard),
            ("reflect", self.reflect),
            ("safeguard", self.safeguard),
            ("spikes", self.spikes),
            ("stealth_rock", self.stealth_rock),
            ("sticky_web", self.sticky_web),
            ("tailwind", self.tailwind),
            ("toxic_count", self.toxic_count),
            ("toxic_spikes", self.toxic_spikes),
            ("wide_guard", self.wide_guard),
        ];

        let mut output = String::new();
        for (name, value) in conditions {
            if value != 0 {
                output.push_str(&format!("\n  {}: {}", name, value));
            }
        }
        if output.is_empty() {
            return "none".to_string();
        }
        output
    }
    pub fn serialize(&self) -> String {
        format!(
            "{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}",
            self.aurora_veil,
            self.crafty_shield,
            self.healing_wish,
            self.light_screen,
            self.lucky_chant,
            self.lunar_dance,
            self.mat_block,
            self.mist,
            self.protect,
            self.quick_guard,
            self.reflect,
            self.safeguard,
            self.spikes,
            self.stealth_rock,
            self.sticky_web,
            self.tailwind,
            self.toxic_count,
            self.toxic_spikes,
            self.wide_guard,
        )
    }
    pub fn deserialize(serialized: &str) -> SideConditions {
        let split: Vec<&str> = serialized.split(";").collect();
        SideConditions {
            aurora_veil: split[0].parse::<i8>().unwrap(),
            crafty_shield: split[1].parse::<i8>().unwrap(),
            healing_wish: split[2].parse::<i8>().unwrap(),
            light_screen: split[3].parse::<i8>().unwrap(),
            lucky_chant: split[4].parse::<i8>().unwrap(),
            lunar_dance: split[5].parse::<i8>().unwrap(),
            mat_block: split[6].parse::<i8>().unwrap(),
            mist: split[7].parse::<i8>().unwrap(),
            protect: split[8].parse::<i8>().unwrap(),
            quick_guard: split[9].parse::<i8>().unwrap(),
            reflect: split[10].parse::<i8>().unwrap(),
            safeguard: split[11].parse::<i8>().unwrap(),
            spikes: split[12].parse::<i8>().unwrap(),
            stealth_rock: split[13].parse::<i8>().unwrap(),
            sticky_web: split[14].parse::<i8>().unwrap(),
            tailwind: split[15].parse::<i8>().unwrap(),
            toxic_count: split[16].parse::<i8>().unwrap(),
            toxic_spikes: split[17].parse::<i8>().unwrap(),
            wide_guard: split[18].parse::<i8>().unwrap(),
        }
    }
}
impl Default for SideConditions {
    fn default() -> SideConditions {
        SideConditions {
            aurora_veil: 0,
            crafty_shield: 0,
            healing_wish: 0,
            light_screen: 0,
            lucky_chant: 0,
            lunar_dance: 0,
            mat_block: 0,
            mist: 0,
            protect: 0,
            quick_guard: 0,
            reflect: 0,
            safeguard: 0,
            spikes: 0,
            stealth_rock: 0,
            sticky_web: 0,
            tailwind: 0,
            toxic_count: 0,
            toxic_spikes: 0,
            wide_guard: 0,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct StateWeather {
    pub weather_type: Weather,
    pub turns_remaining: i8,
}
impl StateWeather {
    pub fn serialize(&self) -> String {
        format!("{:?};{}", self.weather_type, self.turns_remaining)
    }
    pub fn deserialize(serialized: &str) -> StateWeather {
        let split: Vec<&str> = serialized.split(";").collect();
        StateWeather {
            weather_type: Weather::from_str(split[0]).unwrap(),
            turns_remaining: split[1].parse::<i8>().unwrap(),
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct StateTerrain {
    pub terrain_type: Terrain,
    pub turns_remaining: i8,
}
impl StateTerrain {
    pub fn serialize(&self) -> String {
        format!("{:?};{}", self.terrain_type, self.turns_remaining)
    }
    pub fn deserialize(serialized: &str) -> StateTerrain {
        let split: Vec<&str> = serialized.split(";").collect();
        StateTerrain {
            terrain_type: Terrain::from_str(split[0]).unwrap(),
            turns_remaining: split[1].parse::<i8>().unwrap(),
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct StateTrickRoom {
    pub active: bool,
    pub turns_remaining: i8,
}
impl StateTrickRoom {
    pub fn serialize(&self) -> String {
        format!("{};{}", self.active, self.turns_remaining)
    }
    pub fn deserialize(serialized: &str) -> StateTrickRoom {
        let split: Vec<&str> = serialized.split(";").collect();
        StateTrickRoom {
            active: split[0].parse::<bool>().unwrap(),
            turns_remaining: split[1].parse::<i8>().unwrap(),
        }
    }
}

pub(crate) const DISABLE_TIMER: usize = 0;
pub(crate) const TRAP_SOURCE: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialTrapLock {
    pub move_index: PokemonMoveIndex,
    pub uses: i8,
    pub damage: i16,
}

impl PartialTrapLock {
    pub fn try_from_values(
        move_slot: i16,
        uses: i16,
        damage: i16,
    ) -> Result<PartialTrapLock, String> {
        if !cfg!(feature = "gen1")
            || !(0..=3).contains(&move_slot)
            || !(1..=4).contains(&uses)
            || damage < 0
        {
            return Err(format!(
                "invalid partial trap lock: {move_slot}:{uses}:{damage}"
            ));
        }
        Ok(PartialTrapLock {
            move_index: PokemonMoveIndex::ALL[move_slot as usize],
            uses: uses as i8,
            damage,
        })
    }

    #[cfg(feature = "gen1")]
    pub(crate) fn pack(lock: Option<PartialTrapLock>) -> (i8, i16) {
        lock.map_or((0, 0), |lock| {
            ((lock.move_index as i8) << 4 | lock.uses, lock.damage)
        })
    }

    #[cfg(feature = "gen1")]
    fn unpack(slot_and_uses: i8, damage: i16) -> Option<PartialTrapLock> {
        (slot_and_uses != 0).then(|| PartialTrapLock {
            move_index: PokemonMoveIndex::ALL[(slot_and_uses >> 4) as usize],
            uses: slot_and_uses & 15,
            damage,
        })
    }
}

#[derive(Clone)]
pub struct VolatileStatusDurations {
    pub confusion: i8,
    pub encore: i8,
    pub lockedmove: i8,
    pub slowstart: i8,
    pub taunt: i8,
    pub yawn: i8,
    pub timed: [i8; 7],
    pub partial_trap_lock: Option<PartialTrapLock>,
    #[cfg(feature = "doubles")]
    pub ally_switch_streak: i8,
    #[cfg(feature = "doubles")]
    pub last_move_target: SlotTarget,
}

impl fmt::Debug for VolatileStatusDurations {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut durations = formatter.debug_struct("VolatileStatusDurations");
        durations
            .field("confusion", &self.confusion)
            .field("encore", &self.encore)
            .field("lockedmove", &self.lockedmove)
            .field("slowstart", &self.slowstart)
            .field("taunt", &self.taunt)
            .field("yawn", &self.yawn)
            .field("timed", &self.timed);
        #[cfg(feature = "doubles")]
        durations
            .field("ally_switch_streak", &self.ally_switch_streak)
            .field("last_move_target", &self.last_move_target);
        if let Some(lock) = &self.partial_trap_lock {
            durations.field("partial_trap_lock", lock);
        }
        durations.finish()
    }
}

impl Default for VolatileStatusDurations {
    fn default() -> VolatileStatusDurations {
        VolatileStatusDurations {
            confusion: 0,
            encore: 0,
            lockedmove: 0,
            slowstart: 0,
            taunt: 0,
            yawn: 0,
            timed: [0; 7],
            partial_trap_lock: None,
            #[cfg(feature = "doubles")]
            ally_switch_streak: 0,
            #[cfg(feature = "doubles")]
            last_move_target: SlotTarget::None,
        }
    }
}

impl VolatileStatusDurations {
    pub fn pprint(&self) -> String {
        let durations = [
            ("confusion", self.confusion),
            ("encore", self.encore),
            ("lockedmove", self.lockedmove),
            ("slowstart", self.slowstart),
            ("taunt", self.taunt),
            ("yawn", self.yawn),
        ];

        let mut output = String::new();
        for (name, value) in durations {
            if value != 0 {
                output.push_str(&format!("\n  {}: {}", name, value));
            }
        }
        if output.is_empty() {
            return "none".to_string();
        }
        output
    }

    pub fn serialize(&self) -> String {
        let mut serialized = format!(
            "{};{};{};{};{};{}",
            self.confusion, self.encore, self.lockedmove, self.slowstart, self.taunt, self.yawn
        );
        #[cfg(feature = "doubles")]
        {
            if self.last_move_target != SlotTarget::None || self.ally_switch_streak != 0 {
                serialized.push(';');
                serialized.push_str(&self.ally_switch_streak.to_string());
            }
            if self.last_move_target != SlotTarget::None {
                serialized.push(';');
                serialized.push_str(&self.last_move_target.code().to_string());
            }
        }
        if self.timed != [0; 7] {
            serialized.push_str(";t");
            let count = TRAP_SOURCE + usize::from(self.timed[TRAP_SOURCE] != 0);
            for value in &self.timed[..count] {
                serialized.push(':');
                serialized.push_str(&value.to_string());
            }
        }
        if let Some(lock) = self.partial_trap_lock {
            serialized.push_str(&format!(
                ";p:{}:{}:{}",
                lock.move_index.serialize(),
                lock.uses,
                lock.damage
            ));
        }
        serialized
    }

    pub fn split_partial_trap_lock(
        serialized: &str,
    ) -> Result<(&str, Option<PartialTrapLock>), String> {
        if !cfg!(feature = "gen1") {
            return Ok((serialized, None));
        }
        let Some((base, suffix)) = serialized.split_once(";p:") else {
            return Ok((serialized, None));
        };
        let values: Option<Vec<i16>> = suffix.split(':').map(|part| part.parse().ok()).collect();
        match values.as_deref() {
            Some([move_slot, uses, damage]) => {
                PartialTrapLock::try_from_values(*move_slot, *uses, *damage)
                    .map(|lock| (base, Some(lock)))
            }
            _ => Err(format!("invalid partial trap lock: {suffix}")),
        }
    }

    pub fn valid_timers(timed: &[i8; 7]) -> bool {
        let disable = timed[DISABLE_TIMER];
        (disable == 0 || ((0..=3).contains(&(disable >> 4)) && (1..=8).contains(&(disable & 15))))
            && timed[DISABLE_TIMER + 1..TRAP_SOURCE]
                .iter()
                .all(|turns| (0..=8).contains(turns))
            && (0..=12).contains(&timed[TRAP_SOURCE])
    }

    pub fn split_timed(serialized: &str) -> Result<(&str, [i8; 7]), String> {
        let mut timed = [0; 7];
        let Some((base, suffix)) = serialized.split_once(";t:") else {
            return Ok((serialized, timed));
        };
        let mut parts = suffix.split(':');
        for (index, value) in timed.iter_mut().enumerate() {
            if index == TRAP_SOURCE && parts.clone().next().is_none() {
                break;
            }
            *value = parts
                .next()
                .and_then(|part| part.parse::<i8>().ok())
                .ok_or_else(|| format!("invalid timed volatiles: {suffix}"))?;
        }
        if parts.next().is_some() || !Self::valid_timers(&timed) {
            return Err(format!("invalid timed volatiles: {suffix}"));
        }
        Ok((base, timed))
    }

    pub fn deserialize(serialized: &str) -> VolatileStatusDurations {
        let (serialized, partial_trap_lock) = Self::split_partial_trap_lock(serialized).unwrap();
        let (serialized, timed) = Self::split_timed(serialized).unwrap();
        let split: Vec<&str> = serialized.split(";").collect();
        #[cfg(feature = "doubles")]
        let component = |index: usize| {
            split
                .get(index)
                .and_then(|value| value.parse::<i8>().ok())
                .unwrap_or_default()
        };
        VolatileStatusDurations {
            confusion: split[0].parse::<i8>().unwrap(),
            encore: split[1].parse::<i8>().unwrap(),
            lockedmove: split[2].parse::<i8>().unwrap(),
            slowstart: split[3].parse::<i8>().unwrap(),
            taunt: split[4].parse::<i8>().unwrap(),
            yawn: split[5].parse::<i8>().unwrap(),
            timed,
            partial_trap_lock,
            #[cfg(feature = "doubles")]
            ally_switch_streak: component(6),
            #[cfg(feature = "doubles")]
            last_move_target: SlotTarget::from_code(component(7)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pokemon {
    pub transform_original: Option<Box<TransformData>>,
    pub id: PokemonName,
    pub level: i8,
    pub types: (PokemonType, PokemonType),
    pub base_types: (PokemonType, PokemonType),
    pub hp: i16,
    pub maxhp: i16,
    pub ability: Abilities,
    pub base_ability: Abilities,
    pub item: Items,
    pub nature: PokemonNature,
    pub evs: (u8, u8, u8, u8, u8, u8),
    pub attack: i16,
    pub defense: i16,
    pub special_attack: i16,
    pub special_defense: i16,
    pub speed: i16,
    pub status: PokemonStatus,
    pub rest_turns: i8,
    pub sleep_turns: i8,
    pub weight_kg: f32,
    pub mega_evolved: bool,
    pub terastallized: bool,
    pub tera_type: PokemonType,
    pub moves: PokemonMoves,
}

impl Default for Pokemon {
    fn default() -> Pokemon {
        Pokemon {
            transform_original: None,
            id: PokemonName::NONE,
            level: 100,
            types: (PokemonType::NORMAL, PokemonType::TYPELESS),
            base_types: (PokemonType::NORMAL, PokemonType::TYPELESS),
            hp: 100,
            maxhp: 100,
            ability: Abilities::NONE,
            base_ability: Abilities::NONE,
            item: Items::NONE,
            nature: PokemonNature::SERIOUS,
            evs: DEFAULT_EVS,
            attack: 100,
            defense: 100,
            special_attack: 100,
            special_defense: 100,
            speed: 100,
            status: PokemonStatus::NONE,
            rest_turns: 0,
            sleep_turns: 0,
            weight_kg: 1.0,
            mega_evolved: false,
            terastallized: false,
            tera_type: PokemonType::NORMAL,
            moves: PokemonMoves {
                m0: Default::default(),
                m1: Default::default(),
                m2: Default::default(),
                m3: Default::default(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransformData {
    pub id: PokemonName,
    pub types: (PokemonType, PokemonType),
    pub ability: Abilities,
    pub attack: i16,
    pub defense: i16,
    pub special_attack: i16,
    pub special_defense: i16,
    pub speed: i16,
    pub weight_kg: f32,
    pub moves: PokemonMoves,
}

impl PartialEq for Move {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.disabled == other.disabled && self.pp == other.pp
    }
}

impl TransformData {
    fn to_pokemon(&self) -> Pokemon {
        let mut pokemon = Pokemon::default();
        pokemon.copy_transform_fields(self);
        pokemon
    }

    pub fn to_wire(&self) -> String {
        self.to_pokemon().serialize()
    }

    pub fn from_wire(serialized: &str) -> Self {
        assert_eq!(serialized.split(',').count(), 29, "transform snapshot");
        Self::from_pokemon(&Pokemon::deserialize(serialized))
    }

    pub fn from_pokemon(p: &Pokemon) -> Self {
        Self {
            id: p.id,
            types: p.types,
            ability: p.ability,
            attack: p.attack,
            defense: p.defense,
            special_attack: p.special_attack,
            special_defense: p.special_defense,
            speed: p.speed,
            weight_kg: p.weight_kg,
            moves: p.moves.clone(),
        }
    }

    pub fn copied(&self) -> Self {
        let mut copied = self.clone();
        for mv in copied.moves.each_mut() {
            if mv.id != Choices::NONE {
                mv.pp = copied_pp(mv.id);
                mv.disabled = false;
            }
        }
        copied
    }

    pub fn with_enabled_moves(&self) -> Self {
        let mut enabled = self.clone();
        for mv in enabled.moves.each_mut() {
            mv.disabled = false;
        }
        enabled
    }
}

fn copied_pp(id: Choices) -> i8 {
    match id {
        Choices::REVIVALBLESSING | Choices::SKETCH => 1,
        _ => 5,
    }
}

impl Pokemon {
    pub fn moves_with_original(&self) -> impl Iterator<Item = &Move> {
        let original = self.transform_original.iter().map(|data| &data.moves);
        original.chain(std::iter::once(&self.moves)).flatten()
    }

    pub fn copied_move_is_unused(&self, index: &PokemonMoveIndex) -> bool {
        let mv = &self.moves[index];
        self.transform_original.is_some() && (mv.id == Choices::NONE || mv.pp == copied_pp(mv.id))
    }

    pub fn copy_transform_fields(&mut self, source: &TransformData) {
        self.id = source.id;
        self.types = source.types;
        self.ability = source.ability;
        self.attack = source.attack;
        self.defense = source.defense;
        self.special_attack = source.special_attack;
        self.special_defense = source.special_defense;
        self.speed = source.speed;
        self.weight_kg = source.weight_kg;
        self.moves = source.moves.clone();
    }

    pub fn transform_data(&self) -> TransformData {
        TransformData::from_pokemon(self)
    }

    pub fn replace_move(&mut self, move_index: PokemonMoveIndex, new_move_name: Choices) {
        self.moves[&move_index].choice = MOVES.get(&new_move_name).unwrap().to_owned();
        self.moves[&move_index].id = new_move_name;
    }
    pub fn get_sleep_talk_choices(&self) -> Vec<Choice> {
        let mut vec = Vec::with_capacity(4);
        for p in self.moves.into_iter() {
            if p.id != Choices::SLEEPTALK && p.id != Choices::NONE {
                vec.push(p.choice.clone());
            }
        }
        vec
    }

    fn pprint_stats(&self) -> String {
        format!(
            "atk:{} def:{} spa:{} spd:{} spe:{}",
            self.attack, self.defense, self.special_attack, self.special_defense, self.speed
        )
    }
    pub fn pprint_concise(&self) -> String {
        format!("{}:{}/{}", self.id, self.hp, self.maxhp)
    }
    pub fn pprint_verbose(&self) -> String {
        let moves: Vec<String> = self
            .moves
            .into_iter()
            .map(|m| format!("{:?}", m.id).to_lowercase())
            .filter(|x| x != "none")
            .collect();
        format!(
            "\n  Name: {}\n  HP: {}/{}\n  Status: {:?}\n  Ability: {:?}\n  Item: {:?}\n  Stats: {}\n  Moves: {}",
            self.id,
            self.hp,
            self.maxhp,
            self.status,
            self.ability,
            self.item,
            self.pprint_stats(),
            moves.join(", ")
        )
    }
}

impl Pokemon {
    pub fn serialize(&self) -> String {
        let evs_str = format!(
            "{};{};{};{};{};{}",
            self.evs.0, self.evs.1, self.evs.2, self.evs.3, self.evs.4, self.evs.5
        );
        let serialized = format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            self.id,
            self.level,
            self.types.0.to_string(),
            self.types.1.to_string(),
            self.base_types.0.to_string(),
            self.base_types.1.to_string(),
            self.hp,
            self.maxhp,
            self.ability.to_string(),
            self.base_ability.to_string(),
            self.item.to_string(),
            self.nature.to_string(),
            evs_str,
            self.attack,
            self.defense,
            self.special_attack,
            self.special_defense,
            self.speed,
            self.status.to_string(),
            self.rest_turns,
            self.sleep_turns,
            self.weight_kg,
            self.moves.m0.serialize(),
            self.moves.m1.serialize(),
            self.moves.m2.serialize(),
            self.moves.m3.serialize(),
            self.mega_evolved,
            self.terastallized,
            self.tera_type.to_string(),
        );
        match &self.transform_original {
            Some(original) => format!("{},t:{}", serialized, original.to_wire().replace(',', "~")),
            None => serialized,
        }
    }

    pub fn deserialize(serialized: &str) -> Pokemon {
        let split: Vec<&str> = serialized.split(",").collect();
        let evs = if split[12] != "" {
            let mut ev_iter = split[12].split(";");
            (
                ev_iter.next().unwrap().parse::<u8>().unwrap(),
                ev_iter.next().unwrap().parse::<u8>().unwrap(),
                ev_iter.next().unwrap().parse::<u8>().unwrap(),
                ev_iter.next().unwrap().parse::<u8>().unwrap(),
                ev_iter.next().unwrap().parse::<u8>().unwrap(),
                ev_iter.next().unwrap().parse::<u8>().unwrap(),
            )
        } else {
            DEFAULT_EVS
        };
        Pokemon {
            transform_original: split
                .get(29)
                .and_then(|field| field.strip_prefix("t:"))
                .map(|snapshot| Box::new(TransformData::from_wire(&snapshot.replace('~', ",")))),
            id: PokemonName::from_str(split[0]).unwrap(),
            level: split[1].parse::<i8>().unwrap(),
            types: (
                PokemonType::from_str(split[2]).unwrap(),
                PokemonType::from_str(split[3]).unwrap(),
            ),
            base_types: (
                PokemonType::from_str(split[4]).unwrap(),
                PokemonType::from_str(split[5]).unwrap(),
            ),
            hp: split[6].parse::<i16>().unwrap(),
            maxhp: split[7].parse::<i16>().unwrap(),
            ability: Abilities::from_str(split[8]).unwrap(),
            base_ability: Abilities::from_str(split[9]).unwrap(),
            item: Items::from_str(split[10]).unwrap(),
            nature: PokemonNature::from_str(split[11]).unwrap(),
            evs,
            attack: split[13].parse::<i16>().unwrap(),
            defense: split[14].parse::<i16>().unwrap(),
            special_attack: split[15].parse::<i16>().unwrap(),
            special_defense: split[16].parse::<i16>().unwrap(),
            speed: split[17].parse::<i16>().unwrap(),
            status: PokemonStatus::from_str(split[18]).unwrap(),
            rest_turns: split[19].parse::<i8>().unwrap(),
            sleep_turns: split[20].parse::<i8>().unwrap(),
            weight_kg: split[21].parse::<f32>().unwrap(),
            moves: PokemonMoves {
                m0: Move::deserialize(split[22]),
                m1: Move::deserialize(split[23]),
                m2: Move::deserialize(split[24]),
                m3: Move::deserialize(split[25]),
            },
            mega_evolved: split[26].parse::<bool>().unwrap(),
            terastallized: split[27].parse::<bool>().unwrap(),
            tera_type: PokemonType::from_str(split[28]).unwrap(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Side {
    pub active_index: PokemonIndex,
    pub baton_passing: bool,
    pub shed_tailing: bool,
    pub pokemon: SidePokemon,
    pub side_conditions: SideConditions,
    pub volatile_status_durations: VolatileStatusDurations,
    pub wish: (i8, i16),
    pub future_sight: (i8, PokemonIndex),
    pub force_switch: bool,
    pub force_trapped: bool,
    pub slow_uturn_move: bool,
    pub volatile_statuses: VolatileStatusBitset,
    pub substitute_health: i16,
    pub attack_boost: i8,
    pub defense_boost: i8,
    pub special_attack_boost: i8,
    pub special_defense_boost: i8,
    pub speed_boost: i8,
    pub accuracy_boost: i8,
    pub evasion_boost: i8,
    pub last_used_move: LastUsedMove,
    pub damage_dealt: DamageDealt,
    pub switch_out_move_second_saved_move: Choices,
    #[cfg(feature = "doubles")]
    pub slot_b: Option<ActiveSlot>,
    #[cfg(feature = "doubles")]
    pub saved_move_target: SlotTarget,
    #[cfg(feature = "doubles")]
    pub doubles_effects: DoublesSideEffects,
}
impl Side {
    #[cfg(not(any(feature = "gen1", feature = "gen2")))]
    pub(crate) fn rampage_move_index(&self) -> Option<PokemonMoveIndex> {
        if !self
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE)
        {
            return None;
        }
        let moves = &self.get_active_immutable().moves;
        if let LastUsedMove::Move(index) = self.last_used_move {
            if moves[&index].id.is_rampage() {
                return Some(index);
            }
        }
        let mut blocked = None;
        let mut iter = moves.into_iter();
        while let Some(mv) = iter.next() {
            if mv.id.is_rampage() {
                if !mv.disabled {
                    return Some(iter.pokemon_move_index);
                }
                blocked = Some(iter.pokemon_move_index);
            }
        }
        blocked
    }

    #[cfg(not(any(feature = "gen1", feature = "gen2")))]
    pub(crate) fn advance_rampage(
        &mut self,
        side_ref: SideReference,
        instructions: &mut StateInstructions,
    ) {
        self.volatile_status_durations.lockedmove += 1;
        instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                    amount: 1,
                },
            ));
    }

    fn io_conditional_print(&self) -> String {
        let mut output = String::new();
        if self.baton_passing {
            output.push_str("\n  baton_passing: true");
        }
        if self.wish.0 != 0 {
            output.push_str(&format!("\n  wish: ({}, {})", self.wish.0, self.wish.1));
        }
        if self.future_sight.0 != 0 {
            output.push_str(&format!(
                "\n  future_sight: ({}, {:?})",
                self.future_sight.0, self.pokemon[self.future_sight.1].id
            ));
        }
        if self
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        {
            output.push_str(&format!(
                "\n  substitute_health: {}",
                self.substitute_health
            ));
        }

        if !output.is_empty() {
            output.insert_str(0, "Extras:");
            output.push_str("\n");
        }

        output
    }
    pub fn pprint(&self, available_choices: Vec<String>) -> String {
        let reserve = self
            .pokemon
            .into_iter()
            .map(|p| p.pprint_concise())
            .collect::<Vec<String>>();
        format!(
            "\nPokemon: {}\n\
            Active:{}\n\
            Boosts: {}\n\
            Last Used Move: {}\n\
            Volatiles: {:?}\n\
            VolatileDurations: {}\n\
            Side Conditions: {}\n\
            {}\
            Available Choices: {}",
            reserve.join(", "),
            self.get_active_immutable().pprint_verbose(),
            format!(
                "Attack:{}, Defense:{}, SpecialAttack:{}, SpecialDefense:{}, Speed:{}",
                self.attack_boost,
                self.defense_boost,
                self.special_attack_boost,
                self.special_defense_boost,
                self.speed_boost
            ),
            self.last_used_move.serialize(),
            self.volatile_statuses,
            self.volatile_status_durations.pprint(),
            self.side_conditions.pprint(),
            self.io_conditional_print(),
            available_choices.join(", ")
        )
    }
    pub fn serialize(&self) -> String {
        let side_conditions = self.side_conditions.serialize();
        #[cfg(feature = "doubles")]
        let side_conditions = self.serialize_doubles_effects(side_conditions);
        let serialized = format!(
            "{}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}={}",
            self.pokemon.pkmn[0].serialize(),
            self.pokemon.pkmn[1].serialize(),
            self.pokemon.pkmn[2].serialize(),
            self.pokemon.pkmn[3].serialize(),
            self.pokemon.pkmn[4].serialize(),
            self.pokemon.pkmn[5].serialize(),
            self.active_index.serialize(),
            side_conditions,
            self.volatile_statuses.serialize(),
            self.volatile_status_durations.serialize(),
            self.substitute_health,
            self.attack_boost,
            self.defense_boost,
            self.special_attack_boost,
            self.special_defense_boost,
            self.speed_boost,
            self.accuracy_boost,
            self.evasion_boost,
            self.wish.0,
            self.wish.1,
            self.future_sight.0,
            self.future_sight.1.serialize(),
            self.force_switch,
            self.switch_out_move_second_saved_move.to_string(),
            self.baton_passing,
            self.shed_tailing,
            self.force_trapped,
            self.last_used_move.serialize(),
            self.slow_uturn_move,
        );
        #[cfg(feature = "doubles")]
        if let Some(suffix) = self.serialize_slot_b() {
            return format!("{}={}", serialized, suffix);
        }
        serialized
    }
    pub fn deserialize(serialized: &str) -> Side {
        let split: Vec<&str> = serialized.split("=").collect();

        let mut vs_bitset = VolatileStatusBitset::default();
        if split[8] != "" {
            for item in split[8].split(":") {
                vs_bitset.insert(PokemonVolatileStatus::from_str(item).unwrap());
            }
        }
        Side {
            pokemon: SidePokemon {
                pkmn: [
                    Pokemon::deserialize(split[0]),
                    Pokemon::deserialize(split[1]),
                    Pokemon::deserialize(split[2]),
                    Pokemon::deserialize(split[3]),
                    Pokemon::deserialize(split[4]),
                    Pokemon::deserialize(split[5]),
                ],
            },
            active_index: PokemonIndex::deserialize(split[6]),
            side_conditions: SideConditions::deserialize(split[7]),
            volatile_statuses: vs_bitset,
            volatile_status_durations: VolatileStatusDurations::deserialize(split[9]),
            substitute_health: split[10].parse::<i16>().unwrap(),
            attack_boost: split[11].parse::<i8>().unwrap(),
            defense_boost: split[12].parse::<i8>().unwrap(),
            special_attack_boost: split[13].parse::<i8>().unwrap(),
            special_defense_boost: split[14].parse::<i8>().unwrap(),
            speed_boost: split[15].parse::<i8>().unwrap(),
            accuracy_boost: split[16].parse::<i8>().unwrap(),
            evasion_boost: split[17].parse::<i8>().unwrap(),
            wish: (
                split[18].parse::<i8>().unwrap(),
                split[19].parse::<i16>().unwrap(),
            ),
            future_sight: (
                split[20].parse::<i8>().unwrap(),
                PokemonIndex::deserialize(split[21]),
            ),
            force_switch: split[22].parse::<bool>().unwrap(),
            switch_out_move_second_saved_move: Choices::from_str(split[23]).unwrap(),
            baton_passing: split[24].parse::<bool>().unwrap(),
            shed_tailing: split[25].parse::<bool>().unwrap(),
            force_trapped: split[26].parse::<bool>().unwrap(),
            last_used_move: LastUsedMove::deserialize(split[27]),
            damage_dealt: DamageDealt::default(),
            slow_uturn_move: split[28].parse::<bool>().unwrap(),
            #[cfg(feature = "doubles")]
            slot_b: None,
            #[cfg(feature = "doubles")]
            saved_move_target: SlotTarget::None,
            #[cfg(feature = "doubles")]
            doubles_effects: DoublesSideEffects::default(),
        }
    }
}
impl Side {
    pub fn visible_alive_pkmn(&self) -> i8 {
        let mut count = 0;
        for p in self.pokemon.into_iter() {
            if p.hp > 0 {
                count += 1;
            }
        }
        count
    }
    pub fn has_alive_reserve(&self) -> bool {
        #[cfg(feature = "doubles")]
        if self.slot_b.is_some() {
            return !self.bench_indices().is_empty();
        }
        self.visible_alive_pkmn() > 1
    }
    pub(crate) fn must_switch(&self) -> bool {
        self.force_switch || self.get_active_immutable().hp == 0
    }
    pub fn get_active(&mut self) -> &mut Pokemon {
        &mut self.pokemon[self.active_index]
    }
    pub fn get_active_immutable(&self) -> &Pokemon {
        &self.pokemon[self.active_index]
    }
    fn toggle_force_switch(&mut self) {
        self.force_switch = !self.force_switch;
    }
    pub fn get_side_condition(&self, side_condition: PokemonSideCondition) -> i8 {
        match side_condition {
            #[cfg(feature = "doubles")]
            PokemonSideCondition::AllySwitchStreak => {
                self.volatile_status_durations.ally_switch_streak
            }
            PokemonSideCondition::AuroraVeil => self.side_conditions.aurora_veil,
            PokemonSideCondition::CraftyShield => self.side_conditions.crafty_shield,
            PokemonSideCondition::HealingWish => self.side_conditions.healing_wish,
            PokemonSideCondition::LightScreen => self.side_conditions.light_screen,
            PokemonSideCondition::LuckyChant => self.side_conditions.lucky_chant,
            PokemonSideCondition::LunarDance => self.side_conditions.lunar_dance,
            PokemonSideCondition::MatBlock => self.side_conditions.mat_block,
            PokemonSideCondition::Mist => self.side_conditions.mist,
            PokemonSideCondition::Protect => self.side_conditions.protect,
            PokemonSideCondition::QuickGuard => self.side_conditions.quick_guard,
            PokemonSideCondition::Reflect => self.side_conditions.reflect,
            PokemonSideCondition::Safeguard => self.side_conditions.safeguard,
            PokemonSideCondition::Spikes => self.side_conditions.spikes,
            PokemonSideCondition::Stealthrock => self.side_conditions.stealth_rock,
            PokemonSideCondition::StickyWeb => self.side_conditions.sticky_web,
            PokemonSideCondition::Tailwind => self.side_conditions.tailwind,
            PokemonSideCondition::ToxicCount => self.side_conditions.toxic_count,
            PokemonSideCondition::ToxicSpikes => self.side_conditions.toxic_spikes,
            PokemonSideCondition::WideGuard => self.side_conditions.wide_guard,
            #[cfg(feature = "doubles")]
            PokemonSideCondition::LastFaint => i8::from(self.doubles_effects.last_faint),
            #[cfg(feature = "doubles")]
            PokemonSideCondition::LeechSeedSource => {
                self.damage_dealt.occupant_effects.leech_seed_source
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SyrupBombTurns => {
                self.damage_dealt.occupant_effects.syrup_bomb_turns
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SyrupBombSource => {
                self.damage_dealt.occupant_effects.syrup_bomb_source
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::OctolockSource => {
                self.damage_dealt.occupant_effects.octolock_source
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::TrapSource => self.volatile_status_durations.timed[TRAP_SOURCE],
            #[cfg(feature = "doubles")]
            PokemonSideCondition::ResidualSwitch => i8::from(self.doubles_effects.residual_switch),
            #[cfg(feature = "doubles")]
            PokemonSideCondition::FutureStrikeTurns(slot) => {
                self.doubles_effects.future_strike_turns[slot as usize]
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::FutureStrikeSource(slot) => {
                self.doubles_effects.future_strike_source[slot as usize]
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SlotHealingWish(slot) => {
                i8::from(self.doubles_effects.healing_wish[slot as usize])
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SlotLunarDance(slot) => {
                i8::from(self.doubles_effects.lunar_dance[slot as usize])
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::BoosterActivated => {
                i8::from(self.damage_dealt.occupant_effects.booster_activated)
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::HarvestBerry(index) => {
                self.doubles_effects.harvest_berries[index as usize]
            }
        }
    }
    pub fn update_side_condition(&mut self, side_condition: PokemonSideCondition, amount: i8) {
        match side_condition {
            #[cfg(feature = "doubles")]
            PokemonSideCondition::AllySwitchStreak => {
                self.volatile_status_durations.ally_switch_streak += amount
            }
            PokemonSideCondition::AuroraVeil => self.side_conditions.aurora_veil += amount,
            PokemonSideCondition::CraftyShield => self.side_conditions.crafty_shield += amount,
            PokemonSideCondition::HealingWish => self.side_conditions.healing_wish += amount,
            PokemonSideCondition::LightScreen => self.side_conditions.light_screen += amount,
            PokemonSideCondition::LuckyChant => self.side_conditions.lucky_chant += amount,
            PokemonSideCondition::LunarDance => self.side_conditions.lunar_dance += amount,
            PokemonSideCondition::MatBlock => self.side_conditions.mat_block += amount,
            PokemonSideCondition::Mist => self.side_conditions.mist += amount,
            PokemonSideCondition::Protect => self.side_conditions.protect += amount,
            PokemonSideCondition::QuickGuard => self.side_conditions.quick_guard += amount,
            PokemonSideCondition::Reflect => self.side_conditions.reflect += amount,
            PokemonSideCondition::Safeguard => self.side_conditions.safeguard += amount,
            PokemonSideCondition::Spikes => self.side_conditions.spikes += amount,
            PokemonSideCondition::Stealthrock => self.side_conditions.stealth_rock += amount,
            PokemonSideCondition::StickyWeb => self.side_conditions.sticky_web += amount,
            PokemonSideCondition::Tailwind => self.side_conditions.tailwind += amount,
            PokemonSideCondition::ToxicCount => self.side_conditions.toxic_count += amount,
            PokemonSideCondition::ToxicSpikes => self.side_conditions.toxic_spikes += amount,
            PokemonSideCondition::WideGuard => self.side_conditions.wide_guard += amount,
            #[cfg(feature = "doubles")]
            PokemonSideCondition::LastFaint => self.doubles_effects.last_faint = amount > 0,
            #[cfg(feature = "doubles")]
            PokemonSideCondition::LeechSeedSource => {
                self.damage_dealt.occupant_effects.leech_seed_source += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SyrupBombTurns => {
                self.damage_dealt.occupant_effects.syrup_bomb_turns += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SyrupBombSource => {
                self.damage_dealt.occupant_effects.syrup_bomb_source += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::OctolockSource => {
                self.damage_dealt.occupant_effects.octolock_source += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::TrapSource => {
                self.volatile_status_durations.timed[TRAP_SOURCE] += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::ResidualSwitch => {
                self.doubles_effects.residual_switch = amount > 0
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::FutureStrikeTurns(slot) => {
                self.doubles_effects.future_strike_turns[slot as usize] += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::FutureStrikeSource(slot) => {
                self.doubles_effects.future_strike_source[slot as usize] += amount
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SlotHealingWish(slot) => {
                self.doubles_effects.healing_wish[slot as usize] = amount > 0
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::SlotLunarDance(slot) => {
                self.doubles_effects.lunar_dance[slot as usize] = amount > 0
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::BoosterActivated => {
                self.damage_dealt.occupant_effects.booster_activated = amount > 0
            }
            #[cfg(feature = "doubles")]
            PokemonSideCondition::HarvestBerry(index) => {
                self.doubles_effects.harvest_berries[index as usize] += amount
            }
        }
    }
    pub fn get_alive_pkmn_indices(&self) -> Vec<PokemonIndex> {
        let mut vec = Vec::with_capacity(6);
        let mut iter = self.pokemon.into_iter();

        while let Some(p) = iter.next() {
            if p.hp > 0 && iter.pokemon_index != self.active_index {
                vec.push(iter.pokemon_index.clone());
            }
        }

        vec
    }
}

#[derive(Clone)]
pub struct State {
    pub side_one: Side,
    pub side_two: Side,
    pub weather: StateWeather,
    pub terrain: StateTerrain,
    pub trick_room: StateTrickRoom,
    pub team_preview: bool,
    pub end_of_turn_pending: bool,
    pub use_last_used_move: bool,
    pub use_damage_dealt: bool,
    #[cfg(feature = "doubles")]
    pub ally_view_foes: Option<[Abilities; 2]>,
}

impl fmt::Debug for State {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut state = formatter.debug_struct("State");
        state
            .field("side_one", &self.side_one)
            .field("side_two", &self.side_two)
            .field("weather", &self.weather)
            .field("terrain", &self.terrain)
            .field("trick_room", &self.trick_room)
            .field("team_preview", &self.team_preview)
            .field("use_last_used_move", &self.use_last_used_move)
            .field("use_damage_dealt", &self.use_damage_dealt);
        #[cfg(feature = "doubles")]
        state.field("ally_view_foes", &self.ally_view_foes);
        if self.end_of_turn_pending {
            state.field("end_of_turn_pending", &self.end_of_turn_pending);
        }
        state.finish()
    }
}

#[cfg(feature = "doubles")]
#[inline]
pub(crate) fn is_doubles_state(state: &State) -> bool {
    state.side_one.slot_b.is_some() || state.side_two.slot_b.is_some()
}

impl Default for State {
    fn default() -> State {
        let mut s = State {
            side_one: Side::default(),
            side_two: Side::default(),
            weather: StateWeather {
                weather_type: Weather::NONE,
                turns_remaining: -1,
            },
            terrain: StateTerrain {
                terrain_type: Terrain::NONE,
                turns_remaining: 0,
            },
            trick_room: StateTrickRoom {
                active: false,
                turns_remaining: 0,
            },
            team_preview: false,
            end_of_turn_pending: false,
            use_damage_dealt: false,
            use_last_used_move: false,
            #[cfg(feature = "doubles")]
            ally_view_foes: None,
        };

        s.side_two.get_active().speed += 1;
        s
    }
}
impl State {
    #[cfg(any(feature = "gen2", feature = "gen3"))]
    pub(crate) fn has_fainted_active(&self) -> bool {
        self.side_one.get_active_immutable().hp == 0 || self.side_two.get_active_immutable().hp == 0
    }

    #[cfg(any(feature = "gen2", feature = "gen3"))]
    pub(crate) fn prepare_end_of_turn(&mut self, instructions: &mut Vec<Instruction>) -> bool {
        let battle_ongoing = self.battle_is_over() == 0.0;
        let waiting_for_replacement = battle_ongoing && self.has_fainted_active();
        let runs_end_of_turn =
            !waiting_for_replacement && (battle_ongoing || !self.end_of_turn_pending);
        if self.end_of_turn_pending != waiting_for_replacement {
            self.end_of_turn_pending = waiting_for_replacement;
            instructions.push(Instruction::ToggleEndOfTurnPending);
        }
        runs_end_of_turn
    }

    pub fn battle_is_over(&self) -> f32 {
        if self.side_one.pokemon.into_iter().all(|p| p.hp <= 0) {
            #[cfg(feature = "doubles")]
            if self.side_one.doubles_effects.last_faint {
                return 1.0;
            }
            return -1.0;
        }
        if self.side_two.pokemon.into_iter().all(|p| p.hp <= 0) {
            return 1.0;
        }
        0.0
    }

    #[cfg(feature = "doubles")]
    pub fn battle_has_ended(&self) -> bool {
        self.side_one.pokemon.into_iter().all(|p| p.hp <= 0)
            || self.side_two.pokemon.into_iter().all(|p| p.hp <= 0)
    }

    pub fn get_side(&mut self, side_ref: &SideReference) -> &mut Side {
        match side_ref {
            SideReference::SideOne => &mut self.side_one,
            SideReference::SideTwo => &mut self.side_two,
        }
    }

    pub fn get_side_immutable(&self, side_ref: &SideReference) -> &Side {
        match side_ref {
            SideReference::SideOne => &self.side_one,
            SideReference::SideTwo => &self.side_two,
        }
    }

    pub fn get_both_sides(&mut self, side_ref: &SideReference) -> (&mut Side, &mut Side) {
        match side_ref {
            SideReference::SideOne => (&mut self.side_one, &mut self.side_two),
            SideReference::SideTwo => (&mut self.side_two, &mut self.side_one),
        }
    }

    pub fn get_both_sides_immutable(&self, side_ref: &SideReference) -> (&Side, &Side) {
        match side_ref {
            SideReference::SideOne => (&self.side_one, &self.side_two),
            SideReference::SideTwo => (&self.side_two, &self.side_one),
        }
    }

    pub fn reset_boosts(&mut self, side_ref: &SideReference, vec_to_add_to: &mut Vec<Instruction>) {
        let boost = Instruction::Boost;
        #[cfg(feature = "doubles")]
        let boost = if is_doubles_state(self) {
            Instruction::SetBoost
        } else {
            boost
        };
        let side = self.get_side(side_ref);

        if side.attack_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::Attack,
                amount: -1 * side.attack_boost,
            }));
            side.attack_boost = 0;
        }

        if side.defense_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::Defense,
                amount: -1 * side.defense_boost,
            }));
            side.defense_boost = 0;
        }

        if side.special_attack_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::SpecialAttack,
                amount: -1 * side.special_attack_boost,
            }));
            side.special_attack_boost = 0;
        }

        if side.special_defense_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::SpecialDefense,
                amount: -1 * side.special_defense_boost,
            }));
            side.special_defense_boost = 0;
        }

        if side.speed_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::Speed,
                amount: -1 * side.speed_boost,
            }));
            side.speed_boost = 0;
        }

        if side.evasion_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::Evasion,
                amount: -1 * side.evasion_boost,
            }));
            side.evasion_boost = 0;
        }

        if side.accuracy_boost != 0 {
            vec_to_add_to.push(boost(BoostInstruction {
                side_ref: *side_ref,
                stat: PokemonBoostableStat::Accuracy,
                amount: -1 * side.accuracy_boost,
            }));
            side.accuracy_boost = 0;
        }
    }

    #[cfg(not(any(feature = "gen1", feature = "gen2")))]
    pub(crate) fn end_rampage(
        &mut self,
        side_ref: SideReference,
        instructions: &mut StateInstructions,
        keep_move_disables: bool,
        fatigue: bool,
    ) {
        let side = self.get_side(&side_ref);
        if !side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::LOCKEDMOVE)
        {
            return;
        }
        if side.volatile_status_durations.lockedmove != 0 {
            reset_volatile_duration(
                &mut side.volatile_status_durations.lockedmove,
                PokemonVolatileStatus::LOCKEDMOVE,
                side_ref,
                &mut instructions.instruction_list,
            );
        }
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                },
            ));
        if fatigue
            && !side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION)
        {
            side.volatile_statuses
                .insert(PokemonVolatileStatus::CONFUSION);
            instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    crate::instruction::ApplyVolatileStatusInstruction {
                        side_ref,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    },
                ));
        }
        if !keep_move_disables {
            self.re_enable_disabled_moves(&side_ref, &mut instructions.instruction_list);
        }
    }

    pub fn re_enable_disabled_moves(
        &mut self,
        side_ref: &SideReference,
        vec_to_add_to: &mut Vec<Instruction>,
    ) {
        let active = self.get_side(side_ref).get_active();
        if active.moves.m0.disabled {
            active.moves.m0.disabled = false;
            vec_to_add_to.push(Instruction::EnableMove(EnableMoveInstruction {
                side_ref: *side_ref,
                move_index: PokemonMoveIndex::M0,
            }));
        }
        if active.moves.m1.disabled {
            active.moves.m1.disabled = false;
            vec_to_add_to.push(Instruction::EnableMove(EnableMoveInstruction {
                side_ref: *side_ref,
                move_index: PokemonMoveIndex::M1,
            }));
        }
        if active.moves.m2.disabled {
            active.moves.m2.disabled = false;
            vec_to_add_to.push(Instruction::EnableMove(EnableMoveInstruction {
                side_ref: *side_ref,
                move_index: PokemonMoveIndex::M2,
            }));
        }
        if active.moves.m3.disabled {
            active.moves.m3.disabled = false;
            vec_to_add_to.push(Instruction::EnableMove(EnableMoveInstruction {
                side_ref: *side_ref,
                move_index: PokemonMoveIndex::M3,
            }));
        }
    }

    fn damage(&mut self, side_ref: &SideReference, amount: i16) {
        let active = self.get_side(&side_ref).get_active();

        active.hp -= amount;
    }

    fn heal(&mut self, side_ref: &SideReference, amount: i16) {
        let active = self.get_side(&side_ref).get_active();

        active.hp += amount;
    }

    fn switch(
        &mut self,
        side_ref: &SideReference,
        next_active_index: PokemonIndex,
        _: PokemonIndex,
    ) {
        let side = self.get_side(&side_ref);
        side.active_index = next_active_index;
    }

    fn reverse_switch(
        &mut self,
        side_ref: &SideReference,
        _: PokemonIndex,
        previous_active_index: PokemonIndex,
    ) {
        let side = self.get_side(&side_ref);
        side.active_index = previous_active_index;
    }

    fn apply_volatile_status(
        &mut self,
        side_ref: &SideReference,
        volatile_status: PokemonVolatileStatus,
    ) {
        self.get_side(&side_ref)
            .volatile_statuses
            .insert(volatile_status);
    }

    fn remove_volatile_status(
        &mut self,
        side_ref: &SideReference,
        volatile_status: PokemonVolatileStatus,
    ) {
        self.get_side(&side_ref)
            .volatile_statuses
            .remove(&volatile_status);
    }

    fn change_status(
        &mut self,
        side_ref: &SideReference,
        pokemon_index: PokemonIndex,
        new_status: PokemonStatus,
    ) {
        let pkmn = &mut self.get_side(&side_ref).pokemon[pokemon_index];
        pkmn.status = new_status;
    }

    fn apply_boost(&mut self, side_ref: &SideReference, stat: &PokemonBoostableStat, amount: i8) {
        let side = self.get_side(&side_ref);
        match stat {
            PokemonBoostableStat::Attack => side.attack_boost += amount,
            PokemonBoostableStat::Defense => side.defense_boost += amount,
            PokemonBoostableStat::SpecialAttack => side.special_attack_boost += amount,
            PokemonBoostableStat::SpecialDefense => side.special_defense_boost += amount,
            PokemonBoostableStat::Speed => side.speed_boost += amount,
            PokemonBoostableStat::Evasion => side.evasion_boost += amount,
            PokemonBoostableStat::Accuracy => side.accuracy_boost += amount,
        }
    }

    fn increment_side_condition(
        &mut self,
        side_ref: &SideReference,
        side_condition: &PokemonSideCondition,
        amount: i8,
    ) {
        self.get_side(side_ref)
            .update_side_condition(*side_condition, amount);
    }

    fn increment_volatile_status_duration(
        &mut self,
        side_ref: &SideReference,
        volatile_status: &PokemonVolatileStatus,
        amount: i8,
    ) {
        let side = self.get_side(&side_ref);
        match volatile_status {
            PokemonVolatileStatus::CONFUSION => {
                side.volatile_status_durations.confusion += amount;
            }
            PokemonVolatileStatus::LOCKEDMOVE => {
                side.volatile_status_durations.lockedmove += amount;
            }
            PokemonVolatileStatus::ENCORE => {
                side.volatile_status_durations.encore += amount;
            }
            PokemonVolatileStatus::SLOWSTART => {
                side.volatile_status_durations.slowstart += amount;
            }
            PokemonVolatileStatus::TAUNT => {
                side.volatile_status_durations.taunt += amount;
            }
            PokemonVolatileStatus::YAWN => {
                side.volatile_status_durations.yawn += amount;
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            status if status.timed_index().is_some() => {
                side.volatile_status_durations.timed[status.timed_index().unwrap()] += amount;
            }
            _ => panic!(
                "Invalid volatile status for increment_volatile_status_duration: {:?}",
                volatile_status
            ),
        }
    }

    #[cfg(feature = "gen1")]
    fn change_partial_trap_lock(
        &mut self,
        side_ref: &SideReference,
        slot_and_uses_change: i8,
        damage_change: i16,
    ) {
        let lock = &mut self
            .get_side(side_ref)
            .volatile_status_durations
            .partial_trap_lock;
        let (slot_and_uses, damage) = PartialTrapLock::pack(*lock);
        *lock =
            PartialTrapLock::unpack(slot_and_uses + slot_and_uses_change, damage + damage_change);
    }

    fn change_types(
        &mut self,
        side_reference: &SideReference,
        new_types: (PokemonType, PokemonType),
    ) {
        self.get_side(side_reference).get_active().types = new_types;
    }

    fn change_item(&mut self, side_reference: &SideReference, new_item: Items) {
        self.get_side(side_reference).get_active().item = new_item;
    }

    fn change_weather(&mut self, weather_type: Weather, turns_remaining: i8) {
        self.weather.weather_type = weather_type;
        self.weather.turns_remaining = turns_remaining;
    }

    fn change_terrain(&mut self, terrain_type: Terrain, turns_remaining: i8) {
        self.terrain.terrain_type = terrain_type;
        self.terrain.turns_remaining = turns_remaining;
    }

    fn enable_move(&mut self, side_reference: &SideReference, move_index: &PokemonMoveIndex) {
        self.get_side(side_reference).get_active().moves[move_index].disabled = false;
    }

    fn disable_move(&mut self, side_reference: &SideReference, move_index: &PokemonMoveIndex) {
        self.get_side(side_reference).get_active().moves[move_index].disabled = true;
    }

    fn set_wish(&mut self, side_reference: &SideReference, wish_amount_change: i16) {
        self.get_side(side_reference).wish.0 = 2;
        self.get_side(side_reference).wish.1 += wish_amount_change;
    }

    fn unset_wish(&mut self, side_reference: &SideReference, wish_amount_change: i16) {
        self.get_side(side_reference).wish.0 = 0;
        self.get_side(side_reference).wish.1 -= wish_amount_change;
    }

    fn increment_wish(&mut self, side_reference: &SideReference) {
        self.get_side(side_reference).wish.0 += 1;
    }

    fn decrement_wish(&mut self, side_reference: &SideReference) {
        self.get_side(side_reference).wish.0 -= 1;
    }

    fn set_future_sight(&mut self, side_reference: &SideReference, pokemon_index: PokemonIndex) {
        let side = self.get_side(side_reference);
        side.future_sight.0 = 3;
        side.future_sight.1 = pokemon_index;
    }

    fn unset_future_sight(
        &mut self,
        side_reference: &SideReference,
        previous_pokemon_index: PokemonIndex,
    ) {
        let side = self.get_side(side_reference);
        side.future_sight.0 = 0;
        side.future_sight.1 = previous_pokemon_index;
    }

    fn increment_future_sight(&mut self, side_reference: &SideReference) {
        self.get_side(side_reference).future_sight.0 += 1;
    }

    fn decrement_future_sight(&mut self, side_reference: &SideReference) {
        self.get_side(side_reference).future_sight.0 -= 1;
    }

    fn damage_substitute(&mut self, side_reference: &SideReference, amount: i16) {
        self.get_side(side_reference).substitute_health -= amount;
    }

    fn heal_substitute(&mut self, side_reference: &SideReference, amount: i16) {
        self.get_side(side_reference).substitute_health += amount;
    }

    fn set_substitute_health(&mut self, side_reference: &SideReference, amount: i16) {
        self.get_side(side_reference).substitute_health += amount;
    }

    fn decrement_rest_turn(&mut self, side_reference: &SideReference) {
        self.get_side(side_reference).get_active().rest_turns -= 1;
    }

    fn increment_rest_turn(&mut self, side_reference: &SideReference) {
        self.get_side(side_reference).get_active().rest_turns += 1;
    }

    fn set_rest_turn(
        &mut self,
        side_reference: &SideReference,
        pokemon_index: PokemonIndex,
        amount: i8,
    ) {
        self.get_side(side_reference).pokemon[pokemon_index].rest_turns = amount;
    }

    fn set_sleep_turn(
        &mut self,
        side_reference: &SideReference,
        pokemon_index: PokemonIndex,
        amount: i8,
    ) {
        self.get_side(side_reference).pokemon[pokemon_index].sleep_turns = amount;
    }

    fn toggle_trickroom(&mut self, new_turns_remaining: i8) {
        self.trick_room.active = !self.trick_room.active;
        self.trick_room.turns_remaining = new_turns_remaining;
    }

    fn set_last_used_move(&mut self, side_reference: &SideReference, last_used_move: LastUsedMove) {
        match side_reference {
            SideReference::SideOne => self.side_one.last_used_move = last_used_move,
            SideReference::SideTwo => self.side_two.last_used_move = last_used_move,
        }
    }

    #[cfg(feature = "doubles")]
    fn set_move_target(&mut self, side_ref: &SideReference, last_used: bool, code: i8) {
        let side = self.get_side(side_ref);
        let target = SlotTarget::from_code(code);
        if last_used {
            side.volatile_status_durations.last_move_target = target;
        } else {
            side.saved_move_target = target;
        }
    }

    fn decrement_pp(
        &mut self,
        side_reference: &SideReference,
        move_index: &PokemonMoveIndex,
        amount: &i8,
    ) {
        match side_reference {
            SideReference::SideOne => self.side_one.get_active().moves[move_index].pp -= amount,
            SideReference::SideTwo => self.side_two.get_active().moves[move_index].pp -= amount,
        }
    }

    fn increment_pp(
        &mut self,
        side_reference: &SideReference,
        move_index: &PokemonMoveIndex,
        amount: &i8,
    ) {
        match side_reference {
            SideReference::SideOne => self.side_one.get_active().moves[move_index].pp += amount,
            SideReference::SideTwo => self.side_two.get_active().moves[move_index].pp += amount,
        }
    }

    pub(crate) fn count_confused_attempt(
        &mut self,
        side_ref: SideReference,
        incoming_instructions: &mut StateInstructions,
    ) -> Option<StateInstructions> {
        let side = self.get_side(&side_ref);
        let attempts = &mut side.volatile_status_durations.confusion;
        if *attempts < 0 {
            reset_confusion_duration(
                attempts,
                side_ref,
                &mut incoming_instructions.instruction_list,
            );
        }

        let mut confusion_ended = None;
        if *attempts > 0 {
            let chance_to_end = 1.0 / (MAX_CONFUSION_ATTEMPTS - *attempts).max(1) as f32;
            let mut ended = incoming_instructions.clone();
            ended.update_percentage(chance_to_end);
            reset_confusion_duration(&mut attempts.clone(), side_ref, &mut ended.instruction_list);
            ended
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    },
                ));
            if chance_to_end == 1.0 {
                *attempts = 0;
                side.volatile_statuses
                    .remove(&PokemonVolatileStatus::CONFUSION);
                *incoming_instructions = ended;
                return None;
            }
            incoming_instructions.update_percentage(1.0 - chance_to_end);
            confusion_ended = Some(ended);
        }

        *attempts += 1;
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                    amount: 1,
                },
            ));
        confusion_ended
    }

    pub fn apply_instructions(&mut self, instructions: &Vec<Instruction>) {
        for i in instructions {
            self.apply_one_instruction(i)
        }
    }

    pub fn apply_one_instruction(&mut self, instruction: &Instruction) {
        match instruction {
            Instruction::Damage(instruction) => {
                self.damage(&instruction.side_ref, instruction.damage_amount)
            }
            Instruction::Switch(instruction) => self.switch(
                &instruction.side_ref,
                instruction.next_index,
                instruction.previous_index,
            ),
            Instruction::ApplyVolatileStatus(instruction) => {
                self.apply_volatile_status(&instruction.side_ref, instruction.volatile_status)
            }
            Instruction::RemoveVolatileStatus(instruction) => {
                self.remove_volatile_status(&instruction.side_ref, instruction.volatile_status)
            }
            Instruction::ChangeStatus(instruction) => self.change_status(
                &instruction.side_ref,
                instruction.pokemon_index,
                instruction.new_status,
            ),
            #[cfg(feature = "doubles")]
            Instruction::SetBoost(instruction) => {
                self.apply_boost(&instruction.side_ref, &instruction.stat, instruction.amount)
            }
            Instruction::Boost(instruction) => {
                self.apply_boost(&instruction.side_ref, &instruction.stat, instruction.amount)
            }
            Instruction::ChangeSideCondition(instruction) => self.increment_side_condition(
                &instruction.side_ref,
                &instruction.side_condition,
                instruction.amount,
            ),
            Instruction::ChangeVolatileStatusDuration(instruction) => self
                .increment_volatile_status_duration(
                    &instruction.side_ref,
                    &instruction.volatile_status,
                    instruction.amount,
                ),
            Instruction::ChangeWeather(instruction) => self.change_weather(
                instruction.new_weather,
                instruction.new_weather_turns_remaining,
            ),
            Instruction::DecrementWeatherTurnsRemaining => {
                self.weather.turns_remaining -= 1;
            }
            Instruction::ChangeTerrain(instruction) => self.change_terrain(
                instruction.new_terrain,
                instruction.new_terrain_turns_remaining,
            ),
            Instruction::DecrementTerrainTurnsRemaining => {
                self.terrain.turns_remaining -= 1;
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            Instruction::Transform(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.copy_transform_fields(&instruction.new);
                active.transform_original = instruction.new_original.clone();
            }
            Instruction::ChangeType(instruction) => {
                self.change_types(&instruction.side_ref, instruction.new_types)
            }
            Instruction::ChangeAbility(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.ability =
                    Abilities::from(active.ability as i16 + instruction.ability_change);
            }
            Instruction::ChangeBaseAbility(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.base_ability =
                    Abilities::from(active.base_ability as i16 + instruction.ability_change);
            }
            Instruction::Heal(instruction) => {
                self.heal(&instruction.side_ref, instruction.heal_amount)
            }
            Instruction::ChangeItem(instruction) => {
                self.change_item(&instruction.side_ref, instruction.new_item)
            }
            Instruction::ChangeAttack(instruction) => {
                self.get_side(&instruction.side_ref).get_active().attack += instruction.amount;
            }
            Instruction::ChangeDefense(instruction) => {
                self.get_side(&instruction.side_ref).get_active().defense += instruction.amount;
            }
            Instruction::ChangeSpecialAttack(instruction) => {
                self.get_side(&instruction.side_ref)
                    .get_active()
                    .special_attack += instruction.amount;
            }
            Instruction::ChangeSpecialDefense(instruction) => {
                self.get_side(&instruction.side_ref)
                    .get_active()
                    .special_defense += instruction.amount;
            }
            Instruction::ChangeSpeed(instruction) => {
                self.get_side(&instruction.side_ref).get_active().speed += instruction.amount;
            }
            Instruction::EnableMove(instruction) => {
                self.enable_move(&instruction.side_ref, &instruction.move_index)
            }
            Instruction::DisableMove(instruction) => {
                self.disable_move(&instruction.side_ref, &instruction.move_index)
            }
            Instruction::ChangeWish(instruction) => {
                self.set_wish(&instruction.side_ref, instruction.wish_amount_change);
            }
            Instruction::DecrementWish(instruction) => {
                self.decrement_wish(&instruction.side_ref);
            }
            Instruction::SetFutureSight(instruction) => {
                self.set_future_sight(&instruction.side_ref, instruction.pokemon_index);
            }
            Instruction::DecrementFutureSight(instruction) => {
                self.decrement_future_sight(&instruction.side_ref);
            }
            Instruction::DamageSubstitute(instruction) => {
                self.damage_substitute(&instruction.side_ref, instruction.damage_amount);
            }
            Instruction::ChangeSubstituteHealth(instruction) => {
                self.set_substitute_health(&instruction.side_ref, instruction.health_change);
            }
            Instruction::SetRestTurns(instruction) => {
                self.set_rest_turn(
                    &instruction.side_ref,
                    instruction.pokemon_index,
                    instruction.new_turns,
                );
            }
            Instruction::SetSleepTurns(instruction) => {
                self.set_sleep_turn(
                    &instruction.side_ref,
                    instruction.pokemon_index,
                    instruction.new_turns,
                );
            }
            Instruction::DecrementRestTurns(instruction) => {
                self.decrement_rest_turn(&instruction.side_ref);
            }
            Instruction::ToggleTrickRoom(instruction) => {
                self.toggle_trickroom(instruction.new_trickroom_turns_remaining)
            }
            Instruction::DecrementTrickRoomTurnsRemaining => {
                self.trick_room.turns_remaining -= 1;
            }
            Instruction::ToggleSideOneForceSwitch => self.side_one.toggle_force_switch(),
            Instruction::ToggleSideTwoForceSwitch => self.side_two.toggle_force_switch(),
            Instruction::SetSideOneMoveSecondSwitchOutMove(instruction) => {
                self.side_one.switch_out_move_second_saved_move = instruction.new_choice;
            }
            Instruction::SetSideTwoMoveSecondSwitchOutMove(instruction) => {
                self.side_two.switch_out_move_second_saved_move = instruction.new_choice;
            }
            Instruction::ToggleBatonPassing(instruction) => match instruction.side_ref {
                SideReference::SideOne => {
                    self.side_one.baton_passing = !self.side_one.baton_passing
                }
                SideReference::SideTwo => {
                    self.side_two.baton_passing = !self.side_two.baton_passing
                }
            },
            Instruction::ToggleShedTailing(instruction) => match instruction.side_ref {
                SideReference::SideOne => self.side_one.shed_tailing = !self.side_one.shed_tailing,
                SideReference::SideTwo => self.side_two.shed_tailing = !self.side_two.shed_tailing,
            },
            Instruction::ToggleTerastallized(instruction) => match instruction.side_ref {
                SideReference::SideOne => self.side_one.get_active().terastallized ^= true,
                SideReference::SideTwo => self.side_two.get_active().terastallized ^= true,
            },
            Instruction::ToggleMegaEvolved(instruction) => match instruction.side_ref {
                SideReference::SideOne => self.side_one.get_active().mega_evolved ^= true,
                SideReference::SideTwo => self.side_two.get_active().mega_evolved ^= true,
            },
            Instruction::SetLastUsedMove(instruction) => {
                self.set_last_used_move(&instruction.side_ref, instruction.last_used_move)
            }
            Instruction::ChangeDamageDealtDamage(instruction) => {
                self.get_side(&instruction.side_ref).damage_dealt.damage +=
                    instruction.damage_change
            }
            Instruction::ChangeDamageDealtMoveCatagory(instruction) => {
                self.get_side(&instruction.side_ref)
                    .damage_dealt
                    .move_category = instruction.move_category
            }
            #[cfg(feature = "doubles")]
            Instruction::ChangeSideOneDamageReceived(difference) => {
                self.side_one
                    .damage_dealt
                    .received
                    .apply_difference(*difference);
            }
            #[cfg(feature = "doubles")]
            Instruction::ChangeSideTwoDamageReceived(difference) => {
                self.side_two
                    .damage_dealt
                    .received
                    .apply_difference(*difference);
            }
            Instruction::ToggleDamageDealtHitSubstitute(instruction) => {
                let side = self.get_side(&instruction.side_ref);
                side.damage_dealt.hit_substitute = !side.damage_dealt.hit_substitute;
            }
            Instruction::DecrementPP(instruction) => self.decrement_pp(
                &instruction.side_ref,
                &instruction.move_index,
                &instruction.amount,
            ),
            Instruction::FormeChange(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.id = PokemonName::from(active.id as i16 + instruction.name_change);
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            Instruction::TeamPreviewFaintIndex(side_ref, pkmn_index, _, _) => {
                let pkmn = &mut self.get_side(side_ref).pokemon[*pkmn_index];
                pkmn.hp = 0;
                pkmn.id = PokemonName::NONE;
            }
            Instruction::ToggleTeamPreview => {
                self.team_preview = !self.team_preview;
            }
            #[cfg(any(feature = "gen2", feature = "gen3"))]
            Instruction::ToggleEndOfTurnPending => {
                self.end_of_turn_pending = !self.end_of_turn_pending;
            }
            #[cfg(feature = "gen1")]
            Instruction::ChangePartialTrapLock(instruction) => {
                self.change_partial_trap_lock(
                    &instruction.side_ref,
                    instruction.slot_and_uses_change,
                    instruction.damage_change,
                );
            }
            #[cfg(feature = "doubles")]
            Instruction::SwapSlots(side_ref) => self.get_side(side_ref).swap_slots(),
            #[cfg(feature = "doubles")]
            Instruction::SetSavedMoveTarget(instruction) => {
                self.set_move_target(
                    &instruction.side_ref,
                    instruction.last_used,
                    instruction.new_target,
                );
            }
        }
    }

    pub fn reverse_instructions(&mut self, instructions: &Vec<Instruction>) {
        for i in instructions.iter().rev() {
            self.reverse_one_instruction(i);
        }
    }

    pub fn reverse_one_instruction(&mut self, instruction: &Instruction) {
        match instruction {
            Instruction::Damage(instruction) => {
                self.heal(&instruction.side_ref, instruction.damage_amount)
            }
            Instruction::Switch(instruction) => self.reverse_switch(
                &instruction.side_ref,
                instruction.next_index,
                instruction.previous_index,
            ),
            Instruction::ApplyVolatileStatus(instruction) => {
                self.remove_volatile_status(&instruction.side_ref, instruction.volatile_status)
            }
            Instruction::RemoveVolatileStatus(instruction) => {
                self.apply_volatile_status(&instruction.side_ref, instruction.volatile_status)
            }
            Instruction::ChangeStatus(instruction) => self.change_status(
                &instruction.side_ref,
                instruction.pokemon_index,
                instruction.old_status,
            ),
            #[cfg(feature = "doubles")]
            Instruction::SetBoost(instruction) => self.apply_boost(
                &instruction.side_ref,
                &instruction.stat,
                -instruction.amount,
            ),
            Instruction::Boost(instruction) => self.apply_boost(
                &instruction.side_ref,
                &instruction.stat,
                -1 * instruction.amount,
            ),
            Instruction::ChangeSideCondition(instruction) => self.increment_side_condition(
                &instruction.side_ref,
                &instruction.side_condition,
                -1 * instruction.amount,
            ),
            Instruction::ChangeVolatileStatusDuration(instruction) => self
                .increment_volatile_status_duration(
                    &instruction.side_ref,
                    &instruction.volatile_status,
                    -1 * instruction.amount,
                ),
            Instruction::ChangeWeather(instruction) => self.change_weather(
                instruction.previous_weather,
                instruction.previous_weather_turns_remaining,
            ),
            Instruction::DecrementWeatherTurnsRemaining => {
                self.weather.turns_remaining += 1;
            }
            Instruction::ChangeTerrain(instruction) => self.change_terrain(
                instruction.previous_terrain,
                instruction.previous_terrain_turns_remaining,
            ),
            Instruction::DecrementTerrainTurnsRemaining => {
                self.terrain.turns_remaining += 1;
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            Instruction::Transform(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.copy_transform_fields(&instruction.old);
                active.transform_original = instruction.old_original.clone();
            }
            Instruction::ChangeType(instruction) => {
                self.change_types(&instruction.side_ref, instruction.old_types)
            }
            Instruction::ChangeAbility(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.ability =
                    Abilities::from(active.ability as i16 - instruction.ability_change);
            }
            Instruction::ChangeBaseAbility(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.base_ability =
                    Abilities::from(active.base_ability as i16 - instruction.ability_change);
            }
            Instruction::EnableMove(instruction) => {
                self.disable_move(&instruction.side_ref, &instruction.move_index)
            }
            Instruction::DisableMove(instruction) => {
                self.enable_move(&instruction.side_ref, &instruction.move_index)
            }
            Instruction::Heal(instruction) => {
                self.damage(&instruction.side_ref, instruction.heal_amount)
            }
            Instruction::ChangeItem(instruction) => {
                self.change_item(&instruction.side_ref, instruction.current_item)
            }
            Instruction::ChangeAttack(instruction) => {
                self.get_side(&instruction.side_ref).get_active().attack -= instruction.amount;
            }
            Instruction::ChangeDefense(instruction) => {
                self.get_side(&instruction.side_ref).get_active().defense -= instruction.amount;
            }
            Instruction::ChangeSpecialAttack(instruction) => {
                self.get_side(&instruction.side_ref)
                    .get_active()
                    .special_attack -= instruction.amount;
            }
            Instruction::ChangeSpecialDefense(instruction) => {
                self.get_side(&instruction.side_ref)
                    .get_active()
                    .special_defense -= instruction.amount;
            }
            Instruction::ChangeSpeed(instruction) => {
                self.get_side(&instruction.side_ref).get_active().speed -= instruction.amount;
            }
            Instruction::ChangeWish(instruction) => {
                self.unset_wish(&instruction.side_ref, instruction.wish_amount_change)
            }
            Instruction::DecrementWish(instruction) => self.increment_wish(&instruction.side_ref),
            Instruction::SetFutureSight(instruction) => {
                self.unset_future_sight(&instruction.side_ref, instruction.previous_pokemon_index)
            }
            Instruction::DecrementFutureSight(instruction) => {
                self.increment_future_sight(&instruction.side_ref)
            }
            Instruction::DamageSubstitute(instruction) => {
                self.heal_substitute(&instruction.side_ref, instruction.damage_amount);
            }
            Instruction::ChangeSubstituteHealth(instruction) => {
                self.set_substitute_health(&instruction.side_ref, -1 * instruction.health_change);
            }
            Instruction::SetRestTurns(instruction) => {
                self.set_rest_turn(
                    &instruction.side_ref,
                    instruction.pokemon_index,
                    instruction.previous_turns,
                );
            }
            Instruction::SetSleepTurns(instruction) => {
                self.set_sleep_turn(
                    &instruction.side_ref,
                    instruction.pokemon_index,
                    instruction.previous_turns,
                );
            }
            Instruction::DecrementRestTurns(instruction) => {
                self.increment_rest_turn(&instruction.side_ref);
            }
            Instruction::ToggleTrickRoom(instruction) => {
                self.toggle_trickroom(instruction.previous_trickroom_turns_remaining)
            }
            Instruction::DecrementTrickRoomTurnsRemaining => {
                self.trick_room.turns_remaining += 1;
            }
            Instruction::ToggleSideOneForceSwitch => self.side_one.toggle_force_switch(),
            Instruction::ToggleSideTwoForceSwitch => self.side_two.toggle_force_switch(),
            Instruction::SetSideOneMoveSecondSwitchOutMove(instruction) => {
                self.side_one.switch_out_move_second_saved_move = instruction.previous_choice;
            }
            Instruction::SetSideTwoMoveSecondSwitchOutMove(instruction) => {
                self.side_two.switch_out_move_second_saved_move = instruction.previous_choice;
            }
            Instruction::ToggleBatonPassing(instruction) => match instruction.side_ref {
                SideReference::SideOne => {
                    self.side_one.baton_passing = !self.side_one.baton_passing
                }
                SideReference::SideTwo => {
                    self.side_two.baton_passing = !self.side_two.baton_passing
                }
            },
            Instruction::ToggleShedTailing(instruction) => match instruction.side_ref {
                SideReference::SideOne => self.side_one.shed_tailing = !self.side_one.shed_tailing,
                SideReference::SideTwo => self.side_two.shed_tailing = !self.side_two.shed_tailing,
            },
            Instruction::ToggleTerastallized(instruction) => match instruction.side_ref {
                SideReference::SideOne => self.side_one.get_active().terastallized ^= true,
                SideReference::SideTwo => self.side_two.get_active().terastallized ^= true,
            },
            Instruction::ToggleMegaEvolved(instruction) => match instruction.side_ref {
                SideReference::SideOne => self.side_one.get_active().mega_evolved ^= true,
                SideReference::SideTwo => self.side_two.get_active().mega_evolved ^= true,
            },
            Instruction::SetLastUsedMove(instruction) => {
                self.set_last_used_move(&instruction.side_ref, instruction.previous_last_used_move)
            }
            Instruction::ChangeDamageDealtDamage(instruction) => {
                self.get_side(&instruction.side_ref).damage_dealt.damage -=
                    instruction.damage_change
            }
            Instruction::ChangeDamageDealtMoveCatagory(instruction) => {
                self.get_side(&instruction.side_ref)
                    .damage_dealt
                    .move_category = instruction.previous_move_category
            }
            #[cfg(feature = "doubles")]
            Instruction::ChangeSideOneDamageReceived(difference) => {
                self.side_one
                    .damage_dealt
                    .received
                    .apply_difference(*difference);
            }
            #[cfg(feature = "doubles")]
            Instruction::ChangeSideTwoDamageReceived(difference) => {
                self.side_two
                    .damage_dealt
                    .received
                    .apply_difference(*difference);
            }
            Instruction::ToggleDamageDealtHitSubstitute(instruction) => {
                let side = self.get_side(&instruction.side_ref);
                side.damage_dealt.hit_substitute = !side.damage_dealt.hit_substitute;
            }
            Instruction::DecrementPP(instruction) => self.increment_pp(
                &instruction.side_ref,
                &instruction.move_index,
                &instruction.amount,
            ),
            Instruction::FormeChange(instruction) => {
                let active = self.get_side(&instruction.side_ref).get_active();
                active.id = PokemonName::from(active.id as i16 - instruction.name_change);
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            Instruction::TeamPreviewFaintIndex(side_ref, pkmn_index, previous_id, previous_hp) => {
                let pkmn = &mut self.get_side(side_ref).pokemon[*pkmn_index];
                pkmn.hp = *previous_hp;
                pkmn.id = *previous_id;
            }
            Instruction::ToggleTeamPreview => {
                self.team_preview = !self.team_preview;
            }
            #[cfg(any(feature = "gen2", feature = "gen3"))]
            Instruction::ToggleEndOfTurnPending => {
                self.end_of_turn_pending = !self.end_of_turn_pending;
            }
            #[cfg(feature = "gen1")]
            Instruction::ChangePartialTrapLock(instruction) => {
                self.change_partial_trap_lock(
                    &instruction.side_ref,
                    -instruction.slot_and_uses_change,
                    -instruction.damage_change,
                );
            }
            #[cfg(feature = "doubles")]
            Instruction::SwapSlots(side_ref) => self.get_side(side_ref).swap_slots(),
            #[cfg(feature = "doubles")]
            Instruction::SetSavedMoveTarget(instruction) => {
                self.set_move_target(
                    &instruction.side_ref,
                    instruction.last_used,
                    instruction.previous_target,
                );
            }
        }
    }
}
impl State {
    pub fn pprint(&self) -> String {
        let (side_one_options, side_two_options) = self.root_get_all_options();

        let mut side_one_choices = vec![];
        for option in side_one_options {
            side_one_choices.push(format!("{}", option.to_string(&self.side_one)).to_lowercase());
        }
        let mut side_two_choices = vec![];
        for option in side_two_options {
            side_two_choices.push(format!("{}", option.to_string(&self.side_two)).to_lowercase());
        }
        format!(
            "SideOne {}\n\nvs\n\nSideTwo {}\n\nState:\n  Weather: {:?},{}\n  Terrain: {:?},{}\n  TrickRoom: {},{}\n  UseLastUsedMove: {}\n  UseDamageDealt: {}",
            self.side_one.pprint(side_one_choices),
            self.side_two.pprint(side_two_choices),
            self.weather.weather_type,
            self.weather.turns_remaining,
            self.terrain.terrain_type,
            self.terrain.turns_remaining,
            self.trick_room.active,
            self.trick_room.turns_remaining,
            self.use_last_used_move,
            self.use_damage_dealt,
        )
    }

    pub fn serialize(&self) -> String {
        format!(
            "{}/{}/{}/{}/{}/{}{}",
            self.side_one.serialize(),
            self.side_two.serialize(),
            self.weather.serialize(),
            self.terrain.serialize(),
            self.trick_room.serialize(),
            self.team_preview,
            if cfg!(any(feature = "gen2", feature = "gen3")) && self.end_of_turn_pending {
                "/eot"
            } else {
                ""
            }
        )
    }

    pub fn deserialize(serialized: &str) -> State {
        let split: Vec<&str> = serialized.split("/").collect();
        let mut state = State {
            side_one: Side::deserialize(split[0]),
            side_two: Side::deserialize(split[1]),
            weather: StateWeather::deserialize(split[2]),
            terrain: StateTerrain::deserialize(split[3]),
            trick_room: StateTrickRoom::deserialize(split[4]),
            team_preview: split[5].parse::<bool>().unwrap(),
            end_of_turn_pending: cfg!(any(feature = "gen2", feature = "gen3"))
                && split.get(6) == Some(&"eot"),
            use_damage_dealt: false,
            use_last_used_move: false,
            #[cfg(feature = "doubles")]
            ally_view_foes: None,
        };
        state.set_conditional_mechanics();
        state
    }
}

mod slots {
    use super::checked::*;
    use super::*;
    #[cfg(feature = "doubles")]
    use crate::engine::doubles::turn::force_switch_pending;
    use std::iter::once;

    pub const SINGLES_SIDE_FIELDS: usize = 29;
    pub const DOUBLES_SIDE_FIELDS: usize = 55;
    const MAX_STREAK: i8 = 64;
    const MAX_SINGLES_TOXIC_COUNT: i8 = 100;
    const MAX_DURATION_FIELDS: usize = if cfg!(feature = "doubles") { 8 } else { 6 };
    const MAX_TAUNT_DURATION: i8 = if cfg!(feature = "gen3") { 1 } else { 2 };

    #[cfg(feature = "doubles")]
    #[derive(Debug, PartialEq, Copy, Clone)]
    pub struct BattlePosition {
        pub side: SideReference,
        pub slot: usize,
    }

    #[cfg(feature = "doubles")]
    fn is_flag(value: &i8) -> bool {
        matches!(value, 0 | 1)
    }

    #[cfg(feature = "doubles")]
    impl DoublesOccupantEffects {
        const FIELDS: usize = 5;

        fn encode(&self) -> Vec<i8> {
            vec![
                self.leech_seed_source,
                self.syrup_bomb_turns,
                self.syrup_bomb_source,
                self.octolock_source,
                i8::from(self.booster_activated),
            ]
        }

        fn decode(values: &[i8]) -> Result<Self, String> {
            check(is_flag(&values[4]), "doubles occupant flags", || {
                format!("{:?}", values)
            })?;
            let effects = Self {
                leech_seed_source: values[0],
                syrup_bomb_turns: values[1],
                syrup_bomb_source: values[2],
                octolock_source: values[3],
                booster_activated: values[4] == 1,
            };
            effects.validate()?;
            Ok(effects)
        }

        fn validate(&self) -> Result<(), String> {
            check(
                (0..=4).contains(&self.leech_seed_source)
                    && (0..=3).contains(&self.syrup_bomb_turns)
                    && (0..=12).contains(&self.syrup_bomb_source)
                    && (0..=12).contains(&self.octolock_source),
                "doubles occupant effects",
                || format!("{:?}", self.encode()),
            )
        }
    }

    #[cfg(feature = "doubles")]
    impl DoublesSideEffects {
        fn encode(&self) -> Vec<i8> {
            let mut values = vec![
                i8::from(self.residual_switch),
                i8::from(self.healing_wish[0]),
                i8::from(self.healing_wish[1]),
                self.future_strike_turns[0],
                self.future_strike_source[0],
                self.future_strike_turns[1],
                self.future_strike_source[1],
            ];
            values.extend(self.harvest_berries);
            if self.lunar_dance.iter().any(|flag| *flag) {
                values.extend(self.lunar_dance.map(i8::from));
            }
            values
        }

        fn decode(values: &[i8]) -> Result<Self, String> {
            check(
                values[..3].iter().all(is_flag),
                "doubles side flags",
                || format!("{:?}", values),
            )?;
            let mut effects = Self {
                residual_switch: values[0] == 1,
                healing_wish: [values[1] == 1, values[2] == 1],
                future_strike_turns: [values[3], values[5]],
                future_strike_source: [values[4], values[6]],
                ..Self::default()
            };
            effects.harvest_berries.copy_from_slice(&values[7..13]);
            if values.len() == 15 {
                check(
                    values[13..].iter().all(is_flag),
                    "lunar dance flags",
                    || format!("{:?}", values),
                )?;
                effects.lunar_dance = [values[13] == 1, values[14] == 1];
            }
            effects.validate()?;
            Ok(effects)
        }

        fn validate(&self) -> Result<(), String> {
            use crate::engine::generate_instructions::HARVEST_BERRIES;

            check(
                (0..2).all(|slot| {
                    let (turns, source) = (
                        self.future_strike_turns[slot],
                        self.future_strike_source[slot],
                    );
                    (0..=3).contains(&turns)
                        && (0..=24).contains(&source)
                        && (turns == 0) == (source == 0)
                }) && self
                    .harvest_berries
                    .iter()
                    .all(|code| (0..=HARVEST_BERRIES.len() as i8).contains(code)),
                "doubles side effects",
                || format!("{:?}", self.encode()),
            )
        }
    }

    fn try_pokemon_index(value: &str) -> Result<PokemonIndex, String> {
        pokemon_index_iter()
            .find(|index| index.serialize() == value)
            .ok_or_else(|| invalid("pokemon index", value))
    }

    fn try_move_index(value: &str) -> Result<PokemonMoveIndex, String> {
        use PokemonMoveIndex::*;
        [M0, M1, M2, M3]
            .iter()
            .copied()
            .find(|index| index.serialize() == value)
            .ok_or_else(|| invalid("move index", value))
    }

    trait SlotField: Sized {
        #[cfg(feature = "doubles")]
        fn encode(&self, out: &mut Vec<String>);
        fn decode<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Self, String>;
    }

    macro_rules! slot_field {
        ($ty:ty, $encode:expr, $decode:expr) => {
            impl SlotField for $ty {
                #[cfg(feature = "doubles")]
                fn encode(&self, out: &mut Vec<String>) {
                    out.push(($encode)(self));
                }
                fn decode<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Self, String> {
                    let token = tokens.next().ok_or("missing slot field")?;
                    ($decode)(token)
                }
            }
        };
    }

    slot_field!(i8, |v: &i8| v.to_string(), parse::<i8>);
    slot_field!(i16, |v: &i16| v.to_string(), parse::<i16>);
    slot_field!(bool, |v: &bool| v.to_string(), parse::<bool>);
    slot_field!(Choices, |v: &Choices| v.to_string(), try_choice);
    slot_field!(PokemonIndex, PokemonIndex::serialize, try_pokemon_index);
    slot_field!(
        LastUsedMove,
        LastUsedMove::serialize,
        LastUsedMove::try_deserialize
    );
    slot_field!(
        VolatileStatusBitset,
        VolatileStatusBitset::serialize,
        VolatileStatusBitset::try_deserialize
    );
    slot_field!(
        VolatileStatusDurations,
        VolatileStatusDurations::serialize,
        VolatileStatusDurations::try_deserialize
    );
    #[cfg(feature = "doubles")]
    slot_field!(
        SlotTarget,
        SlotTarget::serialize,
        SlotTarget::try_deserialize
    );

    #[cfg(feature = "doubles")]
    impl SlotTarget {
        pub fn code(&self) -> i8 {
            match self {
                SlotTarget::Foe(0) => 1,
                SlotTarget::Foe(1) => 2,
                SlotTarget::Own(0) => -1,
                SlotTarget::Own(1) => -2,
                _ => 0,
            }
        }

        pub fn from_code(code: i8) -> SlotTarget {
            match code {
                1 | 2 => SlotTarget::Foe(code as usize - 1),
                -2 | -1 => SlotTarget::Own((-code - 1) as usize),
                _ => SlotTarget::None,
            }
        }

        fn is_valid(&self) -> bool {
            matches!(
                self,
                SlotTarget::None | SlotTarget::Foe(0 | 1) | SlotTarget::Own(0 | 1)
            )
        }
    }

    impl<A: SlotField, B: SlotField> SlotField for (A, B) {
        #[cfg(feature = "doubles")]
        fn encode(&self, out: &mut Vec<String>) {
            self.0.encode(out);
            self.1.encode(out);
        }
        fn decode<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Self, String> {
            Ok((A::decode(tokens)?, B::decode(tokens)?))
        }
    }

    macro_rules! active_slot {
        ($($field:ident: $ty:ty),+ $(,)?) => {
            #[derive(Debug, Clone)]
            pub struct ActiveSlot {
                $(pub $field: $ty,)+
                pub protect: i8,
                pub toxic_count: i8,
                #[cfg(feature = "doubles")]
                pub saved_move_target: SlotTarget,
                #[cfg(feature = "doubles")]
                pub damage_dealt: DamageDealt,
            }

            impl ActiveSlot {
                fn from_side(side: &Side) -> ActiveSlot {
                    ActiveSlot {
                        $($field: side.$field.clone(),)+
                        protect: side.side_conditions.protect,
                        toxic_count: side.side_conditions.toxic_count,
                        #[cfg(feature = "doubles")]
                        saved_move_target: side.saved_move_target,
                        #[cfg(feature = "doubles")]
                        damage_dealt: side.damage_dealt.clone(),
                    }
                }

                fn move_into(self, side: &mut Side) {
                    $(side.$field = self.$field;)+
                    side.side_conditions.protect = self.protect;
                    side.side_conditions.toxic_count = self.toxic_count;
                    #[cfg(feature = "doubles")]
                    {
                        side.saved_move_target = self.saved_move_target;
                        side.damage_dealt = self.damage_dealt;
                    }
                }

                #[cfg(feature = "doubles")]
                fn encode(&self, out: &mut Vec<String>) {
                    $(self.$field.encode(out);)+
                    self.protect.encode(out);
                    self.toxic_count.encode(out);
                    self.saved_move_target.encode(out);
                }

                fn decode<'a>(
                    tokens: &mut impl Iterator<Item = &'a str>,
                ) -> Result<ActiveSlot, String> {
                    Ok(ActiveSlot {
                        $($field: SlotField::decode(tokens)?,)+
                        protect: SlotField::decode(tokens)?,
                        toxic_count: SlotField::decode(tokens)?,
                        #[cfg(feature = "doubles")]
                        saved_move_target: SlotField::decode(tokens)?,
                        #[cfg(feature = "doubles")]
                        damage_dealt: DamageDealt::default(),
                    })
                }
            }

            #[cfg(feature = "doubles")]
            impl Side {
                pub fn swap_slots(&mut self) {
                    if let Some(slot) = &mut self.slot_b {
                        $(std::mem::swap(&mut self.$field, &mut slot.$field);)+
                        std::mem::swap(&mut self.side_conditions.protect, &mut slot.protect);
                        std::mem::swap(
                            &mut self.side_conditions.toxic_count,
                            &mut slot.toxic_count,
                        );
                        std::mem::swap(&mut self.saved_move_target, &mut slot.saved_move_target);
                        std::mem::swap(&mut self.damage_dealt, &mut slot.damage_dealt);
                    }
                }
            }
        };
    }

    active_slot!(
        active_index: PokemonIndex,
        volatile_statuses: VolatileStatusBitset,
        volatile_status_durations: VolatileStatusDurations,
        substitute_health: i16,
        attack_boost: i8,
        defense_boost: i8,
        special_attack_boost: i8,
        special_defense_boost: i8,
        speed_boost: i8,
        accuracy_boost: i8,
        evasion_boost: i8,
        wish: (i8, i16),
        future_sight: (i8, PokemonIndex),
        force_switch: bool,
        switch_out_move_second_saved_move: Choices,
        baton_passing: bool,
        shed_tailing: bool,
        force_trapped: bool,
        last_used_move: LastUsedMove,
        slow_uturn_move: bool,
    );

    impl ActiveSlot {
        fn validate_common(&self) -> Result<(), String> {
            let boosts = [
                self.attack_boost,
                self.defense_boost,
                self.special_attack_boost,
                self.special_defense_boost,
                self.speed_boost,
                self.accuracy_boost,
                self.evasion_boost,
            ];
            let d = &self.volatile_status_durations;
            check(
                boosts.iter().all(|boost| (-6..=6).contains(boost)),
                "boosts",
                || format!("{:?}", boosts),
            )?;
            check(
                (0..=5).contains(&d.confusion)
                    && (0..=2).contains(&d.encore)
                    && (0..=2).contains(&d.lockedmove)
                    && (0..=6).contains(&d.slowstart)
                    && (!self
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::SLOWSTART)
                        || d.slowstart >= 1)
                    && (0..=MAX_TAUNT_DURATION).contains(&d.taunt)
                    && (0..=1).contains(&d.yawn)
                    && VolatileStatusDurations::valid_timers(&d.timed),
                "volatile durations",
                || d.serialize(),
            )?;
            #[cfg(feature = "doubles")]
            check(
                (-6..=6).contains(&d.ally_switch_streak) && d.last_move_target.is_valid(),
                "volatile durations",
                || d.serialize(),
            )?;
            check(
                !self
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::ENCORE)
                    || matches!(self.last_used_move, LastUsedMove::Move(_)),
                "last used move with encore",
                || self.last_used_move.serialize(),
            )?;
            let perish_stages = [
                PokemonVolatileStatus::PERISH1,
                PokemonVolatileStatus::PERISH2,
                PokemonVolatileStatus::PERISH3,
                PokemonVolatileStatus::PERISH4,
            ];
            check(
                perish_stages
                    .iter()
                    .filter(|status| self.volatile_statuses.contains(status))
                    .count()
                    <= 1,
                "Perish Song counter",
                || self.volatile_statuses.serialize(),
            )?;
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            check(
                PokemonVolatileStatus::FALLEN
                    .iter()
                    .filter(|status| self.volatile_statuses.contains(status))
                    .count()
                    <= 1,
                "Supreme Overlord counter",
                || self.volatile_statuses.serialize(),
            )?;
            let crit_volatiles = [
                PokemonVolatileStatus::FOCUSENERGY,
                #[cfg(feature = "doubles")]
                PokemonVolatileStatus::DRAGONCHEER1,
                #[cfg(feature = "doubles")]
                PokemonVolatileStatus::DRAGONCHEER2,
            ];
            check(
                crit_volatiles
                    .iter()
                    .filter(|status| self.volatile_statuses.contains(status))
                    .count()
                    <= 1,
                "Focus Energy and Dragon Cheer",
                || self.volatile_statuses.serialize(),
            )?;
            check(
                (0..=MAX_HP).contains(&self.substitute_health),
                "substitute_health",
                || self.substitute_health,
            )?;
            check(
                (0..=2).contains(&self.wish.0) && (0..=MAX_HP).contains(&self.wish.1),
                "wish",
                || format!("{},{}", self.wish.0, self.wish.1),
            )?;
            check(
                (0..=3).contains(&self.future_sight.0),
                "future_sight turns",
                || self.future_sight.0,
            )?;
            #[cfg(feature = "doubles")]
            check(
                self.saved_move_target.is_valid(),
                "saved_move_target",
                || format!("{:?}", self.saved_move_target),
            )?;
            Ok(())
        }

        #[cfg(feature = "doubles")]
        fn validate(&self) -> Result<(), String> {
            self.validate_common()?;
            check((0..=MAX_STREAK).contains(&self.protect), "protect", || {
                self.protect
            })?;
            check(
                (0..=MAX_STREAK).contains(&self.toxic_count),
                "toxic_count",
                || self.toxic_count,
            )
        }
    }

    #[cfg(feature = "doubles")]
    impl Default for ActiveSlot {
        fn default() -> ActiveSlot {
            ActiveSlot::from_side(&Side::default())
        }
    }

    #[cfg(feature = "doubles")]
    impl Side {
        pub(super) fn serialize_doubles_effects(&self, mut conditions: String) -> String {
            let blocks: Vec<Vec<i8>> = once(self.doubles_effects.encode())
                .chain(once(self.damage_dealt.occupant_effects.encode()))
                .chain(
                    self.slot_b
                        .iter()
                        .map(|slot| slot.damage_dealt.occupant_effects.encode()),
                )
                .collect();
            if blocks.iter().flatten().any(|value| *value != 0) {
                let blocks: Vec<String> = blocks
                    .iter()
                    .map(|block| {
                        block
                            .iter()
                            .map(i8::to_string)
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .collect();
                conditions.push_str(";d:");
                conditions.push_str(&blocks.join(":"));
            }
            conditions
        }

        pub fn active_index_of(&self, slot: usize) -> Option<PokemonIndex> {
            match slot {
                0 => Some(self.active_index),
                1 => self.slot_b.as_ref().map(|slot_b| slot_b.active_index),
                _ => None,
            }
        }

        pub fn slot_present(&self, slot: usize) -> bool {
            self.active_index_of(slot).is_some()
        }

        pub fn slot_alive(&self, slot: usize) -> bool {
            self.active_index_of(slot)
                .map_or(false, |index| self.pokemon[index].hp > 0)
        }

        pub fn partner_index(&self) -> Option<PokemonIndex> {
            self.active_index_of(1)
                .filter(|index| self.pokemon[*index].hp > 0)
        }

        pub fn partner(&self) -> Option<&Pokemon> {
            self.partner_index().map(|index| &self.pokemon[index])
        }

        pub fn bench_indices(&self) -> Vec<PokemonIndex> {
            pokemon_index_iter()
                .filter(|index| {
                    self.pokemon[*index].hp > 0
                        && *index != self.active_index
                        && self.active_index_of(1) != Some(*index)
                })
                .collect()
        }

        pub(super) fn serialize_slot_b(&self) -> Option<String> {
            self.slot_b.as_ref().map(|slot_b| {
                let mut out = Vec::with_capacity(DOUBLES_SIDE_FIELDS - SINGLES_SIDE_FIELDS);
                slot_b.encode(&mut out);
                self.saved_move_target.encode(&mut out);
                out.join("=")
            })
        }
    }

    impl Side {
        pub fn try_deserialize(serialized: &str) -> Result<Side, String> {
            let fields: Vec<&str> = serialized
                .split('=')
                .take(DOUBLES_SIDE_FIELDS + 1)
                .collect();
            let has_slot_b = cfg!(feature = "doubles") && fields.len() == DOUBLES_SIDE_FIELDS;
            if fields.len() != SINGLES_SIDE_FIELDS && !has_slot_b {
                let expected = if cfg!(feature = "doubles") {
                    format!("{} or {}", SINGLES_SIDE_FIELDS, DOUBLES_SIDE_FIELDS)
                } else {
                    SINGLES_SIDE_FIELDS.to_string()
                };
                return Err(format!(
                    "side has {} fields, expected {}",
                    fields.len(),
                    expected
                ));
            }
            let conditions = fields[7];
            #[cfg(feature = "doubles")]
            let (conditions, effects) = conditions
                .split_once(";d:")
                .map_or((conditions, None), |(conditions, effects)| {
                    (conditions, Some(effects))
                });
            let conditions = if has_slot_b {
                conditions
            } else {
                conditions.strip_suffix(';').unwrap_or(conditions)
            };
            let side_conditions = SideConditions::try_deserialize(conditions)?;
            let protect = side_conditions.protect.to_string();
            let toxic_count = side_conditions.toxic_count.to_string();
            let tokens = once(fields[6])
                .chain(fields[8..SINGLES_SIDE_FIELDS].iter().copied())
                .chain([protect.as_str(), toxic_count.as_str()]);
            #[cfg(feature = "doubles")]
            let tokens = tokens.chain(once(if has_slot_b {
                fields[DOUBLES_SIDE_FIELDS - 1]
            } else {
                "none"
            }));
            let mut tokens = tokens;
            let slot_a = ActiveSlot::decode(&mut tokens)?;
            slot_a.validate_common()?;
            #[cfg(feature = "doubles")]
            let mut slot_a = slot_a;
            #[cfg(feature = "doubles")]
            let mut slot_b = if has_slot_b {
                let slot = ActiveSlot::decode(
                    &mut fields[SINGLES_SIDE_FIELDS..DOUBLES_SIDE_FIELDS - 1]
                        .iter()
                        .copied(),
                )?;
                slot.validate()?;
                Some(slot)
            } else {
                None
            };
            #[cfg(feature = "doubles")]
            let mut doubles_effects = DoublesSideEffects::default();
            #[cfg(feature = "doubles")]
            if let Some(effects) = effects {
                let blocks = split_exact(
                    effects,
                    ':',
                    if has_slot_b { 3 } else { 2 },
                    "doubles effect blocks",
                )?;
                let side_fields = blocks[0].split(',').count();
                check(
                    matches!(side_fields, 13 | 15),
                    "doubles side effects width",
                    || side_fields.to_string(),
                )?;
                let side_values = parse_all(blocks[0], ',', side_fields, "doubles side effects")?;
                doubles_effects = DoublesSideEffects::decode(&side_values)?;
                for (slot, block) in once(&mut slot_a).chain(slot_b.as_mut()).zip(&blocks[1..]) {
                    let values = parse_all(
                        block,
                        ',',
                        DoublesOccupantEffects::FIELDS,
                        "doubles occupant effects",
                    )?;
                    slot.damage_dealt.occupant_effects = DoublesOccupantEffects::decode(&values)?;
                }
            }

            let mut side = Side {
                #[cfg(feature = "doubles")]
                doubles_effects,
                pokemon: SidePokemon {
                    pkmn: [
                        Pokemon::try_deserialize(fields[0])?,
                        Pokemon::try_deserialize(fields[1])?,
                        Pokemon::try_deserialize(fields[2])?,
                        Pokemon::try_deserialize(fields[3])?,
                        Pokemon::try_deserialize(fields[4])?,
                        Pokemon::try_deserialize(fields[5])?,
                    ],
                },
                side_conditions,
                #[cfg(feature = "doubles")]
                slot_b,
                ..Side::default()
            };
            slot_a.move_into(&mut side);
            #[cfg(feature = "doubles")]
            if side.active_index_of(1) == Some(side.active_index) {
                return Err("both slots have the same active pokemon".to_string());
            }
            Ok(side)
        }

        pub fn validate(&self) -> Result<(), String> {
            self.side_conditions.validate()?;
            #[cfg(feature = "doubles")]
            self.doubles_effects.validate()?;
            #[cfg(feature = "doubles")]
            self.damage_dealt.occupant_effects.validate()?;
            for pkmn in self.pokemon.pkmn.iter() {
                pkmn.validate()?;
            }
            ActiveSlot::from_side(self).validate_common()?;
            #[cfg(feature = "doubles")]
            if let Some(slot_b) = &self.slot_b {
                slot_b.validate()?;
                slot_b.damage_dealt.occupant_effects.validate()?;
                if slot_b.active_index == self.active_index {
                    return Err("both slots have the same active pokemon".to_string());
                }
            }
            Ok(())
        }
    }

    #[cfg(feature = "doubles")]
    impl State {
        pub fn focus_instructions(&self, position: &BattlePosition) -> Vec<Instruction> {
            if position.slot == 1 && self.get_side_immutable(&position.side).slot_b.is_some() {
                vec![Instruction::SwapSlots(position.side)]
            } else {
                vec![]
            }
        }

        pub fn live_active_positions(&self) -> Vec<BattlePosition> {
            let mut positions = Vec::with_capacity(4);
            for side in [SideReference::SideOne, SideReference::SideTwo] {
                let side_ref = self.get_side_immutable(&side);
                for slot in 0..2 {
                    if side_ref.slot_alive(slot) {
                        positions.push(BattlePosition { side, slot });
                    }
                }
            }
            positions
        }

        pub fn active_at(&self, position: &BattlePosition) -> Option<&Pokemon> {
            let side = self.get_side_immutable(&position.side);
            side.active_index_of(position.slot)
                .map(|index| &side.pokemon[index])
                .filter(|pkmn| pkmn.hp > 0)
        }

        fn validate_doubles_limits(&self) -> Result<(), String> {
            for side in [&self.side_one, &self.side_two] {
                let toxic_count = side.side_conditions.toxic_count;
                check(toxic_count <= MAX_STREAK, "toxic_count", || toxic_count)?;
                for pkmn in side.pokemon.pkmn.iter() {
                    check(pkmn.maxhp > 0, "hp", || {
                        format!("{}/{}", pkmn.hp, pkmn.maxhp)
                    })?;
                }
            }
            check(
                self.terrain.turns_remaining >= 0,
                "terrain turns_remaining",
                || self.terrain.turns_remaining,
            )?;
            check(
                self.trick_room.turns_remaining >= 0,
                "trick_room turns_remaining",
                || self.trick_room.turns_remaining,
            )
        }

        fn validate_saved_quash(&self) -> Result<(), String> {
            let marked = [&self.side_one, &self.side_two]
                .iter()
                .flat_map(|side| {
                    once((side.slot_alive(0), ActiveSlot::from_side(side)))
                        .chain(side.slot_b.clone().map(|slot| (side.slot_alive(1), slot)))
                })
                .filter(|(_, slot)| {
                    slot.volatile_statuses
                        .contains(&PokemonVolatileStatus::SAVEDQUASH)
                })
                .collect::<Vec<_>>();
            let valid = match marked.as_slice() {
                [] => true,
                [(alive, slot)] => {
                    is_doubles_state(self)
                        && *alive
                        && slot.switch_out_move_second_saved_move != Choices::NONE
                        && force_switch_pending(self)
                        && !self.side_one.doubles_effects.residual_switch
                }
                _ => false,
            };
            check(valid, "Quash marker", || marked.len())
        }
    }

    impl State {
        pub fn validate(&self) -> Result<(), String> {
            self.side_one.validate()?;
            self.side_two.validate()?;
            self.weather.validate()?;
            self.terrain.validate()?;
            self.trick_room.validate()?;
            self.validate_across_fields()
        }

        fn validate_across_fields(&self) -> Result<(), String> {
            self.validate_team_preview()?;
            #[cfg(feature = "doubles")]
            {
                self.validate_saved_quash()?;
                if is_doubles_state(self) {
                    return self.validate_doubles_limits();
                }
            }
            self.validate_saved_moves()
        }

        fn validate_team_preview(&self) -> Result<(), String> {
            if self.team_preview {
                for (side_name, side) in
                    [("side_one", &self.side_one), ("side_two", &self.side_two)]
                {
                    check(
                        side.pokemon.into_iter().any(|pkmn| pkmn.hp > 0),
                        "team_preview",
                        || format!("{} has no pokemon with hp > 0", side_name),
                    )?;
                }
            }
            Ok(())
        }

        fn validate_saved_moves(&self) -> Result<(), String> {
            for (switching, waiting) in [
                (&self.side_one, &self.side_two),
                (&self.side_two, &self.side_one),
            ] {
                let saved = waiting.switch_out_move_second_saved_move;
                if switching.force_switch && saved != Choices::NONE {
                    let moves = &waiting.get_active_immutable().moves;
                    check(
                        moves.into_iter().any(|mv| mv.id == saved),
                        "switch_out_move_second_saved_move",
                        || saved,
                    )?;
                }
            }
            Ok(())
        }

        pub fn try_load(serialized: &str) -> Result<State, String> {
            match State::try_deserialize(serialized)? {
                #[cfg(feature = "doubles")]
                state if is_doubles_state(&state) => Ok(state),
                _ => Ok(State::deserialize(serialized)),
            }
        }

        pub fn try_deserialize(serialized: &str) -> Result<State, String> {
            let (serialized, end_of_turn_pending) = match serialized.strip_suffix("/eot") {
                Some(rest) if cfg!(any(feature = "gen2", feature = "gen3")) => (rest, true),
                _ => (serialized, false),
            };
            let fields = split_exact(serialized, '/', 6, "state")?;
            let mut state = State {
                side_one: Side::try_deserialize(fields[0])?,
                side_two: Side::try_deserialize(fields[1])?,
                weather: StateWeather::try_deserialize(fields[2])?,
                terrain: StateTerrain::try_deserialize(fields[3])?,
                trick_room: StateTrickRoom::try_deserialize(fields[4])?,
                team_preview: parse(fields[5])?,
                end_of_turn_pending,
                use_damage_dealt: false,
                use_last_used_move: false,
                #[cfg(feature = "doubles")]
                ally_view_foes: None,
            };
            state.validate_across_fields()?;
            state.set_conditional_mechanics();
            Ok(state)
        }
    }

    impl StateWeather {
        pub fn try_deserialize(serialized: &str) -> Result<StateWeather, String> {
            let fields = split_exact(serialized, ';', 2, "weather")?;
            let weather = StateWeather {
                weather_type: parse_enum(Weather::try_from_str, fields[0])?,
                turns_remaining: parse(fields[1])?,
            };
            weather.validate()?;
            Ok(weather)
        }

        fn validate(&self) -> Result<(), String> {
            check(
                (-1..=16).contains(&self.turns_remaining)
                    && (self.weather_type == Weather::NONE || self.turns_remaining != 0),
                "weather turns_remaining",
                || self.turns_remaining,
            )
        }
    }

    impl StateTerrain {
        pub fn try_deserialize(serialized: &str) -> Result<StateTerrain, String> {
            let fields = split_exact(serialized, ';', 2, "terrain")?;
            let terrain = StateTerrain {
                terrain_type: parse_enum(Terrain::try_from_str, fields[0])?,
                turns_remaining: parse(fields[1])?,
            };
            terrain.validate()?;
            Ok(terrain)
        }

        fn validate(&self) -> Result<(), String> {
            check(
                (-1..=16).contains(&self.turns_remaining)
                    && (self.terrain_type == Terrain::NONE || self.turns_remaining > 0),
                "terrain turns_remaining",
                || self.turns_remaining,
            )
        }
    }

    impl StateTrickRoom {
        pub fn try_deserialize(serialized: &str) -> Result<StateTrickRoom, String> {
            let fields = split_exact(serialized, ';', 2, "trick room")?;
            let trick_room = StateTrickRoom {
                active: parse(fields[0])?,
                turns_remaining: parse(fields[1])?,
            };
            trick_room.validate()?;
            Ok(trick_room)
        }

        fn validate(&self) -> Result<(), String> {
            check(
                (-1..=16).contains(&self.turns_remaining)
                    && (!self.active || self.turns_remaining > 0),
                "trick_room turns_remaining",
                || self.turns_remaining,
            )
        }
    }

    impl SideConditions {
        pub fn try_deserialize(serialized: &str) -> Result<SideConditions, String> {
            let v: Vec<i8> = parse_all(serialized, ';', 19, "side conditions")?;
            let sc = SideConditions {
                aurora_veil: v[0],
                crafty_shield: v[1],
                healing_wish: v[2],
                light_screen: v[3],
                lucky_chant: v[4],
                lunar_dance: v[5],
                mat_block: v[6],
                mist: v[7],
                protect: v[8],
                quick_guard: v[9],
                reflect: v[10],
                safeguard: v[11],
                spikes: v[12],
                stealth_rock: v[13],
                sticky_web: v[14],
                tailwind: v[15],
                toxic_count: v[16],
                toxic_spikes: v[17],
                wide_guard: v[18],
            };
            sc.validate()?;
            Ok(sc)
        }

        fn validate(&self) -> Result<(), String> {
            let valid = (0..=8).contains(&self.aurora_veil)
                && (0..=1).contains(&self.crafty_shield)
                && (0..=1).contains(&self.healing_wish)
                && (0..=8).contains(&self.light_screen)
                && (0..=5).contains(&self.lucky_chant)
                && (0..=1).contains(&self.lunar_dance)
                && (0..=1).contains(&self.mat_block)
                && (0..=5).contains(&self.mist)
                && (0..=MAX_STREAK).contains(&self.protect)
                && (0..=1).contains(&self.quick_guard)
                && (0..=8).contains(&self.reflect)
                && (0..=5).contains(&self.safeguard)
                && (0..=3).contains(&self.spikes)
                && (0..=1).contains(&self.stealth_rock)
                && (0..=1).contains(&self.sticky_web)
                && (0..=8).contains(&self.tailwind)
                && (0..=MAX_SINGLES_TOXIC_COUNT).contains(&self.toxic_count)
                && (0..=2).contains(&self.toxic_spikes)
                && (0..=1).contains(&self.wide_guard);
            check(valid, "side conditions", || self.serialize())
        }
    }

    impl VolatileStatusDurations {
        pub fn try_deserialize(serialized: &str) -> Result<VolatileStatusDurations, String> {
            let (serialized, partial_trap_lock) = Self::split_partial_trap_lock(serialized)?;
            let (serialized, timed) = Self::split_timed(serialized)?;
            let count = serialized.split(';').count();
            if !(6..=MAX_DURATION_FIELDS).contains(&count) {
                return Err(invalid("volatile durations", serialized));
            }
            let v: Vec<i8> = parse_all(serialized, ';', count, "volatile durations")?;
            #[cfg(feature = "doubles")]
            let target = v.get(7).copied().unwrap_or_default();
            #[cfg(feature = "doubles")]
            if !(-2..=2).contains(&target) {
                return Err(invalid("last move target", serialized));
            }
            Ok(VolatileStatusDurations {
                confusion: v[0],
                encore: v[1],
                lockedmove: v[2],
                slowstart: v[3],
                taunt: v[4],
                yawn: v[5],
                timed,
                partial_trap_lock,
                #[cfg(feature = "doubles")]
                ally_switch_streak: v.get(6).copied().unwrap_or_default(),
                #[cfg(feature = "doubles")]
                last_move_target: SlotTarget::from_code(target),
            })
        }
    }

    impl VolatileStatusBitset {
        pub fn try_deserialize(serialized: &str) -> Result<VolatileStatusBitset, String> {
            let mut bitset = VolatileStatusBitset::default();
            for name in serialized.split_terminator(':') {
                bitset.insert(parse_enum(PokemonVolatileStatus::try_from_str, name)?);
            }
            Ok(bitset)
        }
    }

    impl LastUsedMove {
        pub fn try_deserialize(serialized: &str) -> Result<LastUsedMove, String> {
            match serialized.split_once(':') {
                Some(("move", "none")) => Ok(LastUsedMove::None),
                Some(("move", "none;attempted")) => Ok(LastUsedMove::Attempted),
                Some(("move", index)) => Ok(LastUsedMove::Move(try_move_index(index)?)),
                Some(("switch", index)) => Ok(LastUsedMove::Switch(try_pokemon_index(index)?)),
                _ => Err(invalid("last used move", serialized)),
            }
        }
    }
}

mod checked {
    use super::*;
    use crate::engine::generate_instructions::MAX_SLEEP_TURNS;
    use std::fmt::Display;

    pub(super) const MAX_HP: i16 = 2047;
    const MAX_STAT: i16 = 4095;
    const MIN_PP: i8 = -16;
    const MAX_PP: i8 = 64;

    pub(super) fn invalid(what: &str, value: &str) -> String {
        format!("invalid {}: {}", what, value)
    }

    pub(super) fn check<D: Display>(
        valid: bool,
        what: &str,
        value: impl FnOnce() -> D,
    ) -> Result<(), String> {
        if valid {
            Ok(())
        } else {
            Err(invalid(what, &value().to_string()))
        }
    }

    pub(super) fn parse<T: FromStr>(value: &str) -> Result<T, String> {
        value
            .parse::<T>()
            .map_err(|_| invalid(std::any::type_name::<T>(), value))
    }

    pub(super) fn parse_enum<T>(
        try_from_str: fn(&str) -> Option<T>,
        value: &str,
    ) -> Result<T, String> {
        try_from_str(value).ok_or_else(|| invalid(std::any::type_name::<T>(), value))
    }

    pub(super) fn split_exact<'a>(
        serialized: &'a str,
        separator: char,
        count: usize,
        what: &str,
    ) -> Result<Vec<&'a str>, String> {
        let fields: Vec<&str> = serialized.split(separator).take(count + 1).collect();
        if fields.len() != count {
            return Err(format!(
                "{} has {} fields, expected {}",
                what,
                fields.len(),
                count
            ));
        }
        Ok(fields)
    }

    pub(super) fn parse_all<T: FromStr>(
        serialized: &str,
        separator: char,
        count: usize,
        what: &str,
    ) -> Result<Vec<T>, String> {
        split_exact(serialized, separator, count, what)?
            .into_iter()
            .map(parse)
            .collect()
    }

    pub(super) fn try_choice(value: &str) -> Result<Choices, String> {
        parse_enum(Choices::try_from_str, value)
    }

    impl Move {
        pub fn try_deserialize(serialized: &str) -> Result<Move, String> {
            let fields = split_exact(serialized, ';', 3, "move")?;
            let id = try_choice(fields[0])?;
            let mv = Move {
                id,
                disabled: parse(fields[1])?,
                pp: parse(fields[2])?,
                choice: MOVES
                    .get(&id)
                    .ok_or_else(|| invalid("move", fields[0]))?
                    .to_owned(),
            };
            mv.validate()?;
            Ok(mv)
        }

        fn validate(&self) -> Result<(), String> {
            check((MIN_PP..=MAX_PP).contains(&self.pp), "pp", || self.pp)?;
            #[cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]
            check(
                !self.choice.flags.charge
                    || crate::engine::choice_effects::try_charge_choice_to_volatile(&self.id)
                        .is_some(),
                "move",
                || self.id,
            )?;
            #[cfg(feature = "gen1")]
            {
                let uses_spd_boost = self
                    .choice
                    .boost
                    .as_ref()
                    .is_some_and(|boost| boost.boosts.special_defense != 0)
                    || self.choice.secondaries.as_ref().is_some_and(|secondaries| {
                        secondaries.iter().any(|secondary| {
                            matches!(
                                &secondary.effect,
                                crate::choices::Effect::Boost(boosts) if boosts.special_defense != 0
                            )
                        })
                    });
                check(!uses_spd_boost, "move", || self.id)?;
            }
            Ok(())
        }
    }

    impl TransformData {
        pub fn try_from_wire(serialized: &str) -> Result<TransformData, String> {
            split_exact(serialized, ',', 29, "transform snapshot")?;
            Pokemon::try_deserialize(serialized).map(|pokemon| Self::from_pokemon(&pokemon))
        }

        pub fn try_from_text(field: &str) -> Result<TransformData, String> {
            if field.contains(',') {
                return Err(invalid("transform snapshot", field));
            }
            Self::try_from_wire(&field.replace('~', ","))
        }
    }

    impl Pokemon {
        pub fn try_deserialize(serialized: &str) -> Result<Pokemon, String> {
            let (serialized, transform_original) = match serialized.split_once(",t:") {
                Some((pokemon, snapshot)) => (
                    pokemon,
                    Some(Box::new(TransformData::try_from_text(snapshot)?)),
                ),
                None => (serialized, None),
            };
            let f = split_exact(serialized, ',', 29, "pokemon")?;
            let evs = if f[12].is_empty() {
                DEFAULT_EVS
            } else {
                let v: Vec<u8> = parse_all(f[12], ';', 6, "evs")?;
                (v[0], v[1], v[2], v[3], v[4], v[5])
            };
            let pokemon = Pokemon {
                transform_original,
                id: parse_enum(PokemonName::try_from_str, f[0])?,
                level: parse(f[1])?,
                types: (
                    parse_enum(PokemonType::try_from_str, f[2])?,
                    parse_enum(PokemonType::try_from_str, f[3])?,
                ),
                base_types: (
                    parse_enum(PokemonType::try_from_str, f[4])?,
                    parse_enum(PokemonType::try_from_str, f[5])?,
                ),
                hp: parse(f[6])?,
                maxhp: parse(f[7])?,
                ability: parse_enum(Abilities::try_from_str, f[8])?,
                base_ability: parse_enum(Abilities::try_from_str, f[9])?,
                item: parse_enum(Items::try_from_str, f[10])?,
                nature: parse_enum(PokemonNature::try_from_str, f[11])?,
                evs,
                attack: parse(f[13])?,
                defense: parse(f[14])?,
                special_attack: parse(f[15])?,
                special_defense: parse(f[16])?,
                speed: parse(f[17])?,
                status: parse_enum(PokemonStatus::try_from_str, f[18])?,
                rest_turns: parse(f[19])?,
                sleep_turns: parse(f[20])?,
                weight_kg: parse(f[21])?,
                moves: PokemonMoves {
                    m0: Move::try_deserialize(f[22])?,
                    m1: Move::try_deserialize(f[23])?,
                    m2: Move::try_deserialize(f[24])?,
                    m3: Move::try_deserialize(f[25])?,
                },
                mega_evolved: parse(f[26])?,
                terastallized: parse(f[27])?,
                tera_type: parse_enum(PokemonType::try_from_str, f[28])?,
            };
            pokemon.validate()?;
            Ok(pokemon)
        }

        pub(super) fn validate(&self) -> Result<(), String> {
            #[cfg(feature = "gen1")]
            check(self.id.try_base_speed().is_some(), "species", || self.id)?;
            #[cfg(any(feature = "gen1", feature = "gen2"))]
            {
                let types = [
                    self.types.0,
                    self.types.1,
                    self.base_types.0,
                    self.base_types.1,
                ];
                check(!types.contains(&PokemonType::STELLAR), "types", || {
                    format!("{:?}", types)
                })?;
            }
            check((1..=100).contains(&self.level), "level", || self.level)?;
            #[cfg(feature = "champions")]
            {
                let (hp, attack, defense, special_attack, special_defense, speed) = self.evs;
                let points = [hp, attack, defense, special_attack, special_defense, speed];
                check(
                    points.iter().all(|&value| value <= 32),
                    "Champions stat points",
                    || format!("{points:?}"),
                )?;
            }
            check(
                (0..=MAX_HP).contains(&self.maxhp) && (0..=self.maxhp).contains(&self.hp),
                "hp",
                || format!("{}/{}", self.hp, self.maxhp),
            )?;
            let stats = [
                self.attack,
                self.defense,
                self.special_attack,
                self.special_defense,
                self.speed,
            ];
            check(
                stats.iter().all(|stat| (1..=MAX_STAT).contains(stat)),
                "stats",
                || format!("{:?}", stats),
            )?;
            check(
                self.weight_kg.is_finite() && self.weight_kg >= 0.0,
                "weight_kg",
                || self.weight_kg,
            )?;
            check((0..=3).contains(&self.rest_turns), "rest_turns", || {
                self.rest_turns
            })?;
            check(
                (0..=MAX_SLEEP_TURNS).contains(&self.sleep_turns),
                "sleep_turns",
                || self.sleep_turns,
            )?;
            for mv in self.moves.into_iter() {
                mv.validate()?;
            }
            match &self.transform_original {
                Some(original) => original.to_pokemon().validate(),
                None => Ok(()),
            }
        }
    }
}
