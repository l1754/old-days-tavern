"""Build v30 from the byte-locked v29 snapshot and bilingual 4944 archives."""
import argparse, hashlib, json
from pathlib import Path
R=Path(__file__).resolve().parents[1]
OLD='classic-4944-classes-v29'; NEW='classic-4944-classes-v30'
F={f'content/cards/{OLD}.json':'59376717b4fc6c7f36f359fea234cbb1c16bfbfc4e5a785b1ca9619c183f03e6',f'content/releases/{OLD}.json':'ce2e8539fa7a7da9f15b7d96ed59ac3798b4a5fadfd2abcf94dce61fb7bd30cd','content/sources/4944.enUS.cards.json':'0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84','content/sources/4944.zhCN.cards.json':'80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705'}
IDS=['EX1_158','EX1_571','EX1_158t','EX1_tk9']
SHAPES=[(4,'SPELL','COMMON',True,None,None,None,None),(6,'SPELL','EPIC',True,None,None,None,{'REQ_NUM_MINION_SLOTS':1}),(1,'MINION',None,None,2,2,None,None),(1,'MINION','COMMON',None,2,2,['CHARGE'],None)]
WORDS={'enUS':[('Soul of the Forest','Give your minions "<b>Deathrattle:</b> Summon a 2/2 Treant."'),('Force of Nature','Summon three 2/2 Treants with <b>Charge</b> that die at the end of the turn.'),('Treant',None),('Treant','<b>Charge</b>.  At the end of the turn, destroy this minion.')],'zhCN':[('丛林之魂','使你的所有随从获得“<b>亡语：</b>召唤一个2/2的树人。”'),('自然之力','召唤三个2/2并具有<b>冲锋</b>的树人，在回合结束时，消灭这些树人。'),('树人',None),('树人','<b>冲锋</b>，在回合结束时，消灭该随从。')]}
def main():
 p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');check=p.parse_args().check
 for path,digest in F.items():
  if hashlib.sha256((R/path).read_bytes()).hexdigest()!=digest:raise SystemExit('Frozen input drift: '+path)
 archives={}
 for lang in WORDS:
  data=json.loads((R/f'content/sources/4944.{lang}.cards.json').read_text(encoding='utf-8'))
  if len({r['id'] for r in data})!=len(data):raise SystemExit('Duplicate archive ID')
  rows={r['id']:r for r in data if r['id'] in IDS}
  if set(rows)!=set(IDS):raise SystemExit('Missing archive IDs')
  for id,shape,words in zip(IDS,SHAPES,WORDS[lang]):
   row=rows[id]
   if tuple(row.get(k) for k in ('cost','type','rarity','collectible','attack','health','mechanics','playRequirements'))!=shape or (row.get('name'),row.get('text'))!=words or row.get('playerClass')!='DRUID' or row.get('set')!='EXPERT1' or row.get('race') is not None:raise SystemExit('Archive drift: '+lang+'/'+id)
  archives[lang]=rows
 cards=json.loads((R/f'content/cards/{OLD}.json').read_text(encoding='utf-8'))
 if len(cards)!=283 or set(IDS)&{c['id'] for c in cards}:raise SystemExit('v29 catalog drift')
 effects={'EX1_158':[{'op':'GrantFriendlyDeathrattle','card':'EX1_158t'}], 'EX1_571':[{'op':'SummonExpiringToken','card':'EX1_tk9','count':3}]}
 for id in IDS:
  row=archives['zhCN'][id]
  card=dict(id=id,revision='4944-r1',name=row['name'],**{'class':'Druid'},kind='Spell' if id in effects else 'Minion',cost=row['cost'],attack=row.get('attack',0),health=row.get('health',0),durability=0,collectible=id in effects,keywords=['Charge'] if id=='EX1_tk9' else [],effects=effects.get(id,[]))
  if row.get('rarity'):card['rarity']=row['rarity'].title()
  cards.append(card)
 m=json.loads((R/f'content/releases/{OLD}.json').read_text(encoding='utf-8'));m.update(release_id=NEW,ruleset_id='classic-slice-rules-v93',card_ids=[c['id'] for c in cards])
 assert len(cards)==287 and len(set(m['card_ids']))==287
 for folder,value in (('cards',cards),('releases',m)):
  path=R/f'content/{folder}/{NEW}.json';blob=(json.dumps(value,ensure_ascii=False,indent=2)+chr(10)).encode('utf-8')
  if check:
   if not path.is_file() or path.read_bytes()!=blob:raise SystemExit('v30 snapshot drift: '+str(path))
  else:path.write_bytes(blob)
 print(('Checked' if check else 'Generated')+' '+NEW+': 287 definitions; v29 and bilingual 4944 archives frozen')
if __name__=='__main__':main()
