use game_model::Class;
fn main() -> Result<(), String> {
    for catalog in [
        game_content::classic_blademaster()?,
        game_content::tgt_blademaster()?,
    ] {
        println!("{}", catalog.identity().release_id);
        for class in [Class::Mage, Class::Warrior] {
            let deck = game_content::fixed_deck_for(&catalog.identity().release_id, class)?;
            println!("{:?}", class);
            for id in deck {
                let c = catalog.card(&id).unwrap();
                println!("{} {} {}", id.0, c.cost, c.name);
            }
        }
    }
    Ok(())
}
