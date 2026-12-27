"""Build v29 from frozen v28 and bilingual 4944 archive."""
import argparse, hashlib, json
from pathlib import Path
R=Path(__file__).resolve().parents[1]
OLD='classic-4944-classes-v28'; NEW='classic-4944-classes-v29'
F={f'content/cards/{OLD}.json':'e0fc3342aac5055422d059a837f1defb9dd3c438d00df685f8d5c44ef5a5660b',f'content/releases/{OLD}.json':'7d4f241a4d278c70a4d20873ff6edad229bf7131e3c9d1570abfe5688c140b3a','content/sources/4944.enUS.cards.json':'0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84','content/sources/4944.zhCN.cards.json':'80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705'}
IDs=['EX1_165','EX1_165a','EX1_165b','EX1_165t1','EX1_165t2','EX1_178','EX1_178a','EX1_178b']
SHAPES=[(5,'MINION','COMMON',True,4,4,None),(0,'SPELL','COMMON',None,None,None,None),(0,'SPELL','COMMON',None,None,None,None),(5,'MINION','COMMON',None,4,4,['CHARGE']),(5,'MINION','COMMON',None,4,6,['TAUNT']),(7,'MINION','EPIC',True,5,5,None),(0,'SPELL',None,None,None,None,None),(0,'SPELL',None,None,None,None,None)]
WORDS={'enUS':[('Druid of the Claw','<b>Choose One -</b> <b>Charge</b>; or +2 Health and <b>Taunt</b>.'),('Cat Form','<b>Charge</b>'),('Bear Form','+2 Health and <b>Taunt</b>.'),('Druid of the Claw','<b>Charge</b>'),('Druid of the Claw','<b>Taunt</b>'),('Ancient of War','<b>Choose One</b> -\n+5 Attack; or +5 Health and <b>Taunt</b>.'),('Rooted','+5 Health and <b>Taunt</b>.'),('Uproot','+5 Attack.')], 'zhCN':[('利爪德鲁伊','<b>抉择</b>：<b>冲锋</b>；或者+2生命值并具有<b>嘲讽</b>。'),('猎豹形态','<b>冲锋</b>'),('熊形态','+2生命值并具有<b>嘲讽</b>。'),('利爪德鲁伊','<b>冲锋</b>'),('利爪德鲁伊','<b>嘲讽</b>'),('战争古树','<b>抉择</b> -\n+5攻击力；或者+5生命值并具有<b>嘲讽</b>。'),('扎根','+5生命值并具有<b>嘲讽</b>。'),('拔根','+5攻击力。')]}
B={'EX1_165':[{'id':'EX1_165a','effects':[]},{'id':'EX1_165b','effects':[]}], 'EX1_178':[{'id':'EX1_178a','effects':[{'op':'ChooseOneSelfBuff','attack':0,'health':5,'taunt':True}]},{'id':'EX1_178b','effects':[{'op':'ChooseOneSelfBuff','attack':5,'health':0,'taunt':False}]}]}
def main():
 p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');check=p.parse_args().check
 for path,digest in F.items():
  if hashlib.sha256((R/path).read_bytes()).hexdigest()!=digest: raise SystemExit('Frozen input drift: '+path)
 archives={}
 for lang in WORDS:
  data=json.loads((R/f'content/sources/4944.{lang}.cards.json').read_text(encoding='utf-8'))
  if len({r['id'] for r in data})!=len(data):raise SystemExit('Duplicate archive ID')
  rows={r['id']:r for r in data if r['id'] in IDs}
  if set(rows)!=set(IDs):raise SystemExit('Missing archive IDs')
  for id,shape,words in zip(IDs,SHAPES,WORDS[lang]):
   row=rows[id]
   if tuple(row.get(k) for k in ('cost','type','rarity','collectible','attack','health','mechanics'))!=shape or (row.get('name'),row.get('text'))!=words or row.get('playerClass')!='DRUID' or row.get('set')!='EXPERT1' or row.get('race') is not None or row.get('playRequirements') is not None:raise SystemExit('Archive drift: '+lang+'/'+id)
  archives[lang]=rows
 cards=json.loads((R/f'content/cards/{OLD}.json').read_text(encoding='utf-8'))
 if len(cards)!=279 or set(IDs)&{c['id'] for c in cards}:raise SystemExit('v28 catalog drift')
 for id in ('EX1_165','EX1_165t1','EX1_165t2','EX1_178'):
  row=archives['zhCN'][id]
  c=dict(id=id,revision='4944-r1',name=row['name'],**{'class':'Druid'},kind='Minion',cost=row['cost'],attack=row['attack'],health=row['health'],durability=0,collectible=id in B,rarity='Epic' if id=='EX1_178' else 'Common',keywords=['Charge'] if id=='EX1_165t1' else ['Taunt'] if id=='EX1_165t2' else [],effects=[])
  if id in B:c['choices']=B[id]
  cards.append(c)
 m=json.loads((R/f'content/releases/{OLD}.json').read_text(encoding='utf-8'));m.update(release_id=NEW,ruleset_id='classic-slice-rules-v92',card_ids=[c['id'] for c in cards])
 assert len(cards)==283 and len(set(m['card_ids']))==283 and {b['id'] for bs in B.values() for b in bs}.isdisjoint(m['card_ids'])
 for folder,value in (('cards',cards),('releases',m)):
  path=R/f'content/{folder}/{NEW}.json';blob=(json.dumps(value,ensure_ascii=False,indent=2)+'\n').encode('utf-8')
  if check:
   if not path.is_file() or path.read_bytes()!=blob:raise SystemExit('v29 snapshot drift: '+str(path))
  else:path.write_bytes(blob)
 print(('Checked' if check else 'Generated')+' '+NEW+': 283 definitions; v28 and two 4944 archives frozen')
if __name__=='__main__':main()
