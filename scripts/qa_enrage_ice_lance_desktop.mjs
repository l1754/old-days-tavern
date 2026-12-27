// One debug program, isolated project storage, real clicks in two legal scenarios.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes('--installed');
const prepared=resolve('.tools/qa-dev-enrage-ice-data');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-050-user-data-before.json'),'utf8')).data:prepared;
const prefix=installed?'desktop-050':'dev';
let browser;
for(let i=0;i<20;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===19)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);
 const boot=await assertTarget(page);if(!boot.releases.some(r=>r.id==='tgt-9786-ice-lance-v1'))throw Error('Wrong debug build');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<120;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
 let state;
 async function play(id,target){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const legal=old.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&isDeepStrictEqual(a.action.target,target??null));if(!legal)throw Error(`Illegal ${id}`);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();if(target)await (target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();if(legal.action.position!==null&&(await invoke('get_snapshot')).observation.revision===old.revision)await page.locator(`.insert[data-position="${legal.action.position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));if(state.observation.players[0].mana!==old.players[0].mana-card.cost)throw Error('Payment mismatch');}
 async function attack(attacker,defender){const old=state.observation;await page.locator(`.minion[data-handle="${attacker}"]`).click();await(defender.Hero?page.locator(`.hero[data-player="${defender.Hero}"]`):page.locator(`.minion[data-handle="${defender.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 async function exportAndCheck(name){const after=state.observation;await page.screenshot({path:resolve(`artifacts/${prefix}-${name}.png`),fullPage:true});await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');const restored=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(restored.observation,after))throw Error('Save/load drift');state=restored;const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation failed');const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-${name}-replay.json`),bytes);await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');await click('返回牌桌');if(!isDeepStrictEqual((await invoke('get_snapshot')).observation,after))throw Error('Live state changed');return {name,before:undefined,after:after.revision,checksum:JSON.parse(bytes).checksum,project_storage:receipt.path};}
 const prior=await invoke('get_snapshot');
 await copyFile(resolve(prepared,'warrior-enrage.tavern.json'),resolve(data,'quicksave.tavern.json'));await click('读取存档');state=await stable(s=>s.game_id!==prior?.game_id&&s.observation.release.release_id==='tgt-9786-ice-lance-v1'&&s.observation.players[0].class==='Warrior');
 await page.locator('#release-id').selectOption('tgt-9786-ice-lance-v1');await page.locator('#hero-class').selectOption('Warrior');await page.getByRole('button',{name:/^(编辑开局牌组|自定义牌组)$/}).click();let modal=page.getByRole('dialog',{name:'编辑开局牌组'});
 for(const [id,name,text] of [['EX1_414','格罗玛什','激怒：+6'],['EX1_393','阿曼尼','激怒：+3']]){await modal.getByRole('textbox',{name:'搜索卡牌'}).fill(name);await expect(modal.locator(`[data-card-id="${id}"] p`)).toContainText(text);}
 await page.keyboard.press('Escape');await modal.waitFor({state:'hidden'});
 const amani=state.observation.players[0].board.find(m=>m.card_id==='EX1_393');const wisp=state.observation.players[1].board.find(m=>m.card_id==='CS2_231');
 await play('EX1_414');let grom=state.observation.players[0].board.find(m=>m.card_id==='EX1_414');if(!grom.can_attack||grom.attack!==4)throw Error('Charge missing');
 await play('EX1_607',{Minion:grom.handle});grom=state.observation.players[0].board.find(m=>m.handle===grom.handle);if(grom.attack!==12||grom.health!==8)throw Error('Enrage plus permanent buff');
 await play('EX1_011',{Minion:grom.handle});grom=state.observation.players[0].board.find(m=>m.handle===grom.handle);if(grom.attack!==6||grom.health!==9)throw Error('Healing did not switch off enrage');
 const health=state.observation.players[1].health;await attack(grom.handle,{Hero:'Two'});if(state.observation.players[1].health!==health-6)throw Error('Charge attack failed');
 await attack(amani.handle,{Minion:wisp.handle});const wounded=state.observation.players[0].board.find(m=>m.handle===amani.handle);if(wounded.attack!==5||wounded.health!==2)throw Error('Amani retaliation/enrage mismatch');
 const warrior=await exportAndCheck('enrage');
 await copyFile(resolve(prepared,'mage-ice-lance.tavern.json'),resolve(data,'quicksave.tavern.json'));await click('读取存档');state=await stable(s=>s.observation.players[0].class==='Mage');
 await page.locator('#hero-class').selectOption('Mage');await page.getByRole('button',{name:/^(编辑开局牌组|自定义牌组)$/}).click();modal=page.getByRole('dialog',{name:'编辑开局牌组'});await modal.getByRole('textbox',{name:'搜索卡牌'}).fill('冰枪术');await expect(modal.locator('[data-card-id="CS2_031"] p')).toContainText('已经被冻结');await page.keyboard.press('Escape');await modal.waitFor({state:'hidden'});
 grom=state.observation.players[1].board.find(m=>m.card_id==='EX1_414');await play('CS2_031',{Minion:grom.handle});grom=state.observation.players[1].board.find(m=>m.handle===grom.handle);if(!grom.frozen||grom.health!==9||grom.attack!==4)throw Error('Freeze branch dealt damage');
 await play('CS2_031',{Minion:grom.handle});grom=state.observation.players[1].board.find(m=>m.handle===grom.handle);if(!grom.frozen||grom.health!==5||grom.attack!==10)throw Error('Damage branch/enrage mismatch');
 const mage=await exportAndCheck('ice-lance');if((await page.locator('body').textContent()).includes('undefined'))throw Error('Undefined text');if(errors.length)throw Error(errors.join(' / '));
 const report={app_version:boot.app_version,build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'milestone-validation':'unreleased',catalogs:boot.releases.length,warrior,mage,checks:['3 new card texts','Grommash played with Charge','12/8 wounded -> healed 6/9','actual charge attack six','Amani combat then 5/2','Ice Lance freeze only then four damage','frozen wounded Grommash 10/5','both saves reload and replay exactly','isolated project storage'],errors};await writeFile(resolve(`artifacts/${prefix}-enrage-ice-lance-qa.json`),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
