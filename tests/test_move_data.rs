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
