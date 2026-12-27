// One debug program, isolated project storage, real clicks in two legal scenarios.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes('--installed');
const prepared=resolve('.tools/qa-dev-brawl-charge-data');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-051-user-data-before.json'),'utf8')).data:prepared;
const prefix=installed?'desktop-051':'dev';
let browser;
for(let i=0;i<20;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===19)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);
 const boot=await assertTarget(page);if(!boot.releases.some(r=>r.id==='tgt-9786-charge-spell-v1'))throw Error('Wrong debug build');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<120;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
 let state;
 async function play(id,target){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const legal=old.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&isDeepStrictEqual(a.action.target,target??null));if(!legal)throw Error(`Illegal ${id}`);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();if(target)await (target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();if(legal.action.position!==null&&(await invoke('get_snapshot')).observation.revision===old.revision)await page.locator(`.insert[data-position="${legal.action.position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));if(state.observation.players[0].mana!==old.players[0].mana-card.cost)throw Error('Payment mismatch');}
 async function attack(attacker,defender){const old=state.observation;await page.locator(`.minion[data-handle="${attacker}"]`).click();await(defender.Hero?page.locator(`.hero[data-player="${defender.Hero}"]`):page.locator(`.minion[data-handle="${defender.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 async function exportAndCheck(name){const after=state.observation;await page.screenshot({path:resolve(`artifacts/${prefix}-${name}.png`),fullPage:true});await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');const restored=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(restored.observation,after))throw Error('Save/load drift');state=restored;const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation failed');const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-${name}-replay.json`),bytes);await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');await click('返回牌桌');if(!isDeepStrictEqual((await invoke('get_snapshot')).observation,after))throw Error('Live state changed');return {name,before:undefined,after:after.revision,checksum:JSON.parse(bytes).checksum,project_storage:receipt.path};}


 await expect(page.locator('#release-id option[value="tgt-9786-charge-spell-v1"]')).toHaveText('9786 · 冲锋法术');
 await expect(page.locator('#release-id option[value="tgt-9786-brawl-v1"]')).toHaveText('9786 · 绝命乱斗');
 const previous=await invoke('get_snapshot');await copyFile(resolve(prepared,'brawl-charge.tavern.json'),resolve(data,'quicksave.tavern.json'));await click('读取存档');state=await stable(s=>s.game_id!==previous?.game_id&&s.observation.release.release_id==='tgt-9786-charge-spell-v1');
 await page.locator('#release-id').selectOption('tgt-9786-charge-spell-v1');await page.locator('#hero-class').selectOption('Warrior');await page.getByRole('button',{name:/^(编辑开局牌组|自定义牌组)$/}).click();const modal=page.getByRole('dialog',{name:'编辑开局牌组'});
 for(const [id,name,text] of [['EX1_407','绝命乱斗','随机保留一个随从'],['CS2_103','冲锋','+2攻击力和冲锋']]){await modal.getByRole('textbox',{name:'搜索卡牌'}).fill(name);await expect(modal.locator(`[data-card-id="${id}"] p`)).toContainText(text);}
 await page.keyboard.press('Escape');await modal.waitFor({state:'hidden'});
 const before=state.observation;const original=before.players.flatMap(p=>p.board).map(m=>m.handle);if(original.length!==4)throw Error('Wrong Brawl board');
 await play('EX1_407');const survivors=state.observation.players.flatMap(p=>p.board);if(survivors.length!==1||!original.includes(survivors[0].handle)||state.observation.players.some((p,i)=>p.health!==before.players[i].health))throw Error('Brawl survivor mismatch');
 const old=state.observation.players[0].board.map(m=>m.handle);await play('CS2_231');let wisp=state.observation.players[0].board.find(m=>!old.includes(m.handle));if(!wisp||wisp.can_attack||!wisp.summoning_sick)throw Error('Fresh Wisp was ready');
 await play('CS2_103',{Minion:wisp.handle});wisp=state.observation.players[0].board.find(m=>m.handle===wisp.handle);if(wisp.attack!==3||!wisp.granted_charge||!wisp.can_attack||wisp.summoning_sick)throw Error('Charge grant mismatch');await expect(page.locator(`.minion[data-handle="${wisp.handle}"]`)).toContainText('冲锋');
 const health=state.observation.players[1].health;await attack(wisp.handle,{Hero:'Two'});if(state.observation.players[1].health!==health-3||state.observation.players[0].board.find(m=>m.handle===wisp.handle).can_attack)throw Error('Immediate hero attack/count failed');
 const replay=await exportAndCheck('brawl-charge');if((await page.locator('body').textContent()).includes('undefined')||errors.length)throw Error('UI errors '+errors.join('/'));
 const report={app_version:boot.app_version,build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'milestone-validation':'unreleased',catalogs:boot.releases.length,replay,checks:['historical two card texts','four bodies random survivor','new Wisp initially summoning sick','Charge public grant and 3 attack','immediate hero attack three without extra attack','grant persisted through save/load and replay',installed?'shared user slots backed up by runner':'isolated project storage'],errors};await writeFile(resolve('artifacts/dev-brawl-charge-qa.json'),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
