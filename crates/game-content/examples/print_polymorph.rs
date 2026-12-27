use game_model::Class;
fn main() {
    for (name, cat) in [
        (
            "classic-4944-polymorph-v1",
            game_content::classic_polymorph().unwrap(),
        ),
        (
            "tgt-9786-polymorph-v1",
            game_content::tgt_polymorph().unwrap(),
        ),
    ] {
        println!(
            "{name} {} defs, collectible {} digest {}",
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
}
