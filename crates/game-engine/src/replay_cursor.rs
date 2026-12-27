//! Explicit offline playback; deliberately separate from normal game observations.
use super::*;

pub struct ReplayCursor {
    replay: FullReplay,
    game: Game,
    position: usize,
    last_events: [Vec<PlayerEvent>; 2],
}
impl ReplayCursor {
    pub fn new(replay: FullReplay, content: Arc<ContentCatalog>) -> Result<Self, RuleError> {
        replay.replay(content.clone())?;
        let game = Game::new(content, replay.config.clone())?;
        Ok(Self {
            replay,
            game,
            position: 0,
            last_events: [vec![], vec![]],
        })
    }
    pub fn position(&self) -> usize {
        self.position
    }
    pub fn total(&self) -> usize {
        self.replay.steps.len()
    }
    pub fn observe(&self, viewer: PlayerId) -> PlayerObservation {
        let mut view = self.game.observe(viewer);
        view.legal_actions.clear(); // Playback cannot be used as a live command source.
        view
    }
    pub fn events(&self, viewer: PlayerId) -> &[PlayerEvent] {
        &self.last_events[viewer.index()]
    }
    /// Forward stepping is incremental. Seeking backwards rebuilds from the verified start.
    pub fn seek(&mut self, position: usize) -> Result<(), RuleError> {
        if position > self.total() {
            return Err(RuleError::InvalidReplay);
        }
        if position == self.position {
            return Ok(());
        }
        let (mut game, start, mut events) = if position < self.position {
            (
                Game::new(self.game.content.clone(), self.replay.config.clone())?,
                0,
                [vec![], vec![]],
            )
        } else {
            (self.game.clone(), self.position, self.last_events.clone())
        };
        for step in &self.replay.steps[start..position] {
            let transitions = game.apply_for_both(step.actor, step.request.clone())?;
            if game.full_information_digest() != step.digest {
                return Err(RuleError::InvalidReplay);
            }
            events = transitions.map(|t| t.events);
        }
        self.game = game;
        self.position = position;
        self.last_events = events;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_forward_backward_and_viewer_switch_match_live_checkpoints() {
        let content = Arc::new(game_content::classic_slice().unwrap());
        let config = GameConfig {
            seed: 4944,
            classes: [Class::Mage, Class::Warrior],
            decks: [
                game_content::fixed_deck(Class::Mage).unwrap(),
                game_content::fixed_deck(Class::Warrior).unwrap(),
            ],
        };
        let mut game = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        let mut checkpoints = vec![[game.observe(PlayerId::One), game.observe(PlayerId::Two)]];
        for p in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, p, Action::Mulligan { cards: vec![] })
                .unwrap();
            checkpoints.push([game.observe(PlayerId::One), game.observe(PlayerId::Two)]);
        }
        for _ in 0..6 {
            let p = game.active_player();
            replay
                .apply_and_record(&mut game, p, Action::EndTurn)
                .unwrap();
            checkpoints.push([game.observe(PlayerId::One), game.observe(PlayerId::Two)]);
        }
        let mut cursor = ReplayCursor::new(replay, content).unwrap();
        for index in [8, 0, 1, 5, 3, 8, 8, 2, 0] {
            cursor.seek(index).unwrap();
            assert_eq!(cursor.position(), index);
            for p in PlayerId::ALL {
                let mut expected = checkpoints[index][p.index()].clone();
                expected.legal_actions.clear();
                assert_eq!(cursor.observe(p), expected);
            }
        }
        assert!(cursor.seek(9).is_err());
        assert_eq!(cursor.position(), 0);
    }
}
