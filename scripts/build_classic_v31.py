"""Build the immutable v31 Cenarius slice from frozen v30 and bilingual 4944."""
import argparse, hashlib, json
from pathlib import Path
R=Path(__file__).resolve().parents[1]
OLD='classic-4944-classes-v30'; NEW='classic-4944-classes-v31'
F={'content/cards/'+OLD+'.json':'25350e845b8970380e06f4fdf0c5762253a5c9574bb3e701bc365da86ab80248','content/releases/'+OLD+'.json':'79d5414a01f5cc2c26a45d4392cfdc89329950fd5de5c5646cfde762dd1eb4f2','content/sources/4944.enUS.cards.json':'0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84','content/sources/4944.zhCN.cards.json':'80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705'}
IDS=['EX1_573','EX1_573a','EX1_573b','EX1_573t']
SHAPES=[(9,'MINION','LEGENDARY',True,5,8,None,None),(0,'SPELL',None,None,None,None,None,None),(0,'SPELL',None,None,None,None,None,None),(1,'MINION',None,None,2,2,['TAUNT'],None)]
WORDS={'enUS':[('Cenarius','<b>Choose One</b> - Give your other minions +2/+2; or Summon two 2/2 Treants with <b>Taunt</b>.'),("Demigod's Favor",'Give your other minions +2/+2.'),("Shan'do's Lesson",'Summon two 2/2 Treants with <b>Taunt</b>.'),('Treant','<b>Taunt</b>')], 'zhCN':[('塞纳留斯','<b>抉择</b>：使你的所有其他随从获得+2/+2；或者召唤两个2/2并具有<b>嘲讽</b>的树人。'),('半神的恩赐','使你的所有其他随从获得+2/+2。'),('恩师的教诲','召唤两个2/2并具有<b>嘲讽</b>的树人。'),('树人','<b>嘲讽</b>')]}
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
   if tuple(row.get(k) for k in ('cost','type','rarity','collectible','attack','health','mechanics','race'))!=shape or (row.get('name'),row.get('text'))!=words or row.get('playerClass')!='DRUID' or row.get('set')!='EXPERT1':raise SystemExit('Archive drift: '+lang+'/'+id)
  archives[lang]=rows
 cards=json.loads((R/f'content/cards/{OLD}.json').read_text(encoding='utf-8'))
 if len(cards)!=287 or set(IDS)&{c['id'] for c in cards}:raise SystemExit('v30 catalog drift')
 row=archives['zhCN']['EX1_573']
 cards.append(dict(id='EX1_573',revision='4944-r1',name=row['name'],**{'class':'Druid'},kind='Minion',cost=9,attack=5,health=8,durability=0,collectible=True,keywords=[],effects=[],rarity='Legendary',choices=[{'id':'EX1_573a','effects':[{'op':'BuffOtherFriendlyMinions','attack':2,'health':2}]},{'id':'EX1_573b','effects':[{'op':'SummonToken','card':'EX1_573t','count':2}]}]))
 cards.append(dict(id='EX1_573t',revision='4944-r1',name=archives['zhCN']['EX1_573t']['name'],**{'class':'Druid'},kind='Minion',cost=1,attack=2,health=2,durability=0,collectible=False,keywords=['Taunt'],effects=[]))
 m=json.loads((R/f'content/releases/{OLD}.json').read_text(encoding='utf-8'));m.update(release_id=NEW,ruleset_id='classic-slice-rules-v94',card_ids=[c['id'] for c in cards])
 assert len(cards)==289 and len(set(m['card_ids']))==289
 for folder,value in (('cards',cards),('releases',m)):
  path=R/f'content/{folder}/{NEW}.json';blob=(json.dumps(value,ensure_ascii=False,indent=2)+chr(10)).encode('utf-8')
  if check:
   if not path.is_file() or path.read_bytes()!=blob:raise SystemExit('v31 snapshot drift: '+str(path))
  else:path.write_bytes(blob)
 print(('Checked' if check else 'Generated')+' '+NEW+': 289 definitions; v30 and bilingual 4944 archives frozen')
if __name__=='__main__':main()
