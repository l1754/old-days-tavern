// Requires prepare_brm's accepted-action checkpoint in the backed-up QA save slot.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {writeFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium}=require('@playwright/test');
const browser=await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'));
  await assertTarget(page);
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
  const snap=()=>invoke('get_snapshot');const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for(let i=0;i<100;i++) {
      const s=await snap();
      if(s&&!s.computer_pending&&predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('State did not stabilize');
  }
  async function play(id,target=null) {
    const before=await snap(),v=before.observation;
    const card=v.hand.find(c=>c.card_id===id);
    const choice=v.legal_actions.find(({action:a})=>a.type==='PlayCard'&&a.card===card?.handle&&isDeepStrictEqual(a.target,target))?.action;
    if(!choice)throw Error(`Missing legal ${id}`);
    await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
    if(target)await ('Hero'in target?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();
    if(choice.position!==null&&(await snap()).observation.revision===v.revision)await page.locator(`.insert[data-position="${choice.position}"]`).click();
    const after=await stable(s=>BigInt(s.observation.revision)>BigInt(v.revision));
    if(after.observation.players[0].mana!==v.players[0].mana-card.cost)throw Error('Displayed cost and charged mana differ');
    return after;
  }
  await click('读取存档');await page.locator('.file-toolbar').getByText('存档已恢复',{exact:false}).waitFor();
  const before=await stable(s=>s.observation.release.release_id==='brm-8416-slice-v1');
  const v=before.observation;
  if(v.active_player!=='One'||v.minions_died_this_turn!==0||v.players[0].mana!==10)throw Error('Wrong BRM checkpoint');
  const lethal=v.players[1].board.filter(m=>!m.divine_shield&&m.health<=4+v.players[0].spell_damage);
  if(lethal.length<4)throw Error('Not enough public deaths for the combo');
  for(const [id,printed]of[['BRM_025',6],['BRM_003',5]])if(v.hand.find(c=>c.card_id===id)?.cost!==printed)throw Error('Initial printed cost differs');
  let after=await play('CS2_032');
  const killed=v.players[1].board.filter(m=>!after.observation.players[1].board.some(n=>n.handle===m.handle));
  if(!isDeepStrictEqual(killed,lethal)||after.observation.minions_died_this_turn!==lethal.length)throw Error('Batch death count differs');
  for(const [id,printed]of[['BRM_025',6],['BRM_003',5]]) {
    for(const c of after.observation.hand.filter(c=>c.card_id===id)) {
      const expected=Math.max(0,printed-lethal.length);
      if(c.cost!==expected)throw Error('Public discounted cost differs');
      const badge=page.locator(`.hand-card[data-handle="${c.handle}"] .cost.reduced-cost`);
      if(await badge.textContent()!==String(expected))throw Error('Discounted cost badge differs');
    }
  }
  if(!await page.locator('.death-count').textContent().then(t=>t.includes(String(lethal.length))))throw Error('Public death count missing');
  await page.screenshot({path:resolve('artifacts/desktop-brm-discount.png'),fullPage:true});
  after=await play('BRM_025');
  if(!after.observation.players[0].board.some(m=>m.card_id==='BRM_025'&&m.attack===6&&m.health===4))throw Error('Discounted Drake body differs');
  const enemy=after.observation.players[1],beforeDamage=enemy.health+enemy.armor;
  const damage=4+after.observation.players[0].spell_damage;
  after=await play('BRM_003',{Hero:'Two'});
  const enemyAfter=after.observation.players[1];
  if(beforeDamage-enemyAfter.health-enemyAfter.armor!==damage||after.observation.minions_died_this_turn!==lethal.length)throw Error('Breath damage or counter differs');
  await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');
  const restored=await stable(s=>s.game_id!==after.game_id);
  if(!isDeepStrictEqual(restored.observation,after.observation)||!isDeepStrictEqual(restored.log,after.log))throw Error('Positive counter restore drift');
  await invoke('export_replay');await click('观看回放');await page.getByRole('dialog',{name:'全信息单机回放'}).waitFor();
  const frame=await invoke('seek_replay',{position:Number(after.observation.revision),viewer:'One'});
  if(!isDeepStrictEqual(frame.observation,{...after.observation,legal_actions:[]}))throw Error('Discount replay drift');
  await click('返回牌桌');
  if(errors.length)throw Error(errors.join('\n'));
  const report={release:v.release.release_id,deaths:lethal.length,revision:after.observation.revision,checks:['printed costs before deaths','batch count','discounted badge and legal actions','paid mana agrees','discounted Drake and Breath combo','positive counter save/load observations and logs','full replay endpoint'],errors};
  await writeFile(resolve('artifacts/desktop-brm-qa.json'),JSON.stringify(report,null,2));
  console.log('Native BRM dynamic cost QA passed:',JSON.stringify(report));
}finally{await browser.close();}
