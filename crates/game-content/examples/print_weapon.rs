use game_model::Class;
fn main() {
    let cat = game_content::tgt_weapon_deathrattle().unwrap();
    println!(
        "{} {} digest {}",
        cat.identity().release_id,
        cat.cards().len(),
        cat.identity().content_digest
    );
    println!(
        "collectible {}",
        cat.cards().values().filter(|c| c.collectible).count()
    );
    for class in [Class::Mage, Class::Warrior] {
        let deck = game_content::fixed_deck_for(&cat.identity().release_id, class).unwrap();
        println!(
            "{class:?} {} : {}",
            deck.len(),
            deck.iter()
                .map(|c| c.0.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}
