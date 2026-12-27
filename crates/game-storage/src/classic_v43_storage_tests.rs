use super::*;
use game_engine::GameConfig;
use game_model::*;
#[test]
fn v43_redirect_real_file_checkpoint_save_load_replay_resume() {
    let content = Arc::new(game_content::classic_classes_v43().unwrap());
    let mut checkpoint = None;
    for seed in 0..64 {
        let classes = [Class::Hunter; 2];
        let config = GameConfig {
            seed,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v43", c).unwrap()),
        };
        let mut game = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        for p in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, p, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        for _ in 0..240 {
            let p = game.observe(PlayerId::One).active_player;
            let view = game.observe(p);
            if view.outcome.is_some() {
                break;
            }
            let redirect=view.legal_actions.iter().find(|l| matches!(l.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card && c.card_id.0=="EX1_533")));
            let attack=view.legal_actions.iter().find(|l| matches!(l.action,Action::Attack{defender:Target::Hero(enemy),..} if enemy==p.other()) && !view.players[p.other().index()].secrets.is_empty());
            let minion = if view.players[p.index()].board.len() < 2 {
                view.legal_actions.iter().find(|l| matches!(l.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card && content.card(&c.card_id).unwrap().kind==CardKind::Minion)))
            } else {
                None
            };
            let action = redirect
                .or(attack)
                .or(minion)
                .map_or(Action::EndTurn, |l| l.action.clone());
            let t = replay.apply_and_record(&mut game, p, action).unwrap();
            if t.events
                .iter()
                .any(|e| matches!(e, PlayerEvent::AttackRedirected { .. }))
            {
                checkpoint = Some((game, replay));
                break;
            }
        }
        if checkpoint.is_some() {
            break;
        }
    }
    let (mut game, mut replay) = checkpoint.expect("legal game must actually redirect");
    let dir = std::env::temp_dir().join(format!(
        "tavern-v43-{}-{}",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    for kind in [FileKind::Save, FileKind::Replay] {
        let path = dir.join(if kind == FileKind::Save {
            "save.json"
        } else {
            "replay.json"
        });
        save(&path, &replay, kind, content.clone()).unwrap();
        let mut loaded_replay = load(&path, kind, content.clone()).unwrap();
        let mut loaded = loaded_replay.replay(content.clone()).unwrap();
        assert_eq!(
            game.full_information_digest(),
            loaded.full_information_digest()
        );
        for p in PlayerId::ALL {
            assert_eq!(game.observe(p), loaded.observe(p));
        }
        let p = game.observe(PlayerId::One).active_player;
        if game.observe(p).outcome.is_none() {
            loaded_replay
                .apply_and_record(&mut loaded, p, Action::EndTurn)
                .unwrap();
            replay
                .apply_and_record(&mut game, p, Action::EndTurn)
                .unwrap();
            assert_eq!(
                game.full_information_digest(),
                loaded.full_information_digest()
            );
            assert_eq!(
                loaded_replay
                    .replay(content.clone())
                    .unwrap()
                    .full_information_digest(),
                game.full_information_digest()
            );
        }
        fs::remove_file(&path).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
