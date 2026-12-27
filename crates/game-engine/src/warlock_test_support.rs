//! Shared v46 construction only: no prepared state or product backdoor.
use super::*;

pub(super) fn catalog() -> Arc<ContentCatalog> {
    static CATALOG: std::sync::OnceLock<Arc<ContentCatalog>> = std::sync::OnceLock::new();
    Arc::clone(CATALOG.get_or_init(|| {
        Arc::new(game_content::classic_classes_v46().expect("v46 Warlock catalog must load"))
    }))
}

pub(super) fn game(seed: u64, classes: [Class; 2]) -> Game {
    let content = catalog();
    let decks = classes.map(|class| {
        game_content::fixed_deck_for(&content.identity().release_id, class)
            .expect("v46 fixed deck must be legal for its class")
    });
    // Deliberately do not finish Mulligan or change any state here.
    Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .expect("v46 fixed decks must construct a legal initial game")
}
