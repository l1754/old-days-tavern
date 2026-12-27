use game_model::Class;
fn main() {
    let cat = game_content::tgt_random_summon2().unwrap();
    println!(
        "{} {} defs collectible {} digest {}",
        cat.identity().release_id,
        cat.cards().len(),
        cat.cards().values().filter(|c| c.collectible).count(),
        cat.identity().content_digest
    );
    let legendary: Vec<&str> = cat
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.kind == game_model::CardKind::Minion
                && c.rarity == Some(game_model::Rarity::Legendary)
        })
        .map(|c| c.id.0.as_str())
        .collect();
    let four: Vec<&str> = cat
        .cards()
        .values()
        .filter(|c| c.collectible && c.kind == game_model::CardKind::Minion && c.cost == 4)
        .map(|c| c.id.0.as_str())
        .collect();
    println!("legendary candidates {}: {:?}", legendary.len(), legendary);
    println!("four-cost candidates {}: {:?}", four.len(), four);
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
