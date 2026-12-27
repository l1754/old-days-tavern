use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
use std::sync::Arc;

fn setup(extra: &[&str]) -> Game {
    let content = Arc::new(game_content::classic_classes_v3().unwrap());
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = extra.iter().map(|id| CardId::from(*id)).collect();
        for choice in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == choice.card_id).count()
                    < usize::from(choice.max_copies)
            {
                deck.push(choice.card_id.clone());
            }
        }
        deck
    });
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 68,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn ready(game: &mut Game, player: PlayerId) {
    set_active(game, player);
    game.pm(player).mana = 10;
    game.pm(player).max_mana = 10;
}

fn cast(game: &mut Game, player: PlayerId, id: &str, target: Option<Target>) {
    ready(game, player);
    let card = hand(game, player, id);
    apply(
        game,
        player,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
}

fn play_minion(game: &mut Game, player: PlayerId, id: &str) {
    ready(game, player);
    let card = hand(game, player, id);
    apply(
        game,
        player,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
}

fn board_ids(game: &Game, player: PlayerId) -> Vec<String> {
    game.p(player)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

#[test]
fn wild_pyromancer_damages_every_minion_after_the_spell_resolves() {
    let mut g = setup(&["NEW1_020", "CS2_029", "CS2_120"]);
    let pyro = minion(&mut g, PlayerId::One, "NEW1_020");
    let croc = minion(&mut g, PlayerId::Two, "CS2_120");
    cast(
        &mut g,
        PlayerId::One,
        "CS2_029",
        Some(Target::Hero(PlayerId::Two)),
    );
    let (owner, index) = g.locate(pyro).unwrap();
    assert_eq!(g.p(owner).board[index].damage, 1);
    let (owner, index) = g.locate(croc).unwrap();
    assert_eq!(g.p(owner).board[index].damage, 1);
    // The spell resolved first (6 damage), then only minions took 1.
    assert_eq!(g.p(PlayerId::Two).health, 24);
    assert_eq!(g.p(PlayerId::One).health, 30);
}

#[test]
fn wild_pyromancer_kills_a_one_health_minion_and_silence_disables_it() {
    let mut g = setup(&["NEW1_020", "CS2_024", "CS2_171", "CS2_120"]);
    minion(&mut g, PlayerId::One, "NEW1_020");
    minion(&mut g, PlayerId::Two, "CS2_171");
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    assert!(board_ids(&g, PlayerId::Two).is_empty(), "1/1 boar must die");

    let mut g = setup(&["NEW1_020", "CS2_024", "CS2_171", "CS2_120"]);
    let pyro = minion(&mut g, PlayerId::One, "NEW1_020");
    let croc = minion(&mut g, PlayerId::Two, "CS2_120");
    let (owner, index) = g.locate(pyro).unwrap();
    g.pm(owner).board[index].silenced = true;
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    let (owner, index) = g.locate(croc).unwrap();
    assert_eq!(
        g.p(owner).board[index].damage,
        0,
        "silenced source is inert"
    );
}

#[test]
fn violet_teacher_summons_an_apprentice_after_each_spell() {
    let mut g = setup(&["NEW1_026", "CS2_024", "CS2_024"]);
    let teacher = minion(&mut g, PlayerId::One, "NEW1_026");
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    let ids = board_ids(&g, PlayerId::One);
    assert_eq!(ids, vec!["NEW1_026", "NEW1_026t", "NEW1_026t"]);
    for body in &g.observe(PlayerId::One).players[0].board[1..] {
        assert!(body.summoning_sick, "apprentices enter summoning sick");
        assert_eq!(body.card_id.0, "NEW1_026t");
        assert_eq!(
            g.content.card(&body.card_id).unwrap().kind,
            CardKind::Minion
        );
    }
    assert!(g.locate(teacher).is_some());

    // A silenced teacher stays silent.
    let mut g = setup(&["NEW1_026", "CS2_024"]);
    let teacher = minion(&mut g, PlayerId::One, "NEW1_026");
    let (owner, index) = g.locate(teacher).unwrap();
    g.pm(owner).board[index].silenced = true;
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    assert_eq!(board_ids(&g, PlayerId::One), vec!["NEW1_026"]);
}

#[test]
fn mana_addict_attack_lasts_only_until_the_turn_ends() {
    let mut g = setup(&["EX1_055", "CS2_024"]);
    let addict = minion(&mut g, PlayerId::One, "EX1_055");
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    let view = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.handle == g.handle(PlayerId::One, addict))
        .cloned()
        .unwrap();
    assert_eq!(view.attack, 3, "1 base + 2 temporary attack");
    set_active(&mut g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let view = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_055")
        .cloned()
        .unwrap();
    assert_eq!(view.attack, 1, "temporary attack expires with the turn");
}

#[test]
fn ragnaros_cannot_attack_and_hits_one_random_enemy_at_own_turn_end() {
    let mut hits = 0;
    let mut body_hits = 0;
    for seed in 0..12 {
        let mut g = setup(&["EX1_298", "CS2_182"]);
        g.state.rng = Rng::new(seed);
        let rag = minion(&mut g, PlayerId::One, "EX1_298");
        minion(&mut g, PlayerId::Two, "CS2_182");
        let attacks = g
            .legal_actions(PlayerId::One)
            .into_iter()
            .filter(|a| matches!(a.action, Action::Attack { .. }))
            .count();
        assert_eq!(attacks, 0, "Ragnaros cannot attack");
        set_active(&mut g, PlayerId::One);
        apply(&mut g, PlayerId::One, Action::EndTurn);
        let hero_damage = 30 - g.p(PlayerId::Two).health;
        let body_alive = g
            .p(PlayerId::Two)
            .board
            .iter()
            .any(|m| m.card.card.0 == "CS2_182");
        match (hero_damage, body_alive) {
            (8, true) => hits += 1,
            (0, false) => body_hits += 1,
            other => panic!("seed {seed}: exactly one enemy must take 8, got {other:?}"),
        }
        assert!(g.locate(rag).is_some(), "Ragnaros survives its own trigger");
    }
    assert!(hits > 0 && body_hits > 0, "both target kinds must occur");
}

#[test]
fn ragnaros_does_not_trigger_on_the_opponents_turn() {
    let mut g = setup(&["EX1_298"]);
    minion(&mut g, PlayerId::One, "EX1_298");
    set_active(&mut g, PlayerId::Two);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert_eq!(g.p(PlayerId::Two).health, 30);
}

#[test]
fn mana_addict_stacking_survives_public_view_reconstruction() {
    let mut g = setup(&["EX1_055", "CS2_024", "CS2_024"]);
    play_minion(&mut g, PlayerId::One, "EX1_055");
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    cast(
        &mut g,
        PlayerId::One,
        "CS2_024",
        Some(Target::Hero(PlayerId::Two)),
    );
    let addict = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_055")
        .cloned()
        .unwrap();
    assert_eq!(addict.attack, 5, "two spells stack +2 each on a 1/3");
    set_active(&mut g, PlayerId::One);
    let view = g.observe(PlayerId::One);
    let guessed = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, guessed).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
}

#[test]
fn older_rulesets_keep_their_existing_end_turn_cards() {
    type CatalogLoader = fn() -> Result<ContentCatalog, String>;
    let legacy: [(&str, CatalogLoader); 2] = [
        ("classic-4944-classes-v1", game_content::classic_classes_v1),
        ("classic-4944-classes-v2", game_content::classic_classes_v2),
    ];
    for (release, load) in legacy {
        let content = Arc::new(load().unwrap());
        assert!(
            semantics_for(&content).is_some(),
            "{release} must stay supported for recorded replays"
        );
        let deck = game_content::fixed_deck_for(release, Class::Mage).unwrap();
        assert!(Game::new(
            content,
            GameConfig {
                seed: 5,
                classes: [Class::Mage; 2],
                decks: [deck.clone(), deck],
            }
        )
        .is_ok());
    }
}

#[test]
fn nine_class_v68_decks_are_legal() {
    let content = game_content::classic_classes_v3().unwrap();
    for class in Class::ALL {
        let deck = game_content::fixed_deck_for("classic-4944-classes-v3", class).unwrap();
        assert_eq!(
            inspect_deck(&content, class, &deck),
            Vec::new(),
            "{class:?}"
        );
    }
}

#[test]
fn batch_cards_require_the_v68_ruleset() {
    let content = game_content::classic_classes_v3().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v67".into();
    let forged =
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap();
    assert_eq!(semantics_for(&forged), None);
    let deck = game_content::fixed_deck_for("classic-4944-classes-v3", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            Arc::new(forged),
            GameConfig {
                seed: 1,
                classes: [Class::Mage; 2],
                decks: [deck.clone(), deck],
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
}
