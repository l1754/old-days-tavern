//! Dev helper: print the conditional-pair catalog identity and recommended decks.
fn main() {
    let catalog = game_content::tgt_pair().unwrap();
    println!(
        "{} ruleset={} digest={} definitions={} collectible={}",
        catalog.identity().release_id,
        catalog.identity().ruleset_id,
        catalog.identity().content_digest,
        catalog.cards().len(),
        catalog.cards().values().filter(|c| c.collectible).count()
    );
    for class in [game_model::Class::Mage, game_model::Class::Warrior] {
        let deck = game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap();
        println!(
            "{class:?} n={} {:?}",
            deck.len(),
            deck.iter().map(|c| c.0.clone()).collect::<Vec<_>>()
        );
    }
}
