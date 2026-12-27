"""Shared checks before reusing an existing immutable card revision in another era."""
import json
import re


def verified_classic_cards(root, entities, allow_sunwalker_period=False):
    cards = json.loads((root/'content/cards/classic-4944-random-destroy-v1.json').read_text(encoding='utf-8'))
    old = {c['id']: c for c in json.loads((root/'content/sources/4944.enUS.cards.json').read_text(encoding='utf-8'))}
    keywords = {'Taunt':'TAUNT','Charge':'CHARGE','DivineShield':'DIVINE_SHIELD','Windfury':'WINDFURY','Stealth':'STEALTH'}
    clean = lambda s: re.sub(r'\s+',' ',re.sub(r'<[^>]+>|[$]','',s)).strip()
    for card in cards:
        id = card['id']; ts = {t.get('name'):t for t in entities[id].findall('Tag')}
        value = lambda name: int(ts[name].get('value')) if name in ts else 0
        for field,tag in [('cost','COST'),('attack','ATK'),('health','HEALTH'),('durability','DURABILITY')]:
            assert card[field] == value(tag), (id,field,'historical change requires a new revision')
        assert card['name'] == ts['CARDNAME'].findtext('zhCN'), (id,'name changed')
        assert card['collectible'] == bool(value('COLLECTIBLE'))
        assert value('CARDTYPE') == {'Minion':4,'Spell':5,'Weapon':7,'HeroPower':10}[card['kind']]
        assert (value('CLASS') or 12) == {'Neutral':12,'Mage':4,'Warrior':10}[card['class']]
        assert card.get('spell_damage',0) == value('SPELLPOWER')
        assert set(card['keywords']) == {k for k,t in keywords.items() if value(t)}
        assert bool(value('BATTLECRY')) == (card['kind']=='Minion' and bool(card['effects']))
        assert bool(value('FREEZE')) == ('FREEZE' in old[id].get('mechanics',[]))
        assert not any(value(t) for t in ['DEATHRATTLE','CANT_BE_TARGETED_BY_SPELLS','CANT_BE_TARGETED_BY_HERO_POWERS']), (id,'unmapped mechanic')
        before = clean(old[id].get('text',''))
        after = clean(ts['CARDTEXT_INHAND'].findtext('enUS','')) if 'CARDTEXT_INHAND' in ts else ''
        assert before == after or (allow_sunwalker_period and id=='EX1_032' and before.replace('.','')==after.replace('.','')), (id,before,after)
    return cards
