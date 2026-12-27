// One debug program, isolated project storage, real clicks in two legal scenarios.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes('--installed');
const prepared=resolve('.tools/qa-dev-health-enchantments-data');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-051-user-data-before.json'),'utf8')).data:prepared;
const prefix=installed?'desktop-051':'dev';
let browser;
for(let i=0;i<20;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===19)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);
 const boot=await assertTarget(page);if(!boot.releases.some(r=>r.id==='tgt-9786-shattered-sun-v1'))throw Error('Wrong debug build');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<120;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
 let state;
 async function play(id,target){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const legal=old.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&isDeepStrictEqual(a.action.target,target??null));if(!legal)throw Error(`Illegal ${id}`);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();if(target)await (target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();if(legal.action.position!==null&&(await invoke('get_snapshot')).observation.revision===old.revision)await page.locator(`.insert[data-position="${legal.action.position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));if(state.observation.players[0].mana!==old.players[0].mana-card.cost)throw Error('Payment mismatch');}
 async function attack(attacker,defender){const old=state.observation;await page.locator(`.minion[data-handle="${attacker}"]`).click();await(defender.Hero?page.locator(`.hero[data-player="${defender.Hero}"]`):page.locator(`.minion[data-handle="${defender.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 async function exportAndCheck(name){const after=state.observation;await page.screenshot({path:resolve(`artifacts/${prefix}-${name}.png`),fullPage:true});await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');const restored=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(restored.observation,after))throw Error('Save/load drift');state=restored;const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation failed');const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-${name}-replay.json`),bytes);await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');await click('返回牌桌');if(!isDeepStrictEqual((await invoke('get_snapshot')).observation,after))throw Error('Live state changed');return {name,before:undefined,after:after.revision,checksum:JSON.parse(bytes).checksum,project_storage:receipt.path};}



 async function load(name){const prior=await invoke('get_snapshot');await copyFile(resolve(prepared,name+'.tavern.json'),resolve(data,'quicksave.tavern.json'));await click('读取存档');state=await stable(s=>s.game_id!==prior?.game_id&&s.observation.release.release_id==='tgt-9786-shattered-sun-v1');}
 function body(handle){return state.observation.players[0].board.find(m=>m.handle===handle);}
 function stats(handle,attack,health,max){const m=body(handle);if(!m||m.attack!==attack||m.health!==health||m.max_health!==max)throw Error('Health mismatch '+JSON.stringify(m));}
 await load('health-high');await page.locator('#release-id').selectOption('tgt-9786-shattered-sun-v1');await page.locator('#hero-class').selectOption('Warrior');await page.getByRole('button',{name:/^(编辑开局牌组|自定义牌组)$/}).click();const modal=page.getByRole('dialog',{name:'编辑开局牌组'});
 for(const [id,name,text]of[['CS2_104','狂暴','受伤的随从获得+3/+3'],['EX1_019','破碎残阳祭司','友方随从获得+1/+1']]){await modal.getByRole('textbox',{name:'搜索卡牌'}).fill(name);await expect(modal.locator(`[data-card-id="${id}"] p`)).toContainText(text);}
 await page.keyboard.press('Escape');await modal.waitFor({state:'hidden'});
 let handle=state.observation.players[0].board.find(m=>m.card_id==='CS2_182').handle;stats(handle,6,4,5);
 await play('CS2_104',{Minion:handle});stats(handle,9,7,8);await play('EX1_019',{Minion:handle});stats(handle,10,8,9);
 const buffed=await exportAndCheck('health-buffed');stats(handle,10,8,9);await play('CS2_203',{Minion:handle});stats(handle,4,5,5);if(!body(handle).silenced)throw Error('Silence absent');const high=await exportAndCheck('health-high-silence');
 await load('health-low');handle=state.observation.players[0].board.find(m=>m.card_id==='CS2_182').handle;stats(handle,10,2,9);await play('CS2_203',{Minion:handle});stats(handle,4,2,5);const low=await exportAndCheck('health-low-silence');
 if((await page.locator('body').textContent()).includes('undefined')||errors.length)throw Error('UI errors '+errors.join('/'));
 const report={app_version:boot.app_version,build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'milestone-validation':'unreleased',catalogs:boot.releases.length,buffed,high,low,checks:['both card texts','Rampage Yeti9 attack7/8','Cleric Yeti10 attack8/9','buffed maximum survives save/load/replay','silence high health clamps to5/5','silence low health stays2/5 alive','all saves and replays identical',installed?'shared user slots backed up by runner':'isolated project storage'],errors};await writeFile(resolve('artifacts/dev-health-enchantments-qa.json'),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
