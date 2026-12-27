"""New TGT coverage, retaining every published snapshot's immutable definitions."""
import hashlib
import json
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA, SOURCE_URL


def generate_tgt_expanded(root,check):
    data=(root/'content/sources/9786.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest()==SOURCE_SHA
    entities={c.get('CardID'):c for c in ET.fromstring(data)}
    before={c.get('CardID'):c for c in ET.parse(root/'content/sources/8416.CardDefs.xml').getroot()}
    cards=json.loads((root/'content/cards/brm-8416-slice-v1.json').read_text(encoding='utf-8'))
    allowed={
        ('CS2_034','enUS'):('<b>Hero Power</b>\nDeal 1 damage.','<b>Hero Power</b>\nDeal $1 damage.'),
        ('CS2_034','zhCN'):('<b>英雄技能</b>\n造成1点伤害。','<b>英雄技能</b>\n造成$1点伤害。'),
        ('EX1_032','enUS'):('<b>Taunt</b>. <b>Divine Shield</b>','<b>Taunt</b>\n<b>Divine Shield</b>'),
        ('EX1_032','zhCN'):('<b>嘲讽</b>，<b>圣盾</b>。','<b>嘲讽</b>\n<b>圣盾</b>'),
    }
    for card in cards:
        id=card['id'];old=before[id];new=entities[id]
        ints=lambda c:{t.get('name'):int(t.get('value')) for t in c.findall('Tag') if t.get('type')=='Int'}
        assert ints(old)==ints(new),(id,'historical change requires a revision')
        for locale in ['enUS','zhCN']:
            assert old.findtext(f"Tag[@name='CARDNAME']/{locale}")==new.findtext(f"Tag[@name='CARDNAME']/{locale}")
            a=old.findtext(f"Tag[@name='CARDTEXT_INHAND']/{locale}",'');b=new.findtext(f"Tag[@name='CARDTEXT_INHAND']/{locale}",'')
            assert a==b or allowed.get((id,locale))==(a,b),(id,locale,'unmapped text change')
    cards.extend(c for c in json.loads((root/'content/cards/tgt-9786-slice-v1.json').read_text(encoding='utf-8')) if c['revision']=='9786-r1')
    id='GVG_091';entity=entities[id];ts={t.get('name'):t for t in entity.findall('Tag')}
    expected=dict(COST=4,ATK=2,HEALTH=5,CARD_SET=13,TAUNT=1,CARDRACE=17,CARDTYPE=4,RARITY=3,CANT_BE_TARGETED_BY_SPELLS=1,COLLECTIBLE=1,CANT_BE_TARGETED_BY_HERO_POWERS=1)
    assert {k:int(t.get('value')) for k,t in ts.items() if t.get('type')=='Int'}==expected
    assert ts['CARDTEXT_INHAND'].findtext('enUS')=="<b>Taunt</b>\nCan't be targeted by spells or Hero Powers."
    power=entity.find('Power');assert power is not None and len(power)==0 and power.attrib=={'definition':'7cfeaf5c-c703-411b-9ce2-bf59453060de'}
    cards.append(dict(id=id,revision='9786-r1',name=ts['CARDNAME'].findtext('zhCN'),**{'class':'Neutral'},kind='Minion',cost=4,attack=2,health=5,durability=0,collectible=True,keywords=['Taunt','Elusive'],effects=[]))
    release='tgt-9786-expanded-v1'
    manifest=dict(release_id=release,historical_patch='3.0.0.9786',date='2015-08-24',ruleset_id='tgt-slice-rules-v2',rng_version='splitmix64-v1',status='partial-support-experimental-freeze',sources=[SOURCE_URL,
        'https://hearthstone.blizzard.com/en-us/news/19843161/hearthstone-patch-notes-3-0-the-grand-tournament-draws-near',
        'https://hearthstone.blizzard.com/en-us/news/19843158/the-grand-tournament'],card_ids=[c['id'] for c in cards])
    for path,obj in [(root/f'content/cards/{release}.json',cards),(root/f'content/releases/{release}.json',manifest)]:
        text=json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if check:assert path.read_text(encoding='utf-8')==text,f'Drift: {path.name}'
        else:path.write_text(text,encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT expanded coverage (77 definitions).')
