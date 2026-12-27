// One debug program for Thalnos, Commander and Alexstrasza; real UI actions.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes("--installed");
const prepared=resolve('.tools/qa-dev-alex-group-data');
const data=installed?JSON.parse(await readFile(resolve(".tools/qa-052-user-data-before.json"),"utf8")).data:prepared;
const prefix=installed?'desktop-052':'dev';
let browser;
for(let i=0;i<20;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===19)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);
 const boot=await assertTarget(page);if(!boot.releases.some(r=>r.id==='tgt-9786-alexstrasza-v1'))throw Error('Wrong debug build');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<120;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
 let state;
 async function play(id,target){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const legal=old.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&isDeepStrictEqual(a.action.target,target??null));if(!legal)throw Error(`Illegal ${id}`);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();if(target)await (target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();if(legal.action.position!==null&&(await invoke('get_snapshot')).observation.revision===old.revision)await page.locator(`.insert[data-position="${legal.action.position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));if(state.observation.players[0].mana!==old.players[0].mana-card.cost)throw Error('Payment mismatch');}
 async function attack(attacker,defender){const old=state.observation;await page.locator(`.minion[data-handle="${attacker}"]`).click();await(defender.Hero?page.locator(`.hero[data-player="${defender.Hero}"]`):page.locator(`.minion[data-handle="${defender.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 async function exportAndCheck(name){const after=state.observation;await page.screenshot({path:resolve(`artifacts/${prefix}-${name}.png`),fullPage:true});await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');const restored=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(restored.observation,after))throw Error('Save/load drift');state=restored;const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage destination mismatch');const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-${name}-replay.json`),bytes);await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');await click('返回牌桌');if(!isDeepStrictEqual((await invoke('get_snapshot')).observation,after))throw Error('Live state changed');return {name,before:undefined,after:after.revision,checksum:JSON.parse(bytes).checksum,project_storage:receipt.path};}


 await expect(page.locator('#release-id option[value="tgt-9786-alexstrasza-v1"]')).toHaveText('9786 · 阿莱克丝塔萨');
 const previous=await invoke('get_snapshot');
 await copyFile(resolve(prepared,'alex-group.tavern.json'),resolve(data,'quicksave.tavern.json'));
 await click('读取存档');state=await stable(s=>s.game_id!==previous?.game_id);
 const initial=state.observation.revision;
 await expect(page.locator('.hand-card').filter({hasText:'血法师萨尔诺斯'})).toContainText('法术伤害 +1');
 await expect(page.locator('.hand-card').filter({hasText:'血法师萨尔诺斯'})).toContainText('亡语：抽 1 张牌');
 await expect(page.locator('.hand-card').filter({hasText:'阿莱克丝塔萨'})).toContainText('使一个英雄的剩余生命值成为 15');
 await play('EX1_012');let thalnos=state.observation.players[0].board.find(m=>m.card_id==='EX1_012');
 if(thalnos.spell_damage!==1)throw Error('Thalnos public spell damage missing');
 await play('EX1_067');let commander=state.observation.players[0].board.find(m=>m.card_id==='EX1_067');const crusader=state.observation.players[1].board.find(m=>m.card_id==='EX1_020');
 if(!commander.can_attack||!commander.divine_shield)throw Error('Commander charge/shield missing');
 await attack(commander.handle,{Minion:crusader.handle});
 commander=state.observation.players[0].board.find(m=>m.handle===commander.handle);
 const defender=state.observation.players[1].board.find(m=>m.handle===crusader.handle);
 if(commander.divine_shield||defender.divine_shield||commander.health!==2||defender.health!==1)throw Error('Shield combat mismatch');
 const deckCount=state.observation.players[0].deck_count;const beforePower=state.observation.revision;
 await page.getByRole('button',{name:/火焰冲击/}).click();await page.locator(`.minion[data-handle="${thalnos.handle}"]`).click();
 state=await stable(s=>BigInt(s.observation.revision)>BigInt(beforePower));
 if(state.observation.players[0].board.some(m=>m.handle===thalnos.handle)||state.observation.players[0].deck_count!==deckCount-1||state.observation.players[0].board.some(m=>m.spell_damage>0))throw Error('Thalnos death draw or spell damage removal mismatch');
 const beforeTurn=state.observation.revision;await click('结束回合');
 state=await stable(s=>s.observation.active_player==='One'&&BigInt(s.observation.revision)>BigInt(beforeTurn)+1n);
 const beforeAlex=state.observation.players[1];await play('EX1_561',{Hero:'Two'});
 if(state.observation.players[1].health!==15||state.observation.players[1].armor!==beforeAlex.armor)throw Error('Alexstrasza health/armor mismatch');
 await expect(page.locator('.event-log')).toContainText('剩余生命值成为 15');
 const replay=await exportAndCheck('alex-group');
 if((await page.locator('body').textContent()).includes('undefined')||errors.length)throw Error('UI errors '+errors.join('/'));
 const report={app_version:boot.app_version,build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'milestone-validation':'unreleased',catalogs:boot.releases.length,initial_revision:initial,replay,checks:['Thalnos composite text/spell damage/death draw','Commander immediate attack and two shields','Alexstrasza hero target/health15/armor preserved/public event','save load and actual replay equality',installed?'shared user slots backed up by runner':'isolated project storage'],errors};
 await writeFile(resolve(`artifacts/${prefix}-alex-group-qa.json`),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
