"""A new immutable TGT coverage adding two verified classic-era battlecries."""
import json
import hashlib
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA


def generate_tgt_battlecry(root,check):
    data=(root/'content/sources/9786.CardDefs.xml').read_bytes();assert hashlib.sha256(data).hexdigest()==SOURCE_SHA
    entities={c.get('CardID'):c for c in ET.fromstring(data)}
    cards=json.loads((root/'content/cards/tgt-9786-expanded-v1.json').read_text(encoding='utf-8'))
    old={c['id']:c for c in json.loads((root/'content/sources/4944.enUS.cards.json').read_text(encoding='utf-8'))}
    clean=lambda s:re.sub(r'\s+',' ',re.sub(r'<[^>]+>|[$]','',s)).strip()
    for card in json.loads((root/'content/cards/classic-4944-battlecry-v1.json').read_text(encoding='utf-8')):
        if card['id'] not in ['EX1_593','EX1_283']:continue
        id=card['id'];ts={t.get('name'):t for t in entities[id].findall('Tag')}
        for field,tag in [('cost','COST'),('attack','ATK'),('health','HEALTH')]:assert card[field]==int(ts[tag].get('value'))
        assert card['name']==ts['CARDNAME'].findtext('zhCN')
        assert clean(old[id]['text'])==clean(ts['CARDTEXT_INHAND'].findtext('enUS'))
        expected=dict(HEALTH=card['health'],ATK=card['attack'],COST=card['cost'],FACTION=3,CARDTYPE=4,BATTLECRY=1,COLLECTIBLE=1)
        expected.update(dict(CARD_SET=2,RARITY=2) if id=='EX1_593' else dict(CARD_SET=3,RARITY=1,FREEZE=1,AttackVisualType=4,DevState=2))
        assert {k:int(t.get('value')) for k,t in ts.items() if t.get('type')=='Int'}==expected
        cards.append(card)
    release='tgt-9786-battlecry-v1'
    manifest=json.loads((root/'content/releases/tgt-9786-expanded-v1.json').read_text(encoding='utf-8'))
    manifest.update(release_id=release,ruleset_id='tgt-slice-rules-v3',card_ids=[c['id'] for c in cards])
    manifest['sources'].extend(['https://api.hearthstonejson.com/v1/4944/enUS/cards.json','https://api.hearthstonejson.com/v1/4944/zhCN/cards.json'])
    for path,obj in [(root/f'content/cards/{release}.json',cards),(root/f'content/releases/{release}.json',manifest)]:
        text=json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if check:assert path.read_text(encoding='utf-8')==text,f'Drift: {path.name}'
        else:path.write_text(text,encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT battlecry coverage (79 definitions).')
