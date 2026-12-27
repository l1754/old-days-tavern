import { assertTarget } from './qa_target.mjs';
// Connect to a deliberately enabled local WebView2 debug port. No mock rules/IPC.
import{createRequire}from'node:module';
import{mkdir,writeFile}from'node:fs/promises';
import{resolve,dirname}from'node:path';
import{fileURLToPath}from'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const require=createRequire(resolve(root,'apps/desktop/package.json'));
const{chromium}=require('@playwright/test');
const mode=process.argv[2]??'smoke';
const browser=await chromium.connectOverCDP(`http://127.0.0.1:${process.env.DSH_WEBVIEW_PORT??'9223'}`);
const pages=browser.contexts().flatMap(c=>c.pages());
const page=pages.find(p=>p.url().includes('tauri.localhost')||p.url().includes('127.0.0.1:1420'))??pages[0];
if(!page)throw Error('No app WebView target');
const bootstrap=await assertTarget(page);
const errors=[];page.on('pageerror',e=>errors.push(e.message));
const artifacts=resolve(root,'artifacts');await mkdir(artifacts,{recursive:true});
const snap=()=>page.evaluate(()=>window.__TAURI_INTERNALS__.invoke('get_snapshot'));
await page.getByRole('heading',{name:'旧日炉石',exact:true}).waitFor();
// A reused window may still hold the deck dialog from a prior mode.
if(await page.getByRole('button',{name:'返回牌桌'}).count())await page.getByRole('button',{name:'返回牌桌'}).click();
if(['classic79','classic80','classic81','classic82','classic83','classic84','classic85'].includes(mode))await mkdir(resolve(artifacts,mode),{recursive:true});
await page.screenshot({path:resolve(['classic79','classic80','classic81','classic82','classic83','classic84','classic85'].includes(mode)?resolve(artifacts,mode):artifacts,'desktop-welcome.png'),fullPage:true});
// Setup is now a deliberate popover; keep legacy QA selectors inside it.
await page.getByRole('button',{name:'⚙ 开局设置'}).click();
if(mode==='opponent'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v3'))throw Error('Missing Classic v68 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v3');
  await page.locator('#hero-class').selectOption('Mage');
  const options=await page.locator('#opponent-class option').count();
  if(options!==10)throw Error(`Expected random + nine classes, got ${options}`);
  await page.locator('#opponent-class').selectOption('Rogue');
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  const chosen=await page.waitForFunction(async previousId=>{
    const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');
    return s&&s.game_id!==previousId&&s.observation.players[1].class==='Rogue'?s:false;
  },before?.game_id??null,{timeout:20000}).then(h=>h.jsonValue());
  if(chosen.observation.players[0].class!=='Mage')throw Error('Hero class changed');
  await page.locator('#opponent-class').selectOption('Random');
  const randomStart=await snap();
  await page.getByRole('button',{name:'重新开始',exact:true}).click();
  const random=await page.waitForFunction(async previousId=>{
    const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');
    return s&&s.game_id!==previousId?s:false;
  },randomStart.game_id,{timeout:20000}).then(h=>h.jsonValue());
  const nine=['Druid','Hunter','Mage','Paladin','Priest','Rogue','Shaman','Warlock','Warrior'];
  if(!nine.includes(random.observation.players[1].class))throw Error(`Random opponent invalid: ${random.observation.players[1].class}`);
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(artifacts,'desktop-opponent.png'),fullPage:true});
  await browser.close();
  console.log(`Native WebView QA complete: opponent (rogue honored, random=${random.observation.players[1].class})`);
  process.exit(0);
}
if(mode==='shredder'){
  if(!bootstrap.releases.some(r=>r.id==='gvg-7234-slice-v2'))throw Error('Missing GvG 7234 Shredder catalog');
  await page.locator('#release-id').selectOption('gvg-7234-slice-v2');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const card=page.locator('.deck-card[data-card-id="GVG_096"]');
  const text=await card.innerText();
  if(!text.includes('载人收割机')||!text.includes('亡语：随机召唤一个 2 费随从')||!text.includes('随从 · 4 / 3'))throw Error(`GvG Shredder text mismatch: ${text}`);
  await card.screenshot({path:resolve(artifacts,'desktop-gvg-shredder-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: shredder');
  process.exit(0);
}
if(mode==='classic68'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v3'))throw Error('Missing Classic v68 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v3');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    'NEW1_020':['狂野炎术师','对所有随从造成1点伤害','随从 · 3 / 2'],
    'NEW1_026':['紫罗兰教师','召唤一个紫罗兰学徒','随从 · 3 / 5'],
    'EX1_055':['魔瘾者','便获得+2攻击力','随从 · 1 / 3'],
    'EX1_298':['炎魔之王拉格纳罗斯','无法攻击','对一个随机敌人造成8点伤害','随从 · 8 / 8'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const text=await page.locator(`.deck-card[data-card-id="${id}"]`).innerText();
    for(const part of parts)if(!text.includes(part))throw Error(`${id} text mismatch (${part}): ${text}`);
  }
  await page.locator('.deck-card[data-card-id="EX1_298"]').screenshot({path:resolve(artifacts,'desktop-ragnaros-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic68');
  process.exit(0);
}
if(mode==='classic83'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v18');
  if(!release)throw Error('Missing Classic v83 catalog');
  if(release.cards.length!==257||release.cards.filter(c=>c.collectible).length!==206)throw Error('Classic v83 catalog counts mismatch');
  if(release.presets.length!==9)throw Error('Classic v83 must offer nine fixed class decks');
  await page.locator('#release-id').selectOption(release.id);
  const isolated=resolve(artifacts,'classic83');
  const derived=['DREAM_01','DREAM_02','DREAM_03','DREAM_04','DREAM_05','PRO_001a','PRO_001b','PRO_001c','PRO_001at'];
  for(const id of derived){
    const card=release.cards.find(c=>c.id===id);
    if(!card||card.collectible||card.rarity!==undefined)throw Error('Noncollectible card metadata mismatch: '+id);
    if(card.class!==(id.startsWith('DREAM_')?'Dream':'Neutral'))throw Error('Archived derived class mismatch: '+id);
    if(card.race!==(id==='DREAM_03'?'Dragon':id==='PRO_001at'?'Murloc':undefined))throw Error('Archived race mismatch: '+id);
  }
  if(release.cards.find(c=>c.id==='DREAM_04')?.targeting?.kind!=='Minion'||release.cards.find(c=>c.id==='PRO_001b')?.targeting?.kind!=='Character')throw Error('Archive targeting mismatch');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={EX1_572:['伊瑟拉','传说','获得一张梦境牌','随从 · 4 / 12'],PRO_001:['精英牛头人酋长','传说','双方各获得一张强力和弦牌','随从 · 5 / 5']};
  for(const [id,parts] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    const text=await card.innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' UI text mismatch ('+part+'): '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  for(const id of derived)if(await page.locator('.deck-card[data-card-id="'+id+'"]').count())throw Error('Noncollectible card is buildable: '+id);
  await page.screenshot({path:resolve(isolated,'desktop-deck.png'),fullPage:true});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v18'},before?.game_id??null,{timeout:20000});
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(isolated,'desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic83 (nine presets, two cards, nine unbuildable derived cards)');
  process.exit(0);
}
if(mode==='classic84'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v19');
  if(!release)throw Error('Missing Classic v84 catalog');
  if(release.cards.length!==261||release.cards.filter(c=>c.collectible).length!==210)throw Error('Classic v84 catalog counts mismatch');
  if(release.presets.length!==9)throw Error('Classic v84 must offer nine fixed class decks');
  await page.locator('#release-id').selectOption(release.id);
  const isolated=resolve(artifacts,'classic84');
  const expected={CS2_005:[1,'爪击','+2 攻击力','2 点护甲'],CS2_007:[3,'治疗之触','恢复 8 点生命'],CS2_008:[0,'月火术','造成 1 点伤害'],EX1_169:[0,'激活','2 点法力']};
  const rarity={CS2_005:'Free',CS2_007:'Free',CS2_008:'Common',EX1_169:'Free'};
  for(const [id,[cost,name,a,b]] of Object.entries(expected)){
    const card=release.cards.find(c=>c.id===id);
    if(!card||!card.collectible||card.class!=='Druid'||card.cost!==cost)throw Error('Druid card metadata mismatch: '+id);
    if(card.rarity!==rarity[id])throw Error('Druid rarity mismatch: '+id);
    if(card.kind!=='Spell')throw Error('Druid card is not a spell: '+id);
    if(id==='CS2_007'&&card.targeting?.kind!=='Character')throw Error('Healing Touch target mismatch');
    if(id==='CS2_008'&&card.targeting?.kind!=='Character')throw Error('Moonfire target mismatch');
    if(name.length===0||a.length===0)throw Error('Incomplete Druid expectation');
    void b;
  }
  if(release.cards.filter(c=>c.class==='Druid'&&c.collectible).length!==4)throw Error('Classic v84 must expose exactly four Druid cards');
  await page.locator('#hero-class').selectOption('Druid');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  for(const [id,[,name,first,second]] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    if(!(await card.count()))throw Error('Druid card missing from builder: '+id);
    const text=await card.innerText();
    for(const part of [name,first,...(second?[second]:[])])if(!text.includes(part))throw Error(id+' UI text mismatch ('+part+'): '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.screenshot({path:resolve(isolated,'desktop-deck.png'),fullPage:true});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v19'},before?.game_id??null,{timeout:20000});
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(isolated,'desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic84 (four Druid spells buildable)');
  process.exit(0);
}
if(mode==='classic85'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v20');
  if(!release)throw Error('Missing Classic v85 catalog');
  if(release.cards.length!==264||release.cards.filter(c=>c.collectible).length!==213)throw Error('Classic v85 catalog counts mismatch');
  if(release.presets.length!==9)throw Error('Classic v85 must offer nine fixed class decks');
  await page.locator('#release-id').selectOption(release.id);
  const isolated=resolve(artifacts,'classic85');
  const expected={CS2_009:[2,'野性印记','嘲讽','+2/+2'],CS2_013:[2,'野性成长','空的法力水晶'],EX1_161:[1,'自然平衡','消灭一个随从','抽 2 张牌']};
  const rarity={CS2_009:'Free',CS2_013:'Free',EX1_161:'Common'};
  for(const [id,[cost,name,a,b]] of Object.entries(expected)){
    const card=release.cards.find(c=>c.id===id);
    if(!card||!card.collectible||card.class!=='Druid'||card.cost!==cost)throw Error('Druid card metadata mismatch: '+id);
    if(card.rarity!==rarity[id])throw Error('Druid rarity mismatch: '+id);
    if(card.kind!=='Spell')throw Error('Druid card is not a spell: '+id);
    if((id==='CS2_009'||id==='EX1_161')&&card.targeting?.kind!=='Minion')throw Error('Minion target mismatch: '+id);
    if(name.length===0||a.length===0)throw Error('Incomplete Druid expectation');
    void b;
  }
  if(release.cards.filter(c=>c.class==='Druid'&&c.collectible).length!==7)throw Error('Classic v85 must expose seven Druid cards');
  await page.locator('#hero-class').selectOption('Druid');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  for(const [id,[,name,first,second]] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    if(!(await card.count()))throw Error('Druid card missing from builder: '+id);
    const text=await card.innerText();
    for(const part of [name,first,...(second?[second]:[])])if(!text.includes(part))throw Error(id+' UI text mismatch ('+part+'): '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.screenshot({path:resolve(isolated,'desktop-deck.png'),fullPage:true});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v20'},before?.game_id??null,{timeout:20000});
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(isolated,'desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic85 (seven Druid cards buildable)');
  process.exit(0);
}
if(mode==='filters'){
  if(await page.getByRole('button',{name:'返回牌桌'}).count())await page.getByRole('button',{name:'返回牌桌'}).click();
  await page.locator('#release-id').selectOption('classic-4944-classes-v22');
  await page.locator('#hero-class').selectOption('Mage');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  await page.locator('.deck-filters').waitFor();
  const total=()=>page.locator('.deck-card').count();
  const all=await total();
  if(all!==182)throw Error('Expected 182 buildable Mage/Neutral cards, got '+all);
  await page.getByLabel('搜索卡牌').fill('火球');
  if(await total()!==1)throw Error('Name search should narrow to Fireball');
  await page.getByLabel('搜索卡牌').fill('cs2 029');
  if(await total()!==1)throw Error('ID multi-token search should find CS2_029');
  await page.getByLabel('搜索卡牌').fill('');
  await page.getByRole('button',{name:'0',exact:true}).click();
  const zero=await page.locator('.deck-card').first().getAttribute('data-card-id');
  if(await total()!==1||zero!=='CS2_231')throw Error('Cost 0 should show only Wisp, got '+zero);
  await page.getByRole('button',{name:'清除筛选'}).click();
  if(await total()!==all)throw Error('Clearing filters should restore every card');
  await page.getByLabel('卡牌类型').selectOption('Spell');
  if(await total()!==19)throw Error('Mage spell filter count changed: '+await total());
  await page.getByLabel('关键词').selectOption('Taunt');
  if(await total()!==0)throw Error('No Mage spell has Taunt');
  await page.getByRole('button',{name:'清除筛选'}).click();
  await page.getByLabel('排序').selectOption('attack');
  const first=await page.locator('.deck-card').first().getAttribute('data-card-id');
  if(first!=='NEW1_030')throw Error('Attack sort should lead with Deathwing, got '+first);
  await page.getByLabel('只看已选').check();
  if(await total()===0)throw Error('Only-selected should still show the preset deck');
  await page.getByRole('button',{name:'清除筛选'}).click();
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: filters (search, id, cost, kind, keyword, sort, only-selected)');
  process.exit(0);
}
if(mode==='classic88'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v23');
  if(!release)throw Error('Missing Classic v23 catalog');
  if(release.cards.length!==269||release.cards.filter(c=>c.collectible).length!==218)throw Error('Classic v23 catalog counts mismatch');
  if(release.presets.length!==9)throw Error('Classic v23 must offer nine fixed class decks');
  if(await page.locator('#release-id').inputValue()!==release.id)throw Error('Classic v23 is not selected by default');
  const starfire=release.cards.find(c=>c.id==='EX1_173');
  if(!starfire||!starfire.collectible||starfire.cost!==6||starfire.class!=='Druid'||starfire.targeting?.kind!=='Character'||starfire.targeting?.requirement!=='Required')throw Error('Starfire metadata mismatch');
  const protector=release.cards.find(c=>c.id==='CS2_232');
  if(!protector||!protector.collectible||protector.cost!==8||protector.attack!==8||protector.health!==8||!protector.keywords.includes('Taunt'))throw Error('Ironbark metadata mismatch');
  const isolated=resolve(artifacts,'classic88');await mkdir(isolated,{recursive:true});
  await page.locator('#hero-class').selectOption('Druid');
  await page.getByRole('button',{name:'新建卡组',exact:true}).click();
  const expected={EX1_173:['星火术','造成5点伤害，抽一张牌。'],CS2_232:['埃隆巴克保护者','嘲讽','随从 · 8 / 8']};
  for(const [id,parts] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    const text=await card.innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' UI text mismatch ('+part+'): '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await page.locator('#hero-class').selectOption('Mage');
  const mageDeck=bootstrap.saved_decks.find(d=>d.release_id==='classic-4944-classes-v23'&&d.class==='Mage');
  if(!mageDeck)throw Error('Missing seeded v23 Mage deck');
  await page.locator('#deck-preset').selectOption(mageDeck.id);
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v23'&&s.observation.players[0].class==='Mage'},before?.game_id??null,{timeout:20000});
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(isolated,'desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic88 (default v23, Starfire, Ironbark)');
  process.exit(0);
}
if(mode==='classic87'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v22');
  if(!release)throw Error('Missing Classic v87 catalog');
  if(release.cards.length!==267||release.cards.filter(c=>c.collectible).length!==216)throw Error('Classic v87 catalog counts mismatch');
  if(await page.locator('#release-id').inputValue()!==release.id)throw Error('Classic v87 is not selected by default');
  const nozdormu=release.cards.find(c=>c.id==='EX1_560');
  if(!nozdormu||!nozdormu.collectible||nozdormu.race!=='Dragon'||nozdormu.cost!==9)throw Error('Nozdormu metadata mismatch');
  if(await page.getByRole('button',{name:'返回牌桌'}).count())await page.getByRole('button',{name:'返回牌桌'}).click();
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  await page.getByLabel('卡组名称').fill('QA 战士卡组');
  await page.getByRole('button',{name:'保存卡组'}).click();
  await page.getByText('已保存',{exact:false}).waitFor();
  await page.getByRole('button',{name:'返回牌桌'}).click();
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v22'},before?.game_id??null,{timeout:20000});
  await page.getByRole('button',{name:/确认换牌/}).click();
  await page.locator('.turn-timer').waitFor();
  const shown=await page.locator('.turn-timer').innerText();
  if(!shown.includes('秒'))throw Error('Timer is not showing seconds: '+shown);
  await page.getByRole('button',{name:'暂停',exact:true}).click();
  await page.getByText('已暂停',{exact:false}).waitFor();
  await page.getByRole('button',{name:'继续',exact:true}).click();
  await page.locator('.turn-timer').waitFor();
  await page.screenshot({path:resolve(artifacts,'classic87','desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic87 (Nozdormu, timer, pause, saved deck)');
  process.exit(0);
}
if(mode==='classic86'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v21');
  if(!release)throw Error('Missing Classic v86 catalog');
  if(release.cards.length!==266||release.cards.filter(c=>c.collectible).length!==215)throw Error('Classic v86 catalog counts mismatch');
  if(release.presets.length!==9)throw Error('Classic v86 must offer nine fixed class decks');
  await page.locator('#release-id').selectOption(release.id);
  const isolated=resolve(artifacts,'classic86');
  const expected={EX1_570:[4,'撕咬','+4 攻击力','4 点护甲'],CS2_011:[3,'野蛮咆哮','+2 攻击力']};
  const rarity={EX1_570:'Rare',CS2_011:'Common'};
  for(const [id,[cost,name,a,b]] of Object.entries(expected)){
    const card=release.cards.find(c=>c.id===id);
    if(!card||!card.collectible||card.class!=='Druid'||card.cost!==cost)throw Error('Druid card metadata mismatch: '+id);
    if(card.rarity!==rarity[id])throw Error('Druid rarity mismatch: '+id);
    if(card.kind!=='Spell')throw Error('Druid card is not a spell: '+id);
    if(name.length===0||a.length===0)throw Error('Incomplete Druid expectation');
    void b;
  }
  if(release.cards.filter(c=>c.class==='Druid'&&c.collectible).length!==9)throw Error('Classic v86 must expose nine Druid cards');
  await page.locator('#hero-class').selectOption('Druid');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  for(const [id,[,name,first,second]] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    if(!(await card.count()))throw Error('Druid card missing from builder: '+id);
    const text=await card.innerText();
    for(const part of [name,first,...(second?[second]:[])])if(!text.includes(part))throw Error(id+' UI text mismatch ('+part+'): '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.screenshot({path:resolve(isolated,'desktop-deck.png'),fullPage:true});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v21'},before?.game_id??null,{timeout:20000});
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(isolated,'desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic86 (default, nine Druid cards buildable)');
  process.exit(0);
}
if(mode==='classic82'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v17');
  if(!release)throw Error('Missing Classic v82 catalog');
  if(release.presets.length!==9)throw Error('Classic v82 must offer nine class decks');
  const isolated=resolve(artifacts,'classic82');
  const tokens={Mekka1:['导航小鸡',1,0,1,undefined],Mekka2:['修理机器人',1,0,3,undefined],Mekka3:['壮胆机器人3000型',1,0,4,undefined],Mekka4:['变鸡器',1,0,3,undefined],Mekka4t:['小鸡',0,1,1,'Beast']};
  for(const [id,[name,cost,attack,health,race]] of Object.entries(tokens)){
    const token=release.cards.find(c=>c.id===id);
    if(!token||token.name!==name||token.cost!==cost||token.attack!==attack||token.health!==health||token.race!==race||token.collectible)throw Error('Archived token mismatch: '+id);
  }
  await page.locator('#release-id').selectOption(release.id);
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={EX1_564:['无面操纵者','选择另一个随从，成为它的复制','随从 · 3 / 3'],EX1_112:['格尔宾·梅卡托克','传说','随机召唤一件发明','随从 · 6 / 6']};
  for(const [id,parts] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    const text=await card.innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' text mismatch ('+part+'): '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  for(const id of Object.keys(tokens))if(await page.locator('.deck-card[data-card-id="'+id+'"]').count())throw Error('Archived invention is buildable: '+id);
  await page.screenshot({path:resolve(isolated,'desktop-deck.png'),fullPage:true});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  const before=await snap();
  await page.getByRole('button',{name:before?'重新开始':'开始对局',exact:true}).click();
  await page.waitForFunction(async previousId=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s&&s.game_id!==previousId&&s.observation.release.release_id==='classic-4944-classes-v17'},before?.game_id??null,{timeout:20000});
  await page.locator('.table').waitFor();
  await page.screenshot({path:resolve(isolated,'desktop-table.png'),fullPage:true});
  if(errors.length)throw Error('WebView errors: '+errors.join('; '));
  await browser.close();
  console.log('Native WebView QA complete: classic82 (welcome, deck, table, two cards, five archived tokens)');
  process.exit(0);
}
if(mode==='classic81'){
  const release=bootstrap.releases.find(r=>r.id==='classic-4944-classes-v16');
  if(!release)throw Error('Missing Classic v81 catalog');
  const isolated=resolve(artifacts,'classic81');await mkdir(isolated,{recursive:true});
  await page.locator('#release-id').selectOption('classic-4944-classes-v16');
  if(release.presets.length!==9)throw Error('Classic v81 must offer nine fixed class decks');
  for(const [id,name,attack,health] of [['EX1_tk29','魔暴龙',5,5],['EX1_tk28','松鼠',1,1]]){
    const token=release.cards.find(c=>c.id===id);
    if(!token||token.name!==name||token.attack!==attack||token.health!==health||token.race!=='Beast'||token.collectible)throw Error('Token mismatch: '+id);
  }
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    EX1_100:['游学者周卓','传说','每当一个玩家施放一个法术','另一个玩家的手牌','随从 · 0 / 4'],
    NEW1_029:['米尔豪斯·法力风暴','传说','下个回合','敌方法术','随从 · 4 / 4'],
    EX1_083:['工匠大师欧沃斯巴克','传说','另一个随从','魔暴龙','松鼠','随从 · 3 / 3'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    const text=await card.innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' text mismatch ('+part+'): '+text);
    if(id==='EX1_100'&&text.includes('战吼'))throw Error('Lorewalker Cho must not have Battlecry');
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic81');
  process.exit(0);
}
if(mode==='classic80'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v15'))throw Error('Missing Classic v80 catalog');
  const isolated=resolve(artifacts,'classic80');await mkdir(isolated,{recursive:true});
  await page.locator('#release-id').selectOption('classic-4944-classes-v15');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    NEW1_016:['船长的鹦鹉','随机将一张海盗牌从你的牌库置入你的手牌','随从 · 1 / 1'],
    NEW1_017:['鱼人杀手蟹','消灭一个鱼人，并获得+2/+2','随从 · 1 / 2'],
    EX1_062:['老瞎眼','冲锋','战场上每有一个其他鱼人，便获得+1攻击力','随从 · 2 / 4'],
    EX1_076:['小个子召唤师','第一张随从牌的法力值消耗减少（1）点','随从 · 2 / 2'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    const text=await card.innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' text mismatch ('+part+'): '+text);
    if((id==='EX1_062'||id==='EX1_076')&&text.includes('战吼'))throw Error(id+' must not have Battlecry: '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic80');
  process.exit(0);
}
if(mode==='classic79'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v14'))throw Error('Missing Classic v79 catalog');
  const isolated=resolve(artifacts,'classic79');await mkdir(isolated,{recursive:true});
  await page.locator('#release-id').selectOption('classic-4944-classes-v14');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    EX1_508:['暗鳞先知','所有其他鱼人获得+1攻击力','随从 · 1 / 1'],
    EX1_509:['鱼人招潮者','每当有一个鱼人被召唤，便获得+1攻击力','随从 · 1 / 2'],
    EX1_507:['鱼人领军','所有其他鱼人获得+2/+1','随从 · 3 / 3'],
    EX1_103:['寒光先知','战吼：使所有其他鱼人获得+2生命值','随从 · 2 / 3'],
    NEW1_027:['南海船长','你的其他海盗获得+1/+1','随从 · 3 / 3'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const card=page.locator('.deck-card[data-card-id="'+id+'"]');
    const text=await card.innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' text mismatch ('+part+'): '+text);
    if(id!=='EX1_103'&&text.includes('战吼'))throw Error(id+' must not have Battlecry: '+text);
    await card.screenshot({path:resolve(isolated,id+'.png')});
  }
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic79');
  process.exit(0);
}
if(mode==='classic78'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v13'))throw Error('Missing Classic v78 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v13');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    EX1_595:['诅咒教派领袖','每当你的其他随从死亡时，抽一张牌','随从 · 4 / 2'],
    EX1_059:['疯狂的炼金师','使一个随从的攻击力和生命值互换','随从 · 2 / 2'],
    EX1_089:['奥术傀儡','冲锋','使你的对手获得一个法力水晶','随从 · 4 / 2'],
    EX1_049:['年轻的酒仙','使一个友方随从从战场上移回你的手牌','随从 · 3 / 2'],
    EX1_057:['年迈的酒仙','使一个友方随从从战场上移回你的手牌','随从 · 5 / 4'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const text=await page.locator('.deck-card[data-card-id="'+id+'"]').innerText();
    for(const part of parts)if(!text.includes(part))throw Error(id+' text mismatch ('+part+'): '+text);
    if(id==='EX1_595'&&text.includes('战吼'))throw Error('Cult Master must not have Battlecry: '+text);
  }
  await page.locator('.deck-card[data-card-id="EX1_595"]').screenshot({path:resolve(artifacts,'desktop-cult-master-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic78');
  process.exit(0);
}
if(mode==='classic77'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v12'))throw Error('Missing Classic v77 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v12');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const bot=await page.locator('.deck-card[data-card-id=EX1_006]').innerText();
  const ghoul=await page.locator('.deck-card[data-card-id=tt_004]').innerText();
  if(!bot.includes('报警机器人')||!bot.includes('随机将你的手牌中的一张随从牌与该随从交换')||!bot.includes('随从 · 0 / 3'))throw Error('Alarm-o-Bot text mismatch: '+bot);
  if(!ghoul.includes('腐肉食尸鬼')||!ghoul.includes('每当一个随从死亡')||!ghoul.includes('随从 · 2 / 3'))throw Error('Ghoul text mismatch: '+ghoul);
  await page.locator('.deck-card[data-card-id=EX1_006]').screenshot({path:resolve(artifacts,'desktop-alarm-o-bot-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic77');
  process.exit(0);
}
if(mode==='classic76'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v11'))throw Error('Missing Classic v76 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v11');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const wing=await page.locator('.deck-card[data-card-id=NEW1_030]').innerText();
  const mukla=await page.locator('.deck-card[data-card-id=EX1_014]').innerText();
  if(!wing.includes('死亡之翼')||!wing.includes('弃掉你的手牌')||!wing.includes('随从 · 12 / 12'))throw Error('Deathwing text mismatch: '+wing);
  if(!mukla.includes('穆克拉')||!mukla.includes('获得2个香蕉')||!mukla.includes('随从 · 5 / 5'))throw Error('Mukla text mismatch: '+mukla);
  await page.locator('.deck-card[data-card-id=NEW1_030]').screenshot({path:resolve(artifacts,'desktop-deathwing-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic76');
  process.exit(0);
}
if(mode==='classic75'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v10'))throw Error('Missing Classic v75 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v10');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const bomber=await page.locator('.deck-card[data-card-id=EX1_082]').innerText();
  if(!bomber.includes('疯狂投弹者')||!bomber.includes('随机分配于其他角色身上')||!bomber.includes('随从 · 3 / 2'))throw Error('Mad Bomber text mismatch: '+bomber);
  await page.locator('.deck-card[data-card-id=EX1_082]').screenshot({path:resolve(artifacts,'desktop-mad-bomber-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic75');
  process.exit(0);
}
if(mode==='classic74'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v9'))throw Error('Missing Classic v74 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v9');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const tech=await page.locator('.deck-card[data-card-id=EX1_085]').innerText();
  const mage=await page.locator('.deck-card[data-card-id=EX1_584]').innerText();
  if(!tech.includes('精神控制技师')||!tech.includes('随机控制其中一个')||!tech.includes('随从 · 3 / 3'))throw Error('Mind Control Tech text mismatch: '+tech);
  if(!mage.includes('年迈的法师')||!mage.includes('使相邻的随从获得法术伤害+1')||!mage.includes('随从 · 2 / 5'))throw Error('Ancient Mage text mismatch: '+mage);
  await page.locator('.deck-card[data-card-id=EX1_085]').screenshot({path:resolve(artifacts,'desktop-mind-control-tech-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic74');
  process.exit(0);
}
if(mode==='classic73'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v8'))throw Error('Missing Classic v73 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v8');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const illidan=await page.locator('.deck-card[data-card-id=EX1_614]').innerText();
  const smith=await page.locator('.deck-card[data-card-id=CS2_221]').innerText();
  if(!illidan.includes('伊利丹·怒风')||!illidan.includes('召唤一个埃辛诺斯之焰')||!illidan.includes('随从 · 7 / 5'))throw Error('Illidan card text mismatch: '+illidan);
  if(!smith.includes('恶毒铁匠')||!smith.includes('激怒：你的武器获得+2攻击力。')||!smith.includes('随从 · 4 / 6'))throw Error('Spiteful Smith card text mismatch: '+smith);
  await page.locator('.deck-card[data-card-id=EX1_614]').screenshot({path:resolve(artifacts,'desktop-illidan-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic73');
  process.exit(0);
}
if(mode==='classic72'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v7'))throw Error('Missing Classic v72 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v7');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const light=await page.locator('.deck-card[data-card-id=EX1_001]').innerText();
  const secret=await page.locator('.deck-card[data-card-id=EX1_080]').innerText();
  if(!light.includes('圣光护卫者')||!light.includes('+2攻击力')||!light.includes('随从 · 1 / 2'))throw Error('Lightwarden card text mismatch: '+light);
  if(!secret.includes('奥秘守护者')||!secret.includes('+1/+1')||!secret.includes('随从 · 1 / 2'))throw Error('Secretkeeper card text mismatch: '+secret);
  await page.locator('.deck-card[data-card-id=EX1_001]').screenshot({path:resolve(artifacts,'desktop-lightwarden-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic72');
  process.exit(0);
}
if(mode==='classic71'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v6'))throw Error('Missing Classic v71 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v6');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const knight=await page.locator('.deck-card[data-card-id="EX1_590"]').innerText();
  for(const part of ['血骑士','所有随从失去圣盾。每有一个随从失去圣盾，便获得+3/+3。','随从 · 3 / 3']){
    if(!knight.includes(part))throw Error(`Blood Knight text mismatch (${part}): ${knight}`);
  }
  const shield=await page.locator('.deck-card[data-card-id="EX1_023"]').innerText();
  if(!shield.includes('圣盾'))throw Error('Recommended deck lacks Divine Shield target');
  await page.locator('.deck-card[data-card-id="EX1_590"]').screenshot({path:resolve(artifacts,'desktop-blood-knight-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic71');
  process.exit(0);
}
if(mode==='classic70'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v5'))throw Error('Missing Classic v70 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v5');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    'EX1_616':['法力怨魂','召唤所有随从的法力值消耗增加（1）点。','随从 · 2 / 2'],
    'CS2_227':['风险投资公司雇佣兵','你的随从牌的法力值消耗增加（3）点。','随从 · 7 / 6'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const text=await page.locator(`.deck-card[data-card-id="${id}"]`).innerText();
    for(const part of parts)if(!text.includes(part))throw Error(`${id} text mismatch (${part}): ${text}`);
  }
  await page.locator('.deck-card[data-card-id="EX1_616"]').screenshot({path:resolve(artifacts,'desktop-mana-wraith-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic70');
  process.exit(0);
}
if(mode==='classic69'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v4'))throw Error('Missing Classic v69 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v4');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const expected={
    'EX1_102':['攻城车','在你的回合开始时，对一个随机敌人造成2点伤害','随从 · 1 / 4'],
    'EX1_557':['纳特·帕格','在你的回合开始时，你有50%的几率额外抽一张牌','随从 · 0 / 4'],
    'NEW1_021':['末日预言者','在你的回合开始时，消灭所有随从','随从 · 0 / 7'],
  };
  for(const [id,parts] of Object.entries(expected)){
    const text=await page.locator(`.deck-card[data-card-id="${id}"]`).innerText();
    for(const part of parts)if(!text.includes(part))throw Error(`${id} text mismatch (${part}): ${text}`);
  }
  await page.locator('.deck-card[data-card-id="NEW1_021"]').screenshot({path:resolve(artifacts,'desktop-doomsayer-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
  await browser.close();
  console.log('Native WebView QA complete: classic69');
  process.exit(0);
}
if(mode==='smoke'){
  if(!bootstrap.releases.some(r=>r.id==='classic-4944-classes-v2'))throw Error('Missing current v67 catalog');
  await page.locator('#release-id').selectOption('classic-4944-classes-v2');
  await page.getByRole('button',{name:/编辑当前卡组|编辑开局牌组|自定义牌组/}).click();
  const text=await page.locator('.deck-card[data-card-id="EX1_249"] p').innerText();
  if(!text.includes('在你的回合结束时，对所有其他角色造成2点伤害')||text.includes('召唤所有在本回合中死亡'))throw Error(`Baron Geddon text mismatch: ${text}`);
  await page.locator('.deck-card[data-card-id="EX1_249"]').screenshot({path:resolve(artifacts,'desktop-geddon-card.png')});
  await page.getByRole('button',{name:'返回牌桌'}).click();
}
if(process.argv[3])await page.locator('#hero-class').selectOption(process.argv[3]);
const previous=await snap();
let restarted=false;
if(!previous){await page.getByRole('button',{name:'⚙ 开局设置'}).click();await page.getByRole('button',{name:'进入酒馆',exact:true}).click();restarted=true;}
else if(previous.observation.phase==='Finished'||process.argv[3]&&previous.observation.players[0].class!==process.argv[3]){
 await page.getByRole('button',{name:'重新开始',exact:true}).click();restarted=true;
}
else await page.getByRole('button',{name:'⚙ 开局设置'}).click();
await page.locator('.table').waitFor();
// Do not mistake the prior match's idle snapshot for the new match's completed
// AI mulligan. Both identity and revision must belong to the current UI match.
await page.waitForFunction(async({previousId,restarted})=>{
 const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');
 return s&&!s.computer_pending&&(!restarted||s.game_id!==previousId);
},{previousId:previous?.game_id??null,restarted});
let s=await snap();
await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
async function assertImmuneLabels(snapshot){
  for(const [index,player] of snapshot.observation.players.entries()){
    const owner=index===0?'One':'Two';
    const label=page.locator(`.hero-row:has(.hero[data-player="${owner}"]) .status-row .immune-label`);
    if(await label.count()!==Number(Boolean(player.immune)))throw Error(`Immune label differs from public observation for ${owner}`);
  }
}
await assertImmuneLabels(s);
let details={};
if(s.observation.phase==='Mulligan'){
  while(await page.locator('.hand-card.replacing').count())await page.locator('.hand-card.replacing').first().click();
  if(mode==='full'&&bootstrap.releases.find(r=>r.id===s.observation.release.release_id).cards.some(c=>c.id==='NEW1_041')){
    for(const c of s.observation.hand.filter(c=>c.card_id!=='NEW1_041'))await page.locator(`.hand-card[data-handle="${c.handle}"]`).click();
  }
    // The AI may mulligan between the last poll and this click; a rejected stale
  // submit re-syncs the snapshot, so retry briefly until the phase leaves Mulligan.
  for(let i=0;i<10;i++){
    if((await snap()).observation.phase!=='Mulligan')break;
    await page.getByRole('button',{name:/确认换牌/}).click();
    await page.waitForTimeout(400);
  }
  await page.waitForFunction(()=>!document.querySelector('.turn-bar button.primary'));
}
await page.waitForTimeout(600);
await page.screenshot({path:resolve(artifacts,'desktop-board.png'),fullPage:true});
if(mode==='full'){
 const targetLocator=t=>'Hero'in t?page.locator(`.hero[data-player="${t.Hero}"]`):page.locator(`.minion[data-handle="${t.Minion}"]`);
 let actions=0; let shieldCaptured=false; let freezeCaptured=false; let silenceCaptured=false; let silencePlays=0; let windfuryCaptured=false; let secondAttacks=0; let stealthCaptured=false; let protectedSnapshots=0; let stealthAttacks=0; let spellDamageCaptured=false; let boostedSpells=0;
 for(let i=0;i<1600;i++){
  s=await snap();const v=s.observation;
  if(v.phase==='Finished')break;
  if(v.active_player==='Two'||!v.legal_actions.some(a=>a.action.type!=='Concede')){await page.waitForTimeout(150);continue;}
  await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${v.revision}"]`).waitFor();
  await assertImmuneLabels(s);
  if(!shieldCaptured&&await page.locator('.minion.divine-shield').count()>0){await page.screenshot({path:resolve(artifacts,'desktop-shield.png'),fullPage:true});shieldCaptured=true;}
  if(!freezeCaptured&&await page.locator('.minion.frozen, .hero-plate.frozen').count()>0){await page.screenshot({path:resolve(artifacts,'desktop-freeze.png'),fullPage:true});freezeCaptured=true;}
  if(!silenceCaptured&&v.players.some(p=>p.board.some(m=>m.silenced))){await page.screenshot({path:resolve(artifacts,'desktop-silence.png'),fullPage:true});silenceCaptured=true;}
  if(!windfuryCaptured&&v.players.some(p=>p.board.some(m=>m.windfury&&m.attacks_used===1))){await page.screenshot({path:resolve(artifacts,'desktop-windfury.png'),fullPage:true});windfuryCaptured=true;}
  if(!stealthCaptured&&v.players.some(p=>p.board.some(m=>m.stealth))){await page.screenshot({path:resolve(artifacts,'desktop-stealth.png'),fullPage:true});stealthCaptured=true;}
  if(!spellDamageCaptured&&v.players.some(p=>p.spell_damage>0)){await page.screenshot({path:resolve(artifacts,'desktop-spell-damage.png'),fullPage:true});spellDamageCaptured=true;}
  const protectedHandles=new Set(v.players[1].board.filter(m=>m.stealth).map(m=>m.handle));
  if(protectedHandles.size){
    protectedSnapshots++;
    for(const {action} of v.legal_actions){const t=action.type==='Attack'?action.defender:['PlayCard','UseHeroPower'].includes(action.type)?action.target:null;if(t&&'Minion'in t&&protectedHandles.has(t.Minion))throw Error('Enemy Stealth appeared as a legal target');}
  }
  const l=v.legal_actions;
  const chosen=l.find(x=>x.action.type==='PlayCard'&&v.hand.find(c=>c.handle===x.action.card)?.card_id==='NEW1_041'&&v.players[1].board.some(m=>m.attack<=2))
    ??l.find(x=>x.action.type==='Attack'&&'Hero'in x.action.defender)
    ??l.find(x=>x.action.type==='Attack')
    ??l.find(x=>x.action.type==='PlayCard'&&(x.action.target===null||JSON.stringify(x.action.target)===JSON.stringify({Hero:'Two'})))
    ??l.find(x=>x.action.type==='UseHeroPower'&&(x.action.target===null||JSON.stringify(x.action.target)===JSON.stringify({Hero:'Two'})))
    ??l.find(x=>x.action.type==='PlayCard')
    ??l.find(x=>x.action.type==='EndTurn');
  if(!chosen)throw Error('No non-concede choice');
  const a=chosen.action;
  let expectedSpellHit=null;
  let expectedRandomVictims=null;
  if(a.type==='EndTurn')await page.getByRole('button',{name:'结束回合',exact:true}).click();
  else if(a.type==='Attack'){
    if('Minion'in a.attacker&&v.players[0].board.some(m=>m.handle===a.attacker.Minion&&m.stealth))stealthAttacks++;
    if('Minion'in a.attacker&&v.players[0].board.some(m=>m.handle===a.attacker.Minion&&m.windfury&&m.attacks_used===1))secondAttacks++;
    await targetLocator(a.attacker).click();await targetLocator(a.defender).click();
  }else if(a.type==='UseHeroPower'){
    await page.locator('.hero-row.mine .power').click();if(a.target)await targetLocator(a.target).click();
  }else if(a.type==='PlayCard'){
    await page.locator(`.hand-card[data-handle="${a.card}"]`).click();
    for(const handle of protectedHandles){if(await page.locator(`.minion[data-handle="${handle}"].targetable`).count())throw Error('Enemy Stealth highlighted as target');}
    const hand=v.hand.find(c=>c.handle===a.card);
    const def=bootstrap.releases.find(r=>r.id===v.release.release_id).cards.find(c=>c.id===hand.card_id);
    const randomDestroy=def.effects.find(e=>e.op==='DestroyRandomEnemyMinion');
    if(randomDestroy)expectedRandomVictims=v.players[1].board.filter(m=>m.attack<=randomDestroy.max_attack).map(m=>m.card_id);
    if(def.kind==='Spell'){
      if(v.players[0].spell_damage>0&&def.effects.some(e=>['Damage','DamageMinions'].includes(e.op)))boostedSpells++;
      const hit=def.effects.find(e=>e.op==='Damage');
      if(hit&&a.target&&'Hero'in a.target)expectedSpellHit={hero:a.target.Hero,amount:hit.amount+v.players[0].spell_damage};
    }
    if(def.effects.some(e=>e.op==='Silence')){
      if(await page.locator('.hero-plate.targetable').count())throw Error('Silence exposed hero targets');
      if(a.target){await targetLocator(a.target).and(page.locator('.targetable')).waitFor();}
      silencePlays++;
    }
    if(a.target)await targetLocator(a.target).click();
    if(a.position!==null){
      // A targeted minion with one legal position may auto-commit on target click.
      const pending=await snap();
      if(pending.observation.revision===v.revision)await page.locator(`.insert[data-position="${a.position}"]`).click();
    }
  }
  for(let j=0;j<40;j++){const next=await snap();if(next.observation.revision!==v.revision)break;await page.waitForTimeout(50);}
  const next=await snap();if(next.observation.revision===v.revision)throw Error(`UI action did not commit: ${JSON.stringify(a)}`);
  if(expectedSpellHit){
    const oldSequence=BigInt(s.log.at(-1)?.sequence??'0');
    const batch=next.log.find(b=>b.actor==='One'&&BigInt(b.sequence)>oldSequence);
    if(!batch?.events.some(e=>e.Damaged?.target?.Hero===expectedSpellHit.hero&&e.Damaged.amount===expectedSpellHit.amount))throw Error('Committed spell damage differs from public bonus');
  }
  if(expectedRandomVictims!==null){
    const oldSequence=BigInt(s.log.at(-1)?.sequence??'0');
    const batch=next.log.find(b=>b.actor==='One'&&BigInt(b.sequence)>oldSequence);
    const deaths=batch?.events.filter(e=>e.Died).map(e=>e.Died)??[];
    if(deaths.length!==(expectedRandomVictims.length?1:0)||deaths.some(d=>d.owner!=='Two'||!expectedRandomVictims.includes(d.card)))throw Error('Random destruction violated the public candidate filter');
    console.log('Kodo battlecry candidates:',expectedRandomVictims.length,'destroyed:',deaths.length);
  }
  actions++;
  if(actions%10===0)console.log('UI actions',actions,'turn',next.observation.turn);
 }
 s=await snap();
 if(s.observation.phase!=='Finished')throw Error('Native UI full game did not finish');
 await page.screenshot({path:resolve(artifacts,'desktop-result.png'),fullPage:true});
 const shieldBreaks=s.log.flatMap(b=>b.events).filter(e=>e.ShieldLost).length;
 const frozenEvents=s.log.flatMap(b=>b.events).filter(e=>e.Frozen).length;
 console.log('Public freeze events:',frozenEvents,'freeze screenshot:',freezeCaptured);
 console.log('Public shield-break events:',shieldBreaks,'shield screenshot:',shieldCaptured);
 console.log('Human silence plays:',silencePlays,'silence screenshot:',silenceCaptured);
 console.log('Human Windfury second attacks:',secondAttacks,'windfury screenshot:',windfuryCaptured);
 console.log('Enemy Stealth protected snapshots:',protectedSnapshots,'human reveal attacks:',stealthAttacks);
 console.log('Human boosted spells:',boostedSpells,'spell damage screenshot:',spellDamageCaptured);
 details={release:s.observation.release.release_id,humanActions:actions,shieldBreaks,frozenEvents,silencePlays,windfurySecondAttacks:secondAttacks,protectedSnapshots,stealthAttacks,boostedSpells};
 console.log('Full native UI match completed:',JSON.stringify(s.observation.outcome),'human actions',actions);
}
if(errors.length)throw Error(errors.join('\n'));
await writeFile(resolve(artifacts,'desktop-qa.json'),JSON.stringify({mode,page:page.url(),revision:(await snap()).observation.revision,...details,errors},null,2));
console.log('Native WebView QA complete:',mode);
await browser.close();
