import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { mkdir, writeFile, readFile, copyFile } from 'node:fs/promises';
import { randomUUID } from 'node:crypto';
import assert from 'node:assert/strict';
const root=resolve(import.meta.dirname,'..');
const out=resolve(root,process.env.TAVERN_QA_ARTIFACT_DIR??'.tools/artifacts/v31-choice');
const {chromium}=createRequire(resolve(root,'apps/desktop/package.json'))('@playwright/test');
const report={passed:false,origin:null,attempts:[],checks:[],errors:[]};
await mkdir(out,{recursive:true});
let browser;
try {
  browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.env.DSH_WEBVIEW_PORT);
  const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().startsWith('http://tauri.localhost/'));
  assert(page,'No offline native tauri.localhost page');
  report.origin=await page.evaluate(()=>location.origin);
  assert.equal(report.origin,'http://tauri.localhost');
  page.on('pageerror',e=>report.errors.push(e.message));
  const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
  const boot=await invoke('bootstrap');
  assert.equal(boot.app_version,process.env.TAVERN_QA_EXPECTED_VERSION??'0.58.0','Candidate native bootstrap version mismatch');
  report.appVersion=boot.app_version;
  const release=boot.releases.find(r=>r.id==='classic-4944-classes-v31');
  assert(release,'v31 native release missing');
  const preset=release.presets.find(p=>p.rules.class==='Druid');
  assert(preset?.cards?.length===30,'No Druid preset 30-card list');
  const deck=[...preset.cards.filter(id=>!['EX1_154','EX1_164'].includes(id)).slice(0,26),'EX1_154','EX1_154','EX1_164','EX1_164'];
  assert.equal(deck.length,30);
  const issues=await invoke('validate_deck',{releaseId:release.id,heroClass:'Druid',cards:deck});
  assert.deepEqual(issues,[],'Constructed deck must pass engine legality');
  report.deck=deck;report.checks.push('native v31 custom deck passes engine inspection');
  const snap=()=>invoke('get_snapshot');
  const act=async(s,action)=>invoke('submit_action',{command:{protocol_version:1,game_id:s.game_id,request_id:randomUUID(),expected_revision:s.observation.revision,action}});
  const waitTurn=async(max=20000)=>{const start=Date.now();let s;while(Date.now()-start<max){s=await snap();if(s?.observation.phase==='Playing'&&s.observation.active_player==='One'&&!s.computer_pending&&s.observation.legal_actions.some(a=>a.action.type==='EndTurn'))return s;await page.waitForTimeout(100);}throw Error('Timed out waiting for own legal turn: '+JSON.stringify({phase:s?.observation?.phase,active:s?.observation?.active_player,pending:s?.computer_pending,legal:s?.observation?.legal_actions?.map(a=>a.action.type)}));};
  let fixture;
  if(process.env.TAVERN_QA_FIXTURE_PATH){
    const input=resolve(process.env.TAVERN_QA_FIXTURE_PATH);
    const destination=resolve(process.env.WEBVIEW2_USER_DATA_FOLDER,'quicksave.tavern.json');
    await copyFile(input,destination);
    const s=await invoke('load_game',{backup:false});
    const card=s.observation.hand.find(c=>c.card_id==='EX1_154'&&s.observation.legal_actions.some(a=>a.action.type==='PlayCard'&&a.action.card===c.handle&&a.action.choice==='EX1_154a'));
    assert(card,'Native storage rejected fixture or did not restore legal Wrath action');
    fixture={s,card};report.fixtureInput=input;
    report.checks.push('independent native load validates external engine save fixture');
  }
  for(let n=1;n<=24&&!fixture;n++){
    let s=await invoke('new_game',{heroClass:'Druid',releaseId:release.id,deck,opponentClass:'Mage',presetId:null});
    const opening=s.observation.hand.map(c=>({id:c.card_id,handle:c.handle}));
    const mulligan=s.observation.legal_actions.filter(a=>a.action.type==='Mulligan');
    assert(mulligan.length,'Mulligan action absent');
    const keep=opening.filter(c=>c.id==='EX1_154');
    const cards=keep.length?[]:opening.map(c=>c.handle);
    const pick=mulligan.find(a=>JSON.stringify(a.action.cards)===JSON.stringify(cards));
    assert(pick,'Chosen mulligan is not engine legal');
    await act(s,pick.action);s=await waitTurn();
    const entry={attempt:n,opening:opening.map(c=>c.id),mulligan:cards.length,after:s.observation.hand.map(c=>c.card_id),turns:0};
    report.attempts.push(entry);
    if(!s.observation.hand.some(c=>c.card_id==='EX1_154'))continue;
    for(let t=0;t<4;t++){
      const card=s.observation.hand.find(c=>c.card_id==='EX1_154'&&s.observation.legal_actions.some(a=>a.action.type==='PlayCard'&&a.action.card===c.handle&&a.action.choice==='EX1_154a'));
      if(card){fixture={s,card};break;}
      const end=s.observation.legal_actions.find(a=>a.action.type==='EndTurn');
      assert(end,'Cannot advance without own legal EndTurn: '+JSON.stringify({phase:s.observation.phase,active:s.observation.active_player,pending:s.computer_pending,turn:s.observation.turn,legal:s.observation.legal_actions.map(a=>a.action.type)}));
      await act(s,end.action);
      s=await waitTurn();entry.turns++;
    }
  }
  assert(fixture,'No legal Wrath branch in 24 bounded opening attempts / 4 own turns');
  const before=fixture.s;
  report.fixture={card:fixture.card,revision:before.observation.revision,turn:before.observation.turn,branches:before.observation.legal_actions.filter(a=>a.action.type==='PlayCard'&&a.action.card===fixture.card.handle).map(a=>a.action),opponent:before.observation.players[1].class};
  const receipt=await invoke('save_game');
  assert(receipt.path.toLowerCase().includes(out.toLowerCase()),'Save path not inside isolated evidence directory: '+receipt.path);
  await copyFile(receipt.path,resolve(out,'branch-fixture.tavern.json'));
  const stored=JSON.parse(await readFile(receipt.path,'utf8'));
  assert.equal(stored.payload.kind,'Save');
  report.fixturePath=receipt.path;report.checks.push('engine generated checksum-validated replay saved in isolated directory');
  // Load through native UI to update React state; never mutate DOM or engine state.
  const menu=page.locator('details.battle-menu:not([open])>summary');if(await menu.count())await menu.click();
  await page.getByRole('button',{name:'读取存档',exact:true}).click();
  await page.locator('.file-toolbar').getByText('存档已恢复',{exact:false}).waitFor({timeout:15000});
  let current=await waitTurn();
  assert.deepEqual(current.observation,before.observation,'Loaded replay must reconstruct exact observation');
  const hand=page.locator('.hand-card[data-handle="'+fixture.card.handle+'"]');
  await hand.click();
  const choices=page.getByRole('group',{name:'抉择分支'});
  await choices.waitFor({timeout:5000});
  const labels=await choices.getByRole('button').allTextContents();
  assert.equal(labels.length,2);assert(labels.some(s=>s.includes('3点伤害'))&&labels.some(s=>s.includes('抽一张牌')),'Both archived branch descriptions must render');
  await page.screenshot({path:resolve(out,'choice-branches.png'),fullPage:true});
  report.labels=labels;report.checks.push('real WebView2 shows both archived Wrath branch labels');
  await page.locator('.app-shell').click({button:'right',position:{x:20,y:20}});
  await choices.waitFor({state:'detached',timeout:5000});
  assert.deepEqual((await snap()).observation,current.observation,'Right-click cancellation must leave game unchanged');
  report.checks.push('right-click cancels choice without submitting');
  await hand.click();await choices.getByRole('button',{name:/造成3点伤害/}).click();
  const legal=current.observation.legal_actions.filter(a=>a.action.type==='PlayCard'&&a.action.card===fixture.card.handle&&a.action.choice==='EX1_154a');
  assert(legal.length,'Selected branch was not engine legal');
  const target=legal.find(a=>a.action.target?.Minion!==undefined)?.action.target?.Minion;
  assert(target!==undefined,'Wrath requires engine legal minion target');
  await page.locator('.card-face.minion[data-handle="'+target+'"]').click();
  await page.waitForFunction(async rev=>{const s=await window.__TAURI_INTERNALS__.invoke('get_snapshot');return s?.observation.revision!==rev;},current.observation.revision,{timeout:8000,polling:100});
  const after=await snap();
  const replayReceipt=await invoke('export_replay');
  const replay=JSON.parse(await readFile(replayReceipt.path,'utf8'));
  const last=replay.payload.replay.steps.at(-1);
  assert.equal(last.request.action.type,'PlayCard');assert.equal(last.request.action.choice,'EX1_154a');assert.equal(last.request.action.card,fixture.card.handle);
  assert.deepEqual(last.request.action.target,{Minion:target});
  assert(after.observation.revision!==before.observation.revision);
  report.submitted={action:last.request.action,revisionBefore:before.observation.revision,revisionAfter:after.observation.revision,handBefore:before.observation.hand.length,handAfter:after.observation.hand.length,replaySteps:replay.payload.replay.steps.length,replayPath:replayReceipt.path,digest:last.digest};
  await page.screenshot({path:resolve(out,'branch-submitted.png'),fullPage:true});
  report.checks.push('UI target click submits exact engine legal EX1_154a Action recorded in exported replay');
  assert.equal(report.errors.length,0,report.errors.join('; '));report.passed=true;
  console.log('V31_CHOICE_QA_PASS '+JSON.stringify({fixture:report.fixturePath,submitted:report.submitted,checks:report.checks}));
}catch(e){report.failure=String(e?.stack??e);console.error(report.failure);process.exitCode=1;}
finally{await writeFile(resolve(out,'report.json'),JSON.stringify(report,null,2));if(browser)await browser.close();}
