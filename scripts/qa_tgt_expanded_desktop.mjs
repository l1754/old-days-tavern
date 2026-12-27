// Requires prepare_tgt_expanded's accepted-action checkpoint in the backed-up QA slot.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {writeFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium}=require('@playwright/test');
const browser=await chromium.connectOverCDP('http://127.0.0.1:9223');
try{
  const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'));await assertTarget(page);
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
  const snap=()=>invoke('get_snapshot');const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  const unit=h=>page.locator(`.minion[data-handle="${h}"]`);
  async function stable(predicate){for(let i=0;i<100;i++){const s=await snap();if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
  async function play(id){
    const before=await snap(),v=before.observation;const card=v.hand.find(c=>c.card_id===id);
    const choice=v.legal_actions.find(({action:a})=>a.type==='PlayCard'&&a.card===card?.handle&&a.target===null)?.action;
    if(!choice)throw Error(`Missing legal ${id}`);
    await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
    if((await snap()).observation.revision===v.revision)await page.locator(`.insert[data-position="${choice.position}"]`).click();
    const after=await stable(s=>BigInt(s.observation.revision)>BigInt(v.revision));
    if(after.observation.players[0].mana!==v.players[0].mana-card.cost)throw Error('Paid mana differs from public cost');
    return after;
  }
  await click('读取存档');await page.locator('.file-toolbar').getByText('存档已恢复',{exact:false}).waitFor();
  const before=await stable(s=>s.observation.release.release_id==='tgt-9786-expanded-v1');const v=before.observation;
  const protectedTaunt=v.players[1].board.find(m=>m.card_id==='GVG_091'&&m.taunt&&m.elusive);
  const ready=v.players[0].board.find(m=>m.can_attack);const fireball=v.hand.find(c=>c.card_id==='CS2_029');
  const eligible=v.players[1].board.filter(m=>m.attack<=2);
  if(!protectedTaunt||!ready||!fireball||eligible.length!==1||v.players[0].mana!==10||v.minions_died_this_turn!==0)throw Error('Wrong Nullifier checkpoint');
  const attacks=v.legal_actions.filter(({action:a})=>a.type==='Attack');
  if(!attacks.length||attacks.some(({action:a})=>a.defender.Minion!==protectedTaunt.handle))throw Error('Taunt not enforced');
  for(const {action:a}of v.legal_actions)if((a.type==='UseHeroPower'||a.type==='PlayCard'&&a.card===fireball.handle)&&a.target?.Minion===protectedTaunt.handle)throw Error('Protected magic target generated');
  await unit(ready.handle).click();
  await unit(protectedTaunt.handle).and(page.locator('.targetable')).waitFor();
  if(await page.locator('.hero-row.enemy .hero-plate.targetable').count())throw Error('Hero bypassed Taunt');
  await page.keyboard.press('Escape');
  for(const selector of ['.power',`.hand-card[data-handle="${fireball.handle}"]`]){
    await page.locator(selector).click();
    if(await unit(protectedTaunt.handle).and(page.locator('.targetable')).count())throw Error('Protected magic target highlighted');
    if(!await page.locator('.hero-plate.targetable').count())throw Error('Unprotected magic targets missing');
    await page.keyboard.press('Escape');
  }
  await page.screenshot({path:resolve('artifacts/desktop-tgt-nullifier.png'),fullPage:true});
  let after=await play('NEW1_041');
  if(after.observation.players[1].board.some(m=>m.handle===protectedTaunt.handle)||after.observation.minions_died_this_turn!==1)throw Error('Kodo failed to destroy protected Taunt');
  const batch=after.log.at(-1);
  if(!batch.events.some(e=>e.Died?.card==='GVG_091')||batch.events.some(e=>e.Damaged||e.ShieldLost))throw Error('Destruction confused with damage');
  const drake=after.observation.hand.find(c=>c.card_id==='BRM_025');
  if(drake?.cost!==5)throw Error('Follow-up discount missing');
  if(await page.locator(`.hand-card[data-handle="${drake.handle}"] .cost.reduced-cost`).textContent()!=='5')throw Error('Discount badge missing');
  after=await play('BRM_025');
  if(after.observation.players[0].mana!==0)throw Error('Kodo/Drake combo mana differs');
  const revision=after.observation.revision;
  if(!after.observation.legal_actions.some(({action:a})=>a.type==='Attack'&&a.attacker.Minion===ready.handle&&a.defender.Hero==='Two'))throw Error('Destroyed Taunt still blocked hero attack');
  await unit(ready.handle).click();await page.locator('.hero[data-player="Two"]').click();
  after=await stable(s=>BigInt(s.observation.revision)>BigInt(revision));
  await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');
  const restored=await stable(s=>s.game_id!==after.game_id);
  if(!isDeepStrictEqual(restored.observation,after.observation)||!isDeepStrictEqual(restored.log,after.log))throw Error('Expanded TGT restore drift');
  await invoke('export_replay');await click('观看回放');await page.getByRole('dialog',{name:'全信息单机回放'}).waitFor();
  const frame=await invoke('seek_replay',{position:Number(after.observation.revision),viewer:'One'});
  if(!isDeepStrictEqual(frame.observation,{...after.observation,legal_actions:[]}))throw Error('Expanded TGT replay drift');
  await click('返回牌桌');if(errors.length)throw Error(errors.join('\n'));
  const report={release:v.release.release_id,revision:after.observation.revision,checks:['protected Taunt forces attacks','magic target and highlight exclusion','random destroy ignores protection','discounted follow-up Drake','hero attack unblocked','save/load observations and logs','full replay endpoint'],errors};
  await writeFile(resolve('artifacts/desktop-tgt-expanded-qa.json'),JSON.stringify(report,null,2));console.log('Native expanded TGT integration QA passed:',JSON.stringify(report));
}finally{await browser.close();}
