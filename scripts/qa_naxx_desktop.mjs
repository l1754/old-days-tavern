// Requires prepare_naxx's accepted-action checkpoint in the backed-up QA save slot.
import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium}=require('@playwright/test');
const browser=await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'));
  await assertTarget(page);
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
  const snap=()=>invoke('get_snapshot');
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  const minion=h=>page.locator(`.minion[data-handle="${h}"]`);
  async function stable(predicate) {
    for(let i=0;i<100;i++) {
      const s=await snap();
      if(s&&!s.computer_pending&&predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
        return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('State did not stabilize');
  }
  async function play(id,target) {
    const before=await snap(),v=before.observation;
    const card=v.hand.find(c=>c.card_id===id);
    const choice=v.legal_actions.find(({action:a})=>a.type==='PlayCard'&&a.card===card?.handle&&isDeepStrictEqual(a.target,target))?.action;
    if(!choice)throw Error(`No legal ${id} choice`);
    await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
    if(target) {
      await minion(target.Minion).and(page.locator('.targetable')).waitFor();
      await minion(target.Minion).click();
    }
    if(choice.position!==null&&(await snap()).observation.revision===v.revision)await page.locator(`.insert[data-position="${choice.position}"]`).click();
    return stable(s=>BigInt(s.observation.revision)>BigInt(v.revision));
  }
  await click('读取存档');
  await page.locator('.file-toolbar').getByText('存档已恢复',{exact:false}).waitFor();
  const before=await stable(s=>s.observation.release.release_id==='naxx-6284-slice-v1');
  const v=before.observation;
  const own=v.players[0].board.find(m=>m.card_id==='NEW1_023'&&m.elusive);
  const enemy=v.players[1].board.find(m=>m.card_id==='FP1_008'&&m.elusive);
  const fireball=v.hand.find(c=>c.card_id==='CS2_029');
  if(!own||!enemy||!fireball||v.active_player!=='One')throw Error('Wrong protected checkpoint');
  for(const {action:a} of v.legal_actions) {
    if(a.type==='UseHeroPower'||a.type==='PlayCard'&&a.card===fireball.handle) {
      if(a.target&&[own.handle,enemy.handle].includes(a.target.Minion))throw Error('Protected magic target generated');
    }
  }
  for(const selector of ['.power',`.hand-card[data-handle="${fireball.handle}"]`]) {
    await page.locator(selector).click();
    if(await minion(own.handle).and(page.locator('.targetable')).count()||await minion(enemy.handle).and(page.locator('.targetable')).count())throw Error('Protected magic target highlighted');
    if(!await page.locator('.hero-plate.targetable').count())throw Error('Unprotected targets missing');
    await page.keyboard.press('Escape');
  }
  await page.screenshot({path:resolve('artifacts/desktop-naxx-protected.png'),fullPage:true});
  const target={Minion:enemy.handle};
  let after=await play('CS2_189',target);
  let knight=after.observation.players[1].board.find(m=>m.handle===enemy.handle);
  if(knight?.health!==enemy.health-1||!knight.elusive)throw Error('Battlecry should damage without removing protection');
  after=await play('CS2_203',target);
  knight=after.observation.players[1].board.find(m=>m.handle===enemy.handle);
  if(!knight?.silenced||knight.elusive||knight.health!==enemy.health-1)throw Error('Silence did not remove only the protection');
  if(!after.observation.legal_actions.some(({action:a})=>a.type==='UseHeroPower'&&isDeepStrictEqual(a.target,target)))throw Error('Power target not restored');
  await page.screenshot({path:resolve('artifacts/desktop-naxx-silenced.png'),fullPage:true});
  after=await play('CS2_029',target);
  if(after.observation.players[1].board.some(m=>m.handle===enemy.handle))throw Error('Silenced Knight survived Fireball');
  const attack=after.observation.legal_actions.find(({action:a})=>a.type==='Attack'&&a.attacker.Minion===own.handle&&a.defender.Hero==='Two')?.action;
  if(!attack)throw Error('Protected minion cannot make normal attack');
  const revision=after.observation.revision;
  await minion(own.handle).click();await page.locator('.hero[data-player="Two"]').click();
  after=await stable(s=>BigInt(s.observation.revision)>BigInt(revision));
  if(!after.observation.players[0].board.find(m=>m.handle===own.handle)?.elusive)throw Error('Attack removed persistent protection');
  await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();
  await click('读取存档');
  const restored=await stable(s=>s.game_id!==after.game_id);
  if(!isDeepStrictEqual(restored.observation,after.observation)||!isDeepStrictEqual(restored.log,after.log))throw Error('Protected state restore drift');
  await invoke('export_replay');await click('观看回放');
  await page.getByRole('dialog',{name:'全信息单机回放'}).waitFor();
  const frame=await invoke('seek_replay',{position:Number(after.observation.revision),viewer:'One'});
  if(!isDeepStrictEqual(frame.observation,{...after.observation,legal_actions:[]}))throw Error('Protection replay drift');
  await click('返回牌桌');
  if(errors.length)throw Error(errors.join('\n'));
  const report={release:v.release.release_id,revision:after.observation.revision,checks:['both-side spell/power exclusion','UI target protection','battlecry damage allowed','silence enables magic','spell kills silenced Knight','normal attack keeps protection','save/load observations and logs','full replay endpoint'],errors};
  await writeFile(resolve('artifacts/desktop-naxx-qa.json'),JSON.stringify(report,null,2));
  console.log('Native Naxx protection QA passed:',JSON.stringify(report));
} finally {await browser.close();}
