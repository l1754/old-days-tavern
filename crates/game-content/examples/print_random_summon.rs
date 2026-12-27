use game_model::Class;
fn main() {
    let cat = game_content::tgt_random_summon().unwrap();
    println!(
        "{} {} defs collectible {} digest {}",
        cat.identity().release_id,
        cat.cards().len(),
        cat.cards().values().filter(|c| c.collectible).count(),
        cat.identity().content_digest
    );
    for class in [Class::Mage, Class::Warrior] {
        let deck = game_content::fixed_deck_for(&cat.identity().release_id, class).unwrap();
        println!(
            "  {class:?} {} : {}",
            deck.len(),
            deck.iter()
                .map(|c| c.0.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}
