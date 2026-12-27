//! Dev helper: print the control-transfer catalogs' identity and recommended decks.
fn main() {
    for (name, catalog) in [
        ("classic", game_content::classic_control().unwrap()),
        ("tgt", game_content::tgt_control().unwrap()),
    ] {
        println!(
            "{name} {} ruleset={} digest={} definitions={} collectible={}",
            catalog.identity().release_id,
            catalog.identity().ruleset_id,
            catalog.identity().content_digest,
            catalog.cards().len(),
            catalog.cards().values().filter(|c| c.collectible).count()
        );
        for class in [game_model::Class::Mage, game_model::Class::Warrior] {
            let deck = game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap();
            println!(
                "  {class:?} n={} {:?}",
                deck.len(),
                deck.iter().map(|c| c.0.clone()).collect::<Vec<_>>()
            );
        }
    }
}
