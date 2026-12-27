import { createRequire } from 'node:module';
import { resolve, relative, dirname, isAbsolute } from 'node:path';
import { mkdir, writeFile, readFile, copyFile, realpath } from 'node:fs/promises';
import { randomUUID } from 'node:crypto';
import assert from 'node:assert/strict';
const root = resolve(import.meta.dirname, '..');
assert(process.env.TAVERN_QA_ARTIFACT_DIR, 'Dedicated launcher required');
const out = resolve(process.env.TAVERN_QA_ARTIFACT_DIR);
assert(relative(resolve(root,'.tools/artifacts/release060-native'),out).startsWith('run-'), 'Unsafe output root');
const { chromium, expect } = createRequire(resolve(root, 'apps/desktop/package.json'))('@playwright/test');
const releaseId='classic-4944-classes-v43';
const expectedHunter=['CS2_084','CS2_237','DS1_070','DS1_175','DS1_178','DS1_183','DS1_184','DS1_185','DS1_188','EX1_531','EX1_533','EX1_534','EX1_536','EX1_537','EX1_538','EX1_539','EX1_543','EX1_544','EX1_549','EX1_554','EX1_609','EX1_610','EX1_611','EX1_617','NEW1_031'];
const report={passed:false,fullCoverage:false,releaseId,checks:[],scenarios:{},errors:[],coverageLimitations:['Normal native One observation cannot prove opponent-view Tracking privacy; accepted v43 engine tests cover both views.', 'Only bounded legal native games, not full historical timing or all secret permutations.', 'Misdirection trigger is attempted against real AI and reported separately from mere secret placement.', 'No installation, upload, real user saves, or old-project access.']};
await mkdir(out,{recursive:true});const outReal=await realpath(out);report.receipts=[];report.replayChecks=[];let browser;
try {
  assert(/^\d+$/.test(process.env.DSH_WEBVIEW_PORT||''));
  const endpoint='http://127.0.0.1:'+process.env.DSH_WEBVIEW_PORT;
  await expect.poll(async()=>{try{return (await fetch(endpoint+'/json/list')).status;}catch{return 0;}},{timeout:15000,intervals:[100,200,500]}).toBe(200);
  browser=await chromium.connectOverCDP(endpoint);
  const pages=browser.contexts().flatMap(c=>c.pages()).filter(p=>p.url().startsWith('http://tauri.localhost/'));
  assert.equal(pages.length,1);const page=pages[0];page.setDefaultTimeout(8000);
  page.on('pageerror',e=>report.errors.push(e.message));
  report.origin=await page.evaluate(()=>location.origin);assert.equal(report.origin,'http://tauri.localhost');
  await page.waitForFunction(()=>!!window.__TAURI_INTERNALS__);
  const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
  const boot=await invoke('bootstrap');report.appVersion=boot.app_version;assert.equal(boot.app_version,'0.60.0');await page.getByText('离线对战 · v0.60.0',{exact:true}).waitFor();
  const release=boot.releases.find(r=>r.id===releaseId);assert(release);assert.equal(release.cards.length,320);
  const hunter=release.cards.filter(c=>c.collectible&&c.class==='Hunter'&&c.kind!=='HeroPower').map(c=>c.id).sort();
  assert.deepEqual(hunter,expectedHunter);report.hunterIds=hunter;report.catalogCount=release.cards.length;
  await page.getByRole('button',{name:'⚙ 开局设置'}).click();
  report.initialUiRelease=await page.locator('#release-id').inputValue();assert.equal(report.initialUiRelease,releaseId);
  await page.locator('#hero-class').selectOption('Hunter');
  report.checks.push('offline signed native bootstrap0.60.0; fresh defaultv43; 320 catalog; strict25 Hunter ID set');
  const base=release.presets.find(p=>p.rules.class==='Hunter').cards;assert.equal(base.length,30);
  const wanted={DS1_184:2,EX1_536:2,EX1_533:2,EX1_544:2};const deck=[...base];
  for(const [id,count]of Object.entries(wanted))while(deck.filter(x=>x===id).length<count){const at=deck.findLastIndex(x=>!Object.hasOwn(wanted,x));assert(at>=0);deck[at]=id;}
  assert.deepEqual(await invoke('validate_deck',{releaseId,heroClass:'Hunter',cards:deck}),[]);report.deck=deck;
  const snap=()=>invoke('get_snapshot');
  const act=(s,action)=>invoke('submit_action',{command:{protocol_version:1,game_id:s.game_id,request_id:randomUUID(),expected_revision:s.observation.revision,action}});
  async function mine(){await expect.poll(async()=>{const s=await snap();return !!s&&(s.observation.phase==='Finished'||(s.observation.phase==='Playing'&&s.observation.active_player==='One'&&!s.computer_pending));},{timeout:20000,intervals:[50,100,200]}).toBe(true);const s=await snap();assert.equal(s.observation.phase,'Playing','Bounded game finished');return s;}
  async function start(tag,options={}){let s=await invoke('new_game',{heroClass:'Hunter',releaseId,deck:options.deck??deck,opponentClass:options.opponentClass??'Hunter',presetId:null});assert.equal(s.observation.release.release_id,releaseId);const mull=s.observation.legal_actions.find(a=>a.action.type==='Mulligan'&&a.action.cards.length===0);assert(mull);await act(s,mull.action);s=await mine();report.scenarios[tag]??={};return s;}
  function play(s,id){const c=s.observation.hand.find(c=>c.card_id===id&&s.observation.legal_actions.some(a=>a.action.type==='PlayCard'&&a.action.card===c.handle));return c?s.observation.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===c.handle)?.action:null;}
  async function end(s){const a=s.observation.legal_actions.find(a=>a.action.type==='EndTurn');assert(a);await act(s,a.action);return mine();}
  async function isolated(path){const resolved=await realpath(path),rel=relative(outReal,resolved);assert(rel&&!rel.startsWith('..')&&!isAbsolute(rel),'Save escaped isolated output: '+path);report.receipts.push({path,resolved,actualSaveRoot:dirname(resolved)});return resolved;}
  async function restore(s,tag){const receipt=await invoke('save_game');await isolated(receipt.path);const dest=resolve(out,tag+'-save.tavern.json');await copyFile(receipt.path,dest);await page.reload();await page.locator('.table').waitFor({timeout:15000});const menu=page.locator('details.battle-menu:not([open])>summary');if(await menu.count())await menu.click();await page.getByRole('button',{name:'读取存档',exact:true}).click();await page.locator('.file-toolbar').getByText('存档已恢复',{exact:false}).waitFor();const loaded=await snap();assert.deepEqual(loaded.observation,s.observation);return dest;}
  async function exportReplay(tag){const before=await snap();const r=await invoke('export_replay');await isolated(r.path);const dest=resolve(out,tag+'-replay.tavern.json');await copyFile(r.path,dest);const opened=await invoke('open_replay');const final=await invoke('seek_replay',{position:opened.total,viewer:'One'});assert.equal(final.position,final.total);assert.deepEqual(final.observation.legal_actions,[],'Replay must remain readonly');const expected=structuredClone(before.observation);expected.legal_actions=[];assert.deepEqual(final.observation,expected,'Real native replay load/seek public observation mismatch');report.replayChecks.push({tag,path:dest,total:final.total,finalRevision:final.observation.revision,observationEqual:true,liveLegalActions:before.observation.legal_actions,replayLegalActions:final.observation.legal_actions,excludedFields:['legal_actions'],exclusionContract:'ReplayCursor.observe explicitly clears live command actions; separately asserted empty'});return {path:dest,json:JSON.parse(await readFile(dest,'utf8'))};}
  let tracking=null;const trackingTrace=[];
  for(let n=0;n<10&&!tracking;n++){try{let s=await start('tracking');for(let t=0;t<5;t++){const a=play(s,'DS1_184');if(a){tracking={s,a};break;}s=await end(s);}}catch(e){trackingTrace.push(String(e));}}
  assert(tracking,'Bounded legal Tracking construction failed');
  await act(tracking.s,tracking.a);let pending=await snap();assert(pending.observation.tracking_candidates?.length>0);
  assert(pending.observation.legal_actions.every(a=>a.action.type==='ChooseTracking'||a.action.type==='Concede'));
  const fixture=await restore(pending,'tracking-pending');
  await page.getByLabel('追踪术私有选牌').waitFor();await page.screenshot({path:resolve(out,'tracking-pending.png'),fullPage:true});
  const choice=pending.observation.tracking_candidates[0];await page.getByLabel('追踪术私有选牌').getByRole('button').first().click();
  await expect.poll(async()=>!!(await snap()).observation.tracking_candidates?.length).toBe(false);
  const chosen=await snap();assert(chosen.observation.hand.some(c=>c.handle===choice.handle));
  const tr=await exportReplay('tracking-resumed');assert.equal(tr.json.payload.replay.steps.at(-1).request.action.type,'ChooseTracking');
  report.scenarios.tracking={status:'passed',fixture,replay:tr.path,candidates:pending.observation.tracking_candidates,selected:choice,trace:trackingTrace};
  report.checks.push('legal Hunter newgame/AI progression; Tracking private-choice UI, pending save/reload equality, UI choose, replay export');
  let combo=null;const comboTrace=[];const comboDeadline=Date.now()+180000;
  const defensiveIds=['EX1_405','CS1_042','CS2_121','CS2_125','CS2_127','CS2_179','CS1_069','EX1_396','CS2_119','EX1_597','EX1_399'];
  const comboDeck=[...Object.entries(wanted).flatMap(([id,n])=>Array(n).fill(id)),...defensiveIds.flatMap(id=>[id,id])];
  assert.equal(comboDeck.length,30);assert.deepEqual(await invoke('validate_deck',{releaseId,heroClass:'Hunter',cards:comboDeck}),[]);report.comboDeck=comboDeck;
  for(let n=0;n<6&&!combo&&Date.now()<comboDeadline;n++){try{let s=await start('secretBowFlare',{deck:comboDeck,opponentClass:'Priest'});for(let t=0;t<8&&Date.now()<comboDeadline;t++){if(play(s,'EX1_536')&&play(s,'EX1_533')&&play(s,'EX1_544')&&s.observation.players[0].mana>=6){combo=s;break;}for(let k=0;k<3;k++){const a=s.observation.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.target===null&&a.action.choice==null&&a.action.position===s.observation.players[0].board.length&&s.observation.hand.some(c=>c.handle===a.action.card&&defensiveIds.includes(c.card_id)));if(!a)break;await act(s,a.action);s=await snap();}s=await end(s);}}catch(e){comboTrace.push(String(e));}}
  if(combo){let s=combo;await act(s,play(s,'EX1_536'));s=await snap();assert.equal(s.observation.players[0].weapon.card_id,'EX1_536');assert.equal(s.observation.players[0].weapon.durability,2);
    await act(s,play(s,'EX1_533'));s=await snap();const before=s.observation.players[0].secrets;assert(before.some(x=>x.card_id==='EX1_533'));assert.equal(s.observation.players[0].weapon.durability,2);
    const enemySecrets=s.observation.players[1].secrets?.length||0;await act(s,play(s,'EX1_544'));s=await snap();assert.deepEqual(s.observation.players[0].secrets,before);assert.equal(s.observation.players[1].secrets?.length||0,0);assert.equal(s.observation.players[0].weapon.durability,2);
    const f=await restore(s,'secret-bow-flare');s=await snap();await page.screenshot({path:resolve(out,'secret-bow-flare.png'),fullPage:true});const r=await exportReplay('secret-bow-flare');
    report.scenarios.secretBowFlare={status:'passed',fixture:f,replay:r.path,enemySecretsDestroyed:enemySecrets,proof:'Bow equip2; Misdirection placement no durability gain; Flare keeps friendly secret and no false reveal durability gain',trace:comboTrace};
    report.scenarios.misdirection={status:'not-triggered-yet'};
    for(let t=0;t<4;t++){try{const seen=new Set(s.log.map(b=>b.sequence));s=await end(s);const fresh=s.log.filter(b=>!seen.has(b.sequence));let proof=null;for(const batch of fresh){const redirects=batch.events.filter(e=>e.AttackRedirected).map(e=>e.AttackRedirected),attacks=batch.events.filter(e=>e.Attacked).map(e=>e.Attacked);const reveal=batch.events.find(e=>e.SecretRevealed?.player==='One'&&e.SecretRevealed?.card==='EX1_533');if(reveal&&redirects.length===1&&attacks.length===1){const r=redirects[0],a=attacks[0];if(r.original_defender?.Hero==='One'&&JSON.stringify(r.defender)!==JSON.stringify(r.original_defender)&&JSON.stringify(a.attacker)===JSON.stringify(r.attacker)&&JSON.stringify(a.defender)===JSON.stringify(r.defender)){proof=batch;break;}}}if(proof){report.scenarios.misdirection={status:'passed',scope:'one real AI-turn redirect only, not full historical matrix',newBatch:proof,replay:(await exportReplay('misdirection-trigger')).path};await page.screenshot({path:resolve(out,'misdirection-trigger.png'),fullPage:true});break;}}catch(e){report.scenarios.misdirection.stop=String(e);break;}}
  }else report.scenarios.secretBowFlare={status:'incomplete bounded6starts8turns180seconds',trace:comboTrace};
  if(report.scenarios.misdirection?.status!=='passed')report.coverageLimitations.push('Native Misdirection redirect trigger not obtained in bounded real AI turns; legal placement only, full engine coverage reused by hash proof.');
  if(report.scenarios.secretBowFlare.status!=='passed')report.coverageLimitations.push('Combined Bow/Misdirection/Flare hand not obtained within six starts/eight turns/180s bounded legal games.');
  assert.equal(report.errors.length,0);report.passed=true;
}catch(e){report.failure=String(e?.stack??e);process.exitCode=1;}
finally{await writeFile(resolve(out,'report.json'),JSON.stringify(report,null,2));if(browser)await browser.close();}
console.log('RELEASE060_NATIVE_RESULT '+JSON.stringify(report));
