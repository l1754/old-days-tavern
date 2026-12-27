import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { mkdir, writeFile, readFile, copyFile } from 'node:fs/promises';
import { randomUUID } from 'node:crypto';
import assert from 'node:assert/strict';

const root = resolve(import.meta.dirname, '..');
const out = resolve(process.env.TAVERN_QA_ARTIFACT_DIR || '.tools/artifacts/0591-native/manual');
const { chromium } = createRequire(resolve(root, 'apps/desktop/package.json'))('@playwright/test');
const releaseId = 'classic-4944-classes-v33';
const report = { passed: false, origin: null, appVersion: null, releaseId, fullCoverage: false, coverageLimitations: [{scope:'enemy-turn live Bear Taunt legal attacks',reason:'native One observation does not expose opponent legal actions during AI turn',authoritativeTest:'crates/game-engine/src/classic_v95_tests.rs::v95_cat_has_immediate_legal_attack_and_bear_blocks_non_taunt_targets',independentTestRun:'parent'}, {scope:'Cenarius zero/one Treant board-capacity cases',reason:'bounded native UI fixture only targets a two-Treant nonzero insertion slot',authoritativeTest:'crates/game-engine/src/classic_v95_tests.rs::v95_cenarius_flanks_parent_at_every_position_and_capacity',independentTestRun:'parent'}], checks: [], scenarios: {}, errors: [] };
await mkdir(out, { recursive: true });
let browser;
const short = s => ({ revision:s?.observation?.revision, turn:s?.observation?.turn, phase:s?.observation?.phase, active:s?.observation?.active_player, pending:s?.computer_pending, hand:s?.observation?.hand?.map(c=>({id:c.card_id,handle:c.handle})), board:s?.observation?.players?.map(p=>p.board.map(m=>({id:m.card_id,handle:m.handle,attack:m.attack,health:m.health,taunt:m.taunt,can_attack:m.can_attack}))), mana:s?.observation?.players?.map(p=>p.mana) });
try {
  assert(/^\d+$/.test(process.env.DSH_WEBVIEW_PORT || ''), 'Launcher must supply matched CDP port');
  browser = await chromium.connectOverCDP('http://127.0.0.1:' + process.env.DSH_WEBVIEW_PORT);
  const pages = browser.contexts().flatMap(c=>c.pages()).filter(p=>p.url().startsWith('http://tauri.localhost/'));
  assert.equal(pages.length, 1, 'Expected exactly one offline native WebView2 target');
  const page = pages[0];
  page.setDefaultTimeout(6000);
  page.on('pageerror', e=>report.errors.push(e.message));
  report.origin = await page.evaluate(()=>location.origin);
  assert.equal(report.origin, 'http://tauri.localhost');
  await page.waitForFunction(()=>!!window.__TAURI_INTERNALS__);
  const invoke = (name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
  const boot = await invoke('bootstrap');
  report.appVersion = boot.app_version;
  assert.equal(boot.app_version,'0.59.1','Native candidate version (old candidate must fail here)');
  const release = boot.releases.find(r=>r.id===releaseId);
  assert(release,'Native v33 catalog missing');
  report.defaultRelease = boot.default_release_id ?? boot.defaultReleaseId ?? null;
  // Verify actual UI-selected default rather than guessing bootstrap field spelling.
  await page.getByRole('button',{name:'⚙ 开局设置'}).click();
  report.initialUiRelease = await page.locator('#release-id').inputValue();
  assert.equal(report.initialUiRelease, releaseId, 'Fresh isolated profile must select v33 by default');
  await page.locator('#release-id').selectOption(releaseId);
  await page.locator('#hero-class').selectOption('Druid');
  assert.equal(await page.locator('#release-id').inputValue(), releaseId);
  report.checks.push('native 0.59.1 bootstrap; fresh UI default and explicit selection v33; offline origin');
  const base = release.presets.find(p=>p.rules.class==='Druid')?.cards;
  assert.equal(base?.length,30,'Druid preset must contain thirty cards');
  const definitions = new Map(release.cards.map(c=>[c.id,c]));
  for (const id of ['EX1_165','EX1_165t1','EX1_165t2','CS2_012','EX1_573','EX1_573t']) assert(definitions.has(id),'v33 missing '+id);
  const deck = [...base];
  const want = {EX1_165:2,CS2_012:2,EX1_573:1};
  for (const [id,count] of Object.entries(want)) {
    while(deck.filter(x=>x===id).length<count) {
      const at=deck.findLastIndex(x=>!Object.hasOwn(want,x));
      assert(at>=0,'Cannot replace preset filler for '+id);
      deck[at]=id;
    }
  }
  assert.deepEqual(await invoke('validate_deck',{releaseId,heroClass:'Druid',cards:deck}),[],'Native engine must accept unmodified-rule legal deck');
  report.deck=deck;
  const defensiveIds=['EX1_405','CS1_042','CS2_121','CS2_125','CS2_127','CS2_179','CS1_069','EX1_396','CS2_119','EX1_597','EX1_399','CS2_181','EX1_390','CS2_168'];
  const cenariusDeck=['EX1_573',...defensiveIds.flatMap(id=>[id,id]),'EX1_164'];
  assert.equal(cenariusDeck.length,30);
  for(const id of cenariusDeck)assert(definitions.get(id)?.collectible,'Defensive fixture contains unavailable card: '+id);
  assert.deepEqual(await invoke('validate_deck',{releaseId,heroClass:'Druid',cards:cenariusDeck}),[],'Native engine must validate defensive Cenarius deck');
  report.cenariusDeck=cenariusDeck;
  const snap=()=>invoke('get_snapshot');
  const act=(s,action)=>invoke('submit_action',{command:{protocol_version:1,game_id:s.game_id,request_id:randomUUID(),expected_revision:s.observation.revision,action}});
  async function waitMine(max=18000){let s;const deadline=Date.now()+max;while(Date.now()<deadline){s=await snap();if(s?.observation?.phase==='Playing'&&s.observation.active_player==='One'&&!s.computer_pending&&s.observation.legal_actions.some(a=>a.action.type==='EndTurn'))return s;await page.waitForTimeout(100);}throw Error('No own legal turn: '+JSON.stringify(short(s)));}
  function legalPlay(s,id,choice){const card=s.observation.hand.find(c=>c.card_id===id&&s.observation.legal_actions.some(a=>a.action.type==='PlayCard'&&a.action.card===c.handle&&(!choice||a.action.choice===choice)));if(!card)return null;const actions=s.observation.legal_actions.filter(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&(!choice||a.action.choice===choice));return {card,actions};}
  async function start(entry,options={}){let s=await invoke('new_game',{heroClass:'Druid',releaseId,deck:options.deck??deck,opponentClass:options.opponentClass??'Warrior',presetId:null});const opening=s.observation.hand.map(c=>({id:c.card_id,handle:c.handle}));const keep=opening.filter(c=>['EX1_165','EX1_573'].includes(c.id));const cards=keep.length?[]:opening.map(c=>c.handle);const mull=s.observation.legal_actions.find(a=>a.action.type==='Mulligan'&&JSON.stringify(a.action.cards)===JSON.stringify(cards));assert(mull,'Chosen mulligan must be legal');await act(s,mull.action);entry.opening=opening;entry.mulligan=cards;return waitMine();}
  async function endTurn(s){const end=s.observation.legal_actions.find(a=>a.action.type==='EndTurn');assert(end,'No legal EndTurn');await act(s,end.action);return waitMine();}
  async function uiRestore(s,tag){const receipt=await invoke('save_game');assert(receipt.path.toLowerCase().startsWith(out.toLowerCase()),'Save escaped isolated artifact directory: '+receipt.path);const dest=resolve(out,tag+'-fixture.tavern.json');await copyFile(receipt.path,dest);await page.reload();await page.locator('.table').waitFor({timeout:15000});const menu=page.locator('details.battle-menu:not([open])>summary');if(await menu.count())await menu.click();await page.getByRole('button',{name:'读取存档',exact:true}).click();await page.locator('.file-toolbar').getByText('存档已恢复',{exact:false}).waitFor();const loaded=await snap();assert.deepEqual(loaded.observation,s.observation,'Native save/UI load observation drift');return dest;}
  async function replay(tag,card,choice,position){const receipt=await invoke('export_replay');assert(receipt.path.toLowerCase().startsWith(out.toLowerCase()),'Replay escaped isolated artifact directory');const dest=resolve(out,tag+'-replay.tavern.json');await copyFile(receipt.path,dest);const json=JSON.parse(await readFile(dest,'utf8'));const step=json.payload.replay.steps.at(-1);assert.equal(step.request.action.type,'PlayCard');assert.equal(step.request.action.card,card);if(choice)assert.equal(step.request.action.choice,choice);if(position!==undefined)assert.equal(step.request.action.position,position);return {path:dest,action:step.request.action,digest:step.digest};}
  async function clickCard(card,choice,position){await page.locator('.hand-card[data-handle="'+card.handle+'"]').click();if(choice){const group=page.getByRole('group',{name:'抉择分支'});await group.waitFor();const buttons=group.getByRole('button');assert.equal(await buttons.count(),2,'Expected two branch choices');const label=choice==='EX1_165a'?'猎豹':choice==='EX1_165b'?'熊': '召唤';await buttons.filter({hasText:label}).click();}await page.locator('.board-row.mine .insert[data-position="'+position+'"]').click();}
  async function findScenario(tag,id,choice,maxStarts,maxTurns,condition){const trace=[];for(let n=1;n<=maxStarts;n++){const item={attempt:n};trace.push(item);let s;try{s=await start(item);for(let t=0;t<maxTurns;t++){item.last=short(s);if(condition(s,legalPlay(s,id,choice)))return {s,trace};s=await endTurn(s);}}catch(e){item.stop=String(e);}}report.scenarios[tag]={status:'incomplete: bounded native construction failed',limits:{maxStarts,maxTurns},trace};return null;}
  async function form(tag,choice,expected){const found=await findScenario(tag,'EX1_165',choice,12,8,(s,p)=>!!p&&s.observation.players[1].board.every(m=>!m.taunt));if(!found)return;const {s,trace}=found, p=legalPlay(s,'EX1_165',choice);const action=p.actions.find(a=>a.action.position===0)?.action;assert(action,'No legal leftmost form placement');const fixture=await uiRestore(s,tag);await clickCard(p.card,choice,0);await page.waitForFunction(async rev=>(await window.__TAURI_INTERNALS__.invoke('get_snapshot'))?.observation?.revision!==rev,s.observation.revision);const after=await snap();const body=after.observation.players[0].board.find(m=>m.handle===p.card.handle);const proof={status:'checking',fixture,trace,before:short(s),after:short(after),body,replay:await replay(tag,p.card.handle,choice,0)};report.scenarios[tag]=proof;await page.screenshot({path:resolve(out,tag+'-board.png'),fullPage:true});assert(body,'Played form absent');assert.equal(body.card_id,expected);assert.equal(body.attack,4);if(tag==='cat'){assert.equal(body.health,4);assert.equal(body.can_attack,true);assert(after.observation.legal_actions.some(a=>a.action.type==='Attack'&&a.action.attacker?.Minion===body.handle),'Immediately legal cat Attack absent');const badge=page.locator('.board-row.mine .card-face.minion[data-handle="'+body.handle+'"] .keyword-badge');assert((await badge.allTextContents()).some(x=>x.includes('冲锋')),'Visible Charge badge absent');proof.badge=await badge.allTextContents();}else{assert.equal(body.health,6);assert.equal(body.taunt,true);const badge=page.locator('.board-row.mine .card-face.minion[data-handle="'+body.handle+'"] .keyword-badge');assert((await badge.allTextContents()).some(x=>x.includes('嘲讽')),'Visible Taunt badge absent');proof.badge=await badge.allTextContents();}proof.status='passed';report.checks.push(tag+' UI form and engine observation verified');}
  async function swipe(){const tag='swipe';const found=await findScenario(tag,'CS2_012',null,12,7,(s,p)=>!!p);if(!found)return;const {s,trace}=found,p=legalPlay(s,'CS2_012');const fixture=await uiRestore(s,tag);await page.locator('.hand-card[data-handle="'+p.card.handle+'"]').hover();const preview=page.getByRole('region',{name:'卡牌详情'});await preview.waitFor();const text=await preview.locator('.preview-effect').innerText();const proof={status:'checking',fixture,trace,preview:text};report.scenarios[tag]=proof;assert(/4点伤害/.test(text)&&/其他敌人造成1点伤害/.test(text),'Swipe preview not pure 4/1: '+text);assert(!text.includes('$'),'Swipe preview contains dollar placeholder: '+text);await page.screenshot({path:resolve(out,'swipe-preview.png'),fullPage:true});proof.status='passed';report.checks.push('Swipe native preview pure 4/1, no dollar');}
  async function cenarius(){const tag='cenarius';const trace=[];let found=null;for(let n=1;n<=16&&!found;n++){const item={attempt:n};trace.push(item);try{let s=await start(item,{deck:cenariusDeck,opponentClass:'Priest'});for(let t=0;t<12;t++){item.last=short(s);const p=legalPlay(s,'EX1_573','EX1_573b');if(p&&s.observation.players[0].board.length>=2&&s.observation.players[0].board.length<=5&&p.actions.some(a=>a.action.position===1)){found=s;break;}item.plays??=[];for(let play=0;play<5&&s.observation.players[0].board.length<5;play++){const legal=s.observation.hand.filter(c=>definitions.get(c.card_id)?.kind==='Minion'&&c.card_id!=='EX1_573').flatMap(c=>s.observation.legal_actions.filter(a=>a.action.type==='PlayCard'&&a.action.card===c.handle&&a.action.position===s.observation.players[0].board.length&&a.action.choice==null).map(a=>({c,a,def:definitions.get(c.card_id)}))).sort((a,b)=>(b.def.health+2*Number(b.def.keywords.includes('Taunt'))+b.def.cost)-(a.def.health+2*Number(a.def.keywords.includes('Taunt'))+a.def.cost));if(!legal.length)break;item.plays.push({turn:s.observation.turn,id:legal[0].c.card_id,position:legal[0].a.action.position});await act(s,legal[0].a.action);s=await snap();assert.equal(s.observation.active_player,'One','Play must remain on own turn');}s=await endTurn(s);}}catch(e){item.stop=String(e);}}if(!found){report.scenarios[tag]={status:'incomplete: no legal 2-5 existing bodies and Cenarius vs Priest in 16 starts / 12 turns',trace};return;}const s=found,p=legalPlay(s,'EX1_573','EX1_573b');const prior=s.observation.players[0].board.map(m=>m.handle);const fixture=await uiRestore(s,tag);await clickCard(p.card,'EX1_573b',1);await page.waitForFunction(async rev=>(await window.__TAURI_INTERNALS__.invoke('get_snapshot'))?.observation?.revision!==rev,s.observation.revision);const after=await snap(), board=after.observation.players[0].board, pos=board.findIndex(m=>m.handle===p.card.handle);const proof={status:'checking',fixture,trace,prior,board,replay:await replay(tag,p.card.handle,'EX1_573b',1)};report.scenarios[tag]=proof;assert(pos>0&&pos<board.length-1,'Cenarius not flanked');assert.equal(board[pos].card_id,'EX1_573');assert.equal(board[pos-1].card_id,'EX1_573t');assert.equal(board[pos+1].card_id,'EX1_573t');assert.equal(pos,2,'Left Treant must occupy selected slot 1 before parent');assert.deepEqual(board.filter(m=>prior.includes(m.handle)).map(m=>m.handle),prior,'Pre-existing relative board order changed');assert.equal(board.filter(m=>m.card_id==='EX1_573t').length,2);assert(board[pos-1].taunt&&board[pos+1].taunt);const ui=await page.locator('.board-row.mine .card-face.minion').evaluateAll(els=>els.map(e=>Number(e.dataset.handle)));assert.deepEqual(ui,board.map(m=>m.handle),'WebView board order diverges from engine');await page.screenshot({path:resolve(out,'cenarius-flanks.png'),fullPage:true});proof.status='passed';report.checks.push('Cenarius UI position 1, left/right Treants, preserved board order');}
  await form('cat','EX1_165a','EX1_165t1');
  await form('bear','EX1_165b','EX1_165t2');
  await swipe();
  await cenarius();
  if(report.errors.length)throw Error('WebView page errors: '+report.errors.join('; '));
  const failed=Object.entries(report.scenarios).filter(([,v])=>v.status!=='passed');
  if(failed.length)throw Error('Incomplete bounded scenarios: '+failed.map(([k])=>k).join(','));
  report.passed=true;
} catch(e){report.failure=String(e?.stack??e);console.error(report.failure);process.exitCode=1;}
finally {await writeFile(resolve(out,'report.json'),JSON.stringify(report,null,2));if(browser)await browser.close();}
console.log('QA_0591_RESULT '+JSON.stringify({passed:report.passed,checks:report.checks,scenarios:Object.fromEntries(Object.entries(report.scenarios).map(([k,v])=>[k,v.status])),failure:report.failure}));
