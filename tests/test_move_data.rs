use poke_engine::choices::{Choices, MOVES};

#[test]
fn swagger_accuracy_follows_the_generation() {
    let expected = if cfg!(any(
        feature = "gen1",
        feature = "gen2",
        feature = "gen3",
        feature = "gen4",
        feature = "gen5",
        feature = "gen6"
    )) {
        90.0
    } else {
        85.0
    };

    assert_eq!(MOVES[&Choices::SWAGGER].accuracy, expected);
}

#[test]
fn take_down_recoil_is_a_quarter_of_the_damage() {
    assert_eq!(MOVES[&Choices::TAKEDOWN].recoil, Some(0.25));
}

#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
#[test]
fn guaranteed_accuracy_table_matches_showdown() {
    let always = "ACIDARMOR ACUPRESSURE AERIALACE AFTERYOU AGILITY ALLYSWITCH AMNESIA AQUARING \
        AROMATHERAPY AROMATICMIST ASSIST AURASPHERE AURORAVEIL AUTOTOMIZE BANEFULBUNKER \
        BARRIER BATONPASS BELLYDRUM BESTOW BIDE BLOCK BULKUP BURNINGBULWARK CALMMIND \
        CAMOUFLAGE CELEBRATE CHARGE CHILLYRECEPTION CLEARSMOG COACHING COIL CONFIDE \
        CONVERSION CONVERSION2 COPYCAT COSMICPOWER COTTONGUARD CRAFTYSHIELD CURSE \
        DECORATE DEFENDORDER DEFENSECURL DEFOG DESTINYBOND DETECT DISARMINGVOICE \
        DOUBLETEAM DRAGONCHEER DRAGONDANCE ELECTRICTERRAIN ELECTRIFY ENDURE FAIRYLOCK \
        FALSESURRENDER FEINTATTACK FILLETAWAY FLORALHEALING FLOWERSHIELD FLOWERTRICK \
        FOCUSENERGY FOLLOWME FORESIGHT GEARUP GEOMANCY GRASSYTERRAIN GRAVITY GROWTH \
        GRUDGE GUARDSPLIT GUARDSWAP HAIL HAPPYHOUR HARDEN HAZE HEALBELL HEALINGWISH \
        HEALORDER HEALPULSE HEARTSWAP HELPINGHAND HOLDHANDS HONECLAWS HOWL \
        HYPERSPACEFURY HYPERSPACEHOLE IMPRISON INGRAIN INSTRUCT IONDELUGE IRONDEFENSE \
        JUNGLEHEALING KINGSSHIELD KOWTOWCLEAVE LASERFOCUS LIFEDEW LIGHTSCREEN LOCKON \
        LUCKYCHANT LUNARBLESSING LUNARDANCE MAGICALLEAF MAGICCOAT MAGICROOM MAGNETBOMB \
        MAGNETICFLUX MAGNETRISE MATBLOCK MEANLOOK MEDITATE MEFIRST METRONOME MILKDRINK \
        MIMIC MINDREADER MINIMIZE MIRACLEEYE MIRRORMOVE MIST MISTYTERRAIN MOONLIGHT \
        MORNINGSUN MUDSPORT NASTYPLOT NATUREPOWER NORETREAT ODORSLEUTH PAINSPLIT \
        PERISHSONG PIKAPAPOW PLAYNICE POWERSHIFT POWERSPLIT POWERSWAP POWERTRICK \
        PROTECT PSYCHICTERRAIN PSYCHUP PURIFY QUICKGUARD QUIVERDANCE RAGEPOWDER \
        RAINDANCE RECOVER RECYCLE REFLECT REFLECTTYPE REFRESH REST REVIVALBLESSING \
        ROCKPOLISH ROLEPLAY ROOST ROTOTILLER SAFEGUARD SANDSTORM SHADOWPUNCH SHARPEN \
        SHEDTAIL SHELLSMASH SHELTER SHIFTGEAR SHOCKWAVE SHOREUP SILKTRAP SKETCH \
        SKILLSWAP SLACKOFF SLEEPTALK SMARTSTRIKE SNATCH SNOWSCAPE SOFTBOILED SPEEDSWAP \
        SPICYEXTRACT SPIDERWEB SPIKES SPIKYSHIELD SPLASH SPOTLIGHT STEALTHROCK \
        STICKYWEB STOCKPILE STRUGGLE STUFFCHEEKS SUBSTITUTE SUNNYDAY SWALLOW SWIFT \
        SWORDSDANCE SYNTHESIS TACHYONCUTTER TAILGLOW TAILWIND TAKEHEART TEARFULLOOK \
        TEATIME TELEKINESIS TELEPORT TIDYUP TOPSYTURVY TOXICSPIKES TRANSFORM TRICKROOM \
        TRUMPCARD VEEVEEVOLLEY VICTORYDANCE VITALTHROW WATERSPORT WIDEGUARD WISH \
        WITHDRAW WONDERROOM WORKUP YAWN";
    let phazing = if cfg!(any(feature = "gen4", feature = "gen5")) {
        ""
    } else {
        "ROAR WHIRLWIND"
    };
    let champions = if cfg!(feature = "champions") {
        "CLANGOROUSSOUL"
    } else {
        ""
    };
    let mut expected: Vec<_> = [always, phazing, champions]
        .iter()
        .flat_map(|names| names.split_whitespace())
        .collect();
    expected.sort_unstable();
    let mut actual: Vec<_> = MOVES
        .iter()
        .filter(|(_, choice)| choice.accuracy == f32::INFINITY)
        .map(|(id, _)| id.to_string())
        .collect();
    actual.sort_unstable();

    assert_eq!(actual, expected);
}

#[cfg(feature = "doubles")]
#[test]
fn bypass_substitute_moves_match_showdown() {
    let mut flagged: Vec<String> = MOVES
        .iter()
        .filter(|(_, choice)| choice.flags.bypasssub)
        .map(|(id, _)| format!("{id:?}"))
        .collect();
    flagged.sort_unstable();
    let always = "AFTERYOU ALLURINGVOICE AROMATICMIST ATTRACT BOOMBURST CLANGINGSCALES COACHING \
        CONFIDE CONVERSION2 DEFOG DESTINYBOND DISABLE DISARMINGVOICE DRAGONCHEER EERIESPELL \
        ENCORE FAIRYLOCK FORESIGHT GEARUP GRUDGE GUARDSWAP HAZE HEARTSWAP HELPINGHAND HOLDHANDS \
        HYPERSPACEFURY HYPERSPACEHOLE IMPRISON INSTRUCT JUNGLEHEALING LIFEDEW MAGNETICFLUX \
        MEFIRST MIRACLEEYE NOBLEROAR ODORSLEUTH OVERDRIVE PARTINGSHOT PLAYNICE POWDER \
        POWERSWAP PSYCHICNOISE PSYCHUP REFLECTTYPE ROAR ROLEPLAY SKETCH SKILLSWAP SNATCH \
        SPARKLINGARIA SPECTRALTHIEF SPEEDSWAP SPITE TAUNT TEATIME TORCHSONG TORMENT WHIRLWIND";
    let from_gen6 = if cfg!(any(feature = "gen4", feature = "gen5")) {
        ""
    } else {
        "BESTOW BUGBUZZ CHATTER ECHOEDVOICE GRASSWHISTLE GROWL HEALBELL HYPERVOICE METALSOUND \
        PERISHSONG RELICSONG ROUND SCREECH SING SNARL SNORE SUPERSONIC UPROAR"
    };
    let generation = if cfg!(feature = "gen4") {
        "TRANSFORM"
    } else {
        "CURSE MIMIC"
    };
    let champions = if cfg!(feature = "champions") {
        "HOWL"
    } else {
        ""
    };
    let mut expected: Vec<&str> = [always, from_gen6, generation, champions]
        .iter()
        .flat_map(|names| names.split_whitespace())
        .collect();
    expected.sort_unstable();

    assert_eq!(flagged, expected);
}

#[cfg(any(feature = "gen2", feature = "gen3"))]
#[test]
fn faster_quick_attack_moves_before_slower_extreme_speed() {
    use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
    use poke_engine::engine::state::MoveChoice;
    use poke_engine::instruction::Instruction;
    use poke_engine::state::{PokemonMoveIndex, SideReference, State};

    let mut state = State::default();
    state.side_one.get_active().speed = 50;
    state.side_two.get_active().speed = 200;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::EXTREMESPEED);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::QUICKATTACK);

    let branches = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    assert!(!branches.is_empty());
    for branch in branches {
        let first_damage = branch.instruction_list.iter().find_map(|i| match i {
            Instruction::Damage(damage) => Some(damage.side_ref),
            _ => None,
        });
        assert_eq!(first_damage, Some(SideReference::SideOne));
    }
}

#[cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]
mod showdown_table {
    use poke_engine::choices::{Choice, Choices, Effect, Secondary, StatBoosts, MOVES};
    use poke_engine::state::PokemonStatus;
    use std::collections::BTreeSet;
    use std::str::FromStr;

    #[cfg(feature = "gen1")]
    const MOVE_DATA: &str = include_str!("fixtures/gen1_move_data.txt");
    #[cfg(feature = "gen2")]
    const MOVE_DATA: &str = include_str!("fixtures/gen2_move_data.txt");
    #[cfg(feature = "gen3")]
    const MOVE_DATA: &str = include_str!("fixtures/gen3_move_data.txt");

    const FIELDS: [&str; 9] = [
        "base_power",
        "accuracy",
        "priority",
        "drain",
        "recoil",
        "flags",
        "boosts",
        "status",
        "secondaries",
    ];

    const NEVER_MISSES: &str = "true";
    const NEVER_MISSES_IN_THE_TABLE: [&str; 2] = ["100", "inf"];

    const EXCEPTIONS: &[(&str, &str, &[Choices])] = &[
        (
            "flags",
            "heal only affects the Shell Bell check of a fainted user",
            &[
                Choices::ABSORB,
                Choices::DREAMEATER,
                Choices::GIGADRAIN,
                Choices::LEECHLIFE,
                Choices::MEGADRAIN,
            ],
        ),
        (
            "flags",
            "reflectable, wind and bullet are not read before gen4",
            &[
                Choices::DISABLE,
                Choices::ENCORE,
                Choices::FORESIGHT,
                Choices::ODORSLEUTH,
                Choices::ROAR,
                Choices::ROCKBLAST,
                Choices::SPIKES,
                Choices::SPITE,
                Choices::TAUNT,
                Choices::TORMENT,
                Choices::WHIRLWIND,
            ],
        ),
        (
            "boosts",
            "the table holds the non-Ghost effect of Curse",
            &[Choices::CURSE],
        ),
        (
            "base_power",
            "the power depends on battle data",
            &[Choices::HIDDENPOWER, Choices::RETURN],
        ),
        #[cfg(feature = "gen1")]
        (
            "base_power",
            "Showdown uses power 1 for damage computed by a callback",
            &[
                Choices::COUNTER,
                Choices::DRAGONRAGE,
                Choices::NIGHTSHADE,
                Choices::PSYWAVE,
                Choices::SEISMICTOSS,
                Choices::SONICBOOM,
                Choices::SUPERFANG,
            ],
        ),
        #[cfg(feature = "gen1")]
        (
            "secondaries",
            "Showdown rolls 85 of 256, stored as 33.2 percent",
            &[
                Choices::ACID,
                Choices::AURORABEAM,
                Choices::BUBBLE,
                Choices::BUBBLEBEAM,
                Choices::CONSTRICT,
            ],
        ),
        #[cfg(feature = "gen1")]
        (
            "secondaries",
            "the gen1 Special stat is held as Special Attack",
            &[Choices::PSYCHIC],
        ),
        #[cfg(feature = "gen1")]
        (
            "boosts",
            "the gen1 Special stat is held as Special Attack",
            &[Choices::AMNESIA, Choices::GROWTH],
        ),
        #[cfg(feature = "gen2")]
        (
            "secondaries",
            "the item theft is implemented in code",
            &[Choices::THIEF],
        ),
        #[cfg(any(feature = "gen2", feature = "gen3"))]
        (
            "secondaries",
            "approximated as three separate status chances",
            &[Choices::TRIATTACK],
        ),
    ];

    #[test]
    fn move_table_matches_showdown() {
        let mut names = BTreeSet::new();
        let mut differences = Vec::new();
        for line in MOVE_DATA.lines() {
            let values: Vec<&str> = line.split('|').collect();
            let move_id = Choices::from_str(values[0]).unwrap();
            assert_eq!(move_id.to_string(), values[0]);
            assert_eq!(values.len(), FIELDS.len() + 1, "{line}");
            names.insert(values[0].to_string());
            let choice = &MOVES[&move_id];
            let actual = describe(choice);
            for (index, field) in FIELDS.iter().enumerate() {
                let expected = values[index + 1];
                let matches = if expected == NEVER_MISSES {
                    if choice.aims_at_opponent() {
                        choice.accuracy == f32::INFINITY
                    } else {
                        NEVER_MISSES_IN_THE_TABLE.contains(&actual[index].as_str())
                    }
                } else {
                    expected == actual[index]
                };
                if !matches {
                    differences.push((*field, values[0], expected, actual[index].clone()));
                }
            }
        }
        let exceptions: BTreeSet<(&str, String)> = EXCEPTIONS
            .iter()
            .flat_map(|(field, _, ids)| ids.iter().map(move |id| (*field, id.to_string())))
            .filter(|(_, name)| names.contains(name))
            .collect();
        let found: BTreeSet<(&str, String)> = differences
            .iter()
            .map(|(field, name, _, _)| (*field, name.to_string()))
            .collect();

        let unexpected: Vec<_> = differences
            .iter()
            .filter(|(field, name, _, _)| !exceptions.contains(&(*field, name.to_string())))
            .collect();
        let stale: Vec<_> = exceptions.difference(&found).collect();

        assert!(
            unexpected.is_empty() && stale.is_empty(),
            "(field, move, Showdown, engine): {:#?}\nstale exceptions: {:?}",
            unexpected,
            stale
        );
    }

    fn describe(choice: &Choice) -> [String; 9] {
        let fraction = |value: Option<f32>| value.map_or("-".to_string(), number);
        let target_boosts = choice.boost.as_ref().map_or(Vec::new(), |boost| {
            stages(&boost.boosts)
                .into_iter()
                .map(|stage| format!("{:?}:{}", boost.target, stage))
                .collect()
        });
        [
            number(choice.base_power),
            number(choice.accuracy),
            choice.priority.to_string(),
            fraction(choice.drain),
            fraction(choice.recoil),
            list(flags(choice), ","),
            list(target_boosts, ","),
            choice.status.as_ref().map_or("-".to_string(), |status| {
                format!("{:?}:{}", status.target, status_code(&status.status))
            }),
            list(
                choice.secondaries.iter().flatten().map(secondary).collect(),
                ";",
            ),
        ]
    }

    fn number(value: f32) -> String {
        format!("{}", (value * 100.0).round() / 100.0)
    }

    fn list(mut values: Vec<String>, separator: &str) -> String {
        values.sort();
        if values.is_empty() {
            "-".to_string()
        } else {
            values.join(separator)
        }
    }

    fn flags(choice: &Choice) -> Vec<String> {
        let flags = &choice.flags;
        [
            ("bite", flags.bite),
            ("bullet", flags.bullet),
            ("charge", flags.charge),
            ("contact", flags.contact),
            ("drag", flags.drag),
            ("heal", flags.heal),
            ("pivot", flags.pivot),
            ("powder", flags.powder),
            ("protect", flags.protect),
            ("pulse", flags.pulse),
            ("punch", flags.punch),
            ("recharge", flags.recharge),
            ("reflectable", flags.reflectable),
            ("slicing", flags.slicing),
            ("sound", flags.sound),
            ("wind", flags.wind),
        ]
        .iter()
        .filter(|(_, set)| *set)
        .map(|(name, _)| name.to_string())
        .collect()
    }

    fn stages(boosts: &StatBoosts) -> Vec<String> {
        [
            ("atk", boosts.attack),
            ("def", boosts.defense),
            ("spa", boosts.special_attack),
            ("spd", boosts.special_defense),
            ("spe", boosts.speed),
            ("accuracy", boosts.accuracy),
            ("evasion", boosts.evasion),
        ]
        .iter()
        .filter(|(_, amount)| *amount != 0)
        .map(|(stat, amount)| format!("{}{:+}", stat, amount))
        .collect()
    }

    fn status_code(status: &PokemonStatus) -> &'static str {
        match status {
            PokemonStatus::NONE => "none",
            PokemonStatus::BURN => "brn",
            PokemonStatus::SLEEP => "slp",
            PokemonStatus::FREEZE => "frz",
            PokemonStatus::PARALYZE => "par",
            PokemonStatus::POISON => "psn",
            PokemonStatus::TOXIC => "tox",
        }
    }

    fn secondary(secondary: &Secondary) -> String {
        let effect = match &secondary.effect {
            Effect::Boost(boosts) => format!("boost={}", list(stages(boosts), ",")),
            Effect::Status(status) => format!("status={}", status_code(status)),
            Effect::VolatileStatus(volatile) => {
                format!("volatile={}", format!("{:?}", volatile).to_lowercase())
            }
            Effect::Heal(_) => "heal".to_string(),
            Effect::RemoveItem => "removeitem".to_string(),
        };
        format!(
            "{}:{:?}:{}",
            number(secondary.chance),
            secondary.target,
            effect
        )
    }
}
