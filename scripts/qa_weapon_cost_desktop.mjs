import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const fixtureData=resolve('.tools/qa-dev-weapon-cost-data');
const installed=process.argv.includes('--installed');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-054-user-data-before.json'),'utf8')).data:fixtureData;
let browser;
for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'))??browser.contexts()[0].pages()[0]??await browser.contexts()[0].waitForEvent('page');
 await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 if(!boot.releases.some(r=>r.id==='tgt-9786-dread-corsair-v1'))throw Error('Missing new profile');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<100;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State timeout');}
 await copyFile(resolve(fixtureData,'weapon-cost.tavern.json'),resolve(data,'quicksave.tavern.json'));
 const beforeLoad=await invoke('get_snapshot');await click('读取存档');let state=await stable(s=>s.game_id!==beforeLoad?.game_id&&s.observation.players[0].board.length===0);
 let card=state.observation.hand.find(c=>c.card_id==='NEW1_022');if(!card||card.cost!==1)throw Error('Initial discount not one');
 await expect(page.locator(`.hand-card[data-handle="${card.handle}"] .cost`)).toHaveText('1');await expect(page.locator(`.hand-card[data-handle="${card.handle}"] .cost`)).toHaveClass(/reduced-cost/);
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-weapon-cost-discounted.png':'artifacts/dev-weapon-cost-discounted.png'),fullPage:true});
 const old=state.observation;await page.locator('.hero[data-player="One"]').click();await page.locator('.hero[data-player="Two"]').click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));card=state.observation.hand.find(c=>c.card_id==='NEW1_022');
 if(state.observation.players[0].weapon!==null||card.cost!==4||state.observation.players[0].mana!==4)throw Error('Weapon break repricing');
 await expect(page.locator(`.hand-card[data-handle="${card.handle}"] .cost`)).toHaveText('4');await expect(page.locator(`.hand-card[data-handle="${card.handle}"] .cost`)).not.toHaveClass(/reduced-cost/);
 await expect(page.locator(`.hand-card[data-handle="${card.handle}"]`)).toContainText('你的武器每有1点攻击力，费用减1');
 const beforePlay=state.observation;await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();await page.locator('.insert[data-position="0"]').click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(beforePlay.revision));
 if(state.observation.players[0].mana!==0||state.observation.players[0].board.length!==1||!state.observation.players[0].board[0].taunt||state.observation.players[0].board[0].card_id!=='NEW1_022')throw Error('Payment or taunt mismatch');
 const after=state.observation;
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-weapon-cost.png':'artifacts/dev-weapon-cost.png'),fullPage:true});
 await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');state=await stable(s=>s.game_id!==state.game_id);
 if(!isDeepStrictEqual(state.observation,after))throw Error('Save/load mismatch');
 const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation');
 const bytes=await readFile(receipt.path);await writeFile(resolve(installed?'artifacts/desktop-054-weapon-cost-replay.json':'artifacts/dev-weapon-cost-replay.json'),bytes);
 await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});
 if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');
 if(errors.length||(await page.locator('body').textContent()).includes('undefined'))throw Error('UI errors');
 await writeFile(resolve(installed?'artifacts/desktop-054-weapon-cost-qa.json':'artifacts/dev-weapon-cost-qa.json'),JSON.stringify({build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'candidate':'unreleased',catalogs:boot.releases.length,steps:after.revision,checksum:JSON.parse(bytes).checksum,checks:['discounted hand shows one and reduced styling','weapon last durability break reprices hand to four','actual payment uses four and taunt body appears','save load and actual replay equality',(installed?'backed-up installed storage; runner verifies four-slot restoration':'isolated project storage')],errors},null,2));
}finally{await browser.close();}
