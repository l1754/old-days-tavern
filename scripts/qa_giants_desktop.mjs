import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes('--installed');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-054-user-data-before.json'),'utf8')).data:resolve('.tools/qa-dev-giants-data');
const prefix=installed?'desktop-054-giants':'dev-giants';
let browser;
for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'))??browser.contexts()[0].pages()[0]??await browser.contexts()[0].waitForEvent('page');
 await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<100;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State timeout');}
 await copyFile(resolve('.tools/qa-dev-giants-data/giants.tavern.json'),resolve(data,'quicksave.tavern.json'));
 const prior=await invoke('get_snapshot');await click('读取存档');let state=await stable(s=>s.game_id!==prior?.game_id&&s.observation.players[0].health===18);
 let molten=state.observation.hand.find(c=>c.card_id==='EX1_620');let sea=state.observation.hand.find(c=>c.card_id==='EX1_586');
 if(molten.cost!==8||sea.cost!==9||state.observation.players[0].mana!==10)throw Error('Prepared giant costs');
 for(const c of [molten,sea])await expect(page.locator(`.hand-card[data-handle="${c.handle}"] .cost`)).toHaveText(String(c.cost));
 await expect(page.locator(`.hand-card[data-handle="${molten.handle}"]`)).toContainText('你的英雄每损失1点生命值，费用减1');
 const revision=state.observation.revision;
 await page.locator(`.hand-card[data-handle="${molten.handle}"]`).click();await page.locator('.insert[data-position="1"]').click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(revision));
 const body=state.observation.players[0].board.find(c=>c.card_id==='EX1_620');sea=state.observation.hand.find(c=>c.card_id==='EX1_586');
 if(body.attack!==8||body.health!==8||state.observation.players[0].mana!==2||sea.cost!==8)throw Error('Giant payment and battlefield repricing');
 await expect(page.locator(`.hand-card[data-handle="${sea.handle}"] .cost`)).toHaveText('8');
 const after=state.observation;
 await page.screenshot({path:resolve(`artifacts/${prefix}.png`),fullPage:true});
 await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');state=await stable(s=>s.game_id!==state.game_id);
 if(!isDeepStrictEqual(state.observation,after))throw Error('Save/load mismatch');
 const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==resolve(data))throw Error('Unexpected storage');
 const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-replay.json`),bytes);
 await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});
 if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');
 if(errors.length||(await page.locator('body').textContent()).includes('undefined'))throw Error('UI errors');
 await writeFile(resolve(`artifacts/${prefix}-qa.json`),JSON.stringify({build_kind:installed?'installed-release':'debug-test-executable',catalogs:boot.releases.length,steps:after.revision,checksum:JSON.parse(bytes).checksum,checks:['missing12 health quotes Molten8','one existing body quotes Sea9','actual payment8 creates8/8 and reprices Sea8','save load replay equality'],errors},null,2));
}finally{await browser.close();}
