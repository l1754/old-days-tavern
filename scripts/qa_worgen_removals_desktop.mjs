// One debug executable for conditional Windfury and two destroy battlecries.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes("--installed");const prepared=resolve('.tools/qa-dev-worgen-removals-data');const data=installed?JSON.parse(await readFile(resolve(".tools/qa-052-user-data-before.json"),"utf8")).data:prepared;const prefix=installed?'desktop-052':'dev';
let browser;
for(let i=0;i<20;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===19)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);
 const boot=await assertTarget(page);if(!boot.releases.some(r=>r.id==='tgt-9786-raging-worgen-v1'))throw Error('Wrong debug build');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<120;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
 let state;
 async function play(id,target){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const legal=old.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&isDeepStrictEqual(a.action.target,target??null));if(!legal)throw Error(`Illegal ${id}`);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();if(target)await (target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();if(legal.action.position!==null&&(await invoke('get_snapshot')).observation.revision===old.revision)await page.locator(`.insert[data-position="${legal.action.position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));if(state.observation.players[0].mana!==old.players[0].mana-card.cost)throw Error('Payment mismatch');}
 async function attack(attacker,defender){const old=state.observation;await page.locator(`.minion[data-handle="${attacker}"]`).click();await(defender.Hero?page.locator(`.hero[data-player="${defender.Hero}"]`):page.locator(`.minion[data-handle="${defender.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 async function exportAndCheck(name){const after=state.observation;await page.screenshot({path:resolve(`artifacts/${prefix}-${name}.png`),fullPage:true});await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');const restored=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(restored.observation,after))throw Error('Save/load drift');state=restored;const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage destination mismatch');const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-${name}-replay.json`),bytes);await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');await click('返回牌桌');if(!isDeepStrictEqual((await invoke('get_snapshot')).observation,after))throw Error('Live state changed');return {name,before:undefined,after:after.revision,checksum:JSON.parse(bytes).checksum,project_storage:receipt.path};}


 if(boot.releases.length!==101)throw Error('Expected101 catalogs');
 for(const release of boot.releases){const source=JSON.parse(await readFile(resolve('content/cards',release.id+'.json'),'utf8'));if(!isDeepStrictEqual(source,release.cards)){
   if(source.length!==release.cards.length||source.some(c=>!isDeepStrictEqual(c,release.cards.find(d=>d.id===c.id))))throw Error('Public definition drift '+release.id);
 }}
 async function load(name){const previous=await invoke('get_snapshot');await copyFile(resolve(prepared,name+'.tavern.json'),resolve(data,'quicksave.tavern.json'));await click('读取存档');state=await stable(s=>s.game_id!==previous?.game_id);}
 const replays=[];
 await load('worgen');await expect(page.locator('.hand-card').filter({hasText:'暴怒的狼人'}).first()).toContainText('激怒：+1 攻击力并具有风怒');
 await play('EX1_412');let worgen=state.observation.players[0].board.find(m=>m.card_id==='EX1_412');
 await play('CS2_103',{Minion:worgen.handle});await attack(worgen.handle,{Hero:'Two'});
 worgen=state.observation.players[0].board.find(m=>m.handle===worgen.handle);
 if(worgen.windfury||worgen.attacks_used!==1||worgen.can_attack)throw Error('Healthy Worgen used one attack');
 await play('EX1_607',{Minion:worgen.handle});worgen=state.observation.players[0].board.find(m=>m.handle===worgen.handle);
 if(!worgen.windfury||!worgen.can_attack||worgen.attack!==8||worgen.attacks_used!==1)throw Error('Conditional Windfury did not grant second attack');
 await expect(page.locator(`.minion[data-handle="${worgen.handle}"]`)).toContainText('已攻击 1/2');
 await page.screenshot({path:resolve(`artifacts/${prefix}-worgen-windfury.png`),fullPage:true});
 await attack(worgen.handle,{Hero:'Two'});if(state.observation.players[1].health!==17)throw Error('Two attacks damage mismatch');
 await play('CS2_117',{Minion:worgen.handle});worgen=state.observation.players[0].board.find(m=>m.handle===worgen.handle);
 if(worgen.windfury||worgen.can_attack||worgen.attacks_used!==2||worgen.health!==3||worgen.attack!==7)throw Error('Full heal reset attacks or retained Windfury');
 await expect(page.locator(`.minion[data-handle="${worgen.handle}"]`)).not.toContainText('风怒');replays.push(await exportAndCheck('worgen-full-heal'));
 await load('removals');let belcher=state.observation.players[1].board.find(m=>m.card_id==='FP1_012');
 await expect(page.locator('.hand-card').filter({hasText:'黑骑士'})).toContainText('敌方随从');
 await play('EX1_607',{Minion:belcher.handle});await play('EX1_607',{Minion:belcher.handle});belcher=state.observation.players[1].board.find(m=>m.handle===belcher.handle);if(belcher.attack!==7||belcher.health!==3)throw Error('Dynamic seven attack setup mismatch');
 await play('EX1_005',{Minion:belcher.handle});const slime=state.observation.players[1].board.find(m=>m.card_id==='FP1_012t');if(!slime||!slime.taunt||state.observation.players[1].board.length!==1)throw Error('Hunter deathrattle mismatch');
 const knight=state.observation.hand.find(c=>c.card_id==='EX1_002');if(!state.observation.legal_actions.filter(a=>a.action.type==='PlayCard'&&a.action.card===knight.handle).every(a=>isDeepStrictEqual(a.action.target,{Minion:slime.handle})))throw Error('Knight had a friendly/incorrect target');
 await play('EX1_002',{Minion:slime.handle});if(state.observation.players[1].board.length!==0)throw Error('Knight did not destroy Slime');replays.push(await exportAndCheck('removal-battlecries'));
 if((await page.locator('body').textContent()).includes('undefined')||errors.length)throw Error('UI errors '+errors.join('/'));
 const report={app_version:boot.app_version,build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'milestone-validation':'unreleased',catalogs:101,all_public_definitions_equal_source:true,replays,checks:['healthy used-one Worgen cannot attack','injury activates attack8/Windfury/second attack','full heal removes Windfury but retains two attacks','Hunter dynamic seven threshold/Belcher deathrattle','Knight enemy Taunt restriction/Slime destruction','save load and actual replay equality',installed?'shared user slots backed up by runner':'isolated project storage'],errors};await writeFile(resolve(`artifacts/${prefix}-worgen-removals-qa.json`),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
