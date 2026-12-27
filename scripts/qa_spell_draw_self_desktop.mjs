// One debug executable for conditional Windfury and two destroy battlecries.
import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile,readdir} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));const {chromium,expect}=require('@playwright/test');
const installed=process.argv.includes('--installed');const version=JSON.parse(await readFile(resolve('apps/desktop/package.json'),'utf8')).version;const [major,minor]=version.split('.');const tag=major+minor.padStart(2,'0');const prepared=resolve('.tools/qa-dev-spell-draw-self-data');const data=installed?JSON.parse(await readFile(resolve(`.tools/qa-${tag}-user-data-before.json`),'utf8')).data:prepared;const prefix=installed?`desktop-${tag}`:'dev';const expectedCatalogs=(await readdir(resolve('content/releases'))).filter(n=>n.endsWith('.json')).length;
let browser;
for(let i=0;i<20;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===19)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);
 const boot=await assertTarget(page);if(!boot.releases.some(r=>r.id==='tgt-9786-blademaster-v1'))throw Error('Wrong debug build');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<120;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State did not stabilize');}
 let state;
 async function play(id,target){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const legal=old.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card.handle&&isDeepStrictEqual(a.action.target,target??null));if(!legal)throw Error(`Illegal ${id}`);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();if(target)await (target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();if(legal.action.position!==null&&(await invoke('get_snapshot')).observation.revision===old.revision)await page.locator(`.insert[data-position="${legal.action.position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));if(state.observation.players[0].mana!==old.players[0].mana-card.cost)throw Error('Payment mismatch');}
 async function attack(attacker,defender){const old=state.observation;await page.locator(`.minion[data-handle="${attacker}"]`).click();await(defender.Hero?page.locator(`.hero[data-player="${defender.Hero}"]`):page.locator(`.minion[data-handle="${defender.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 async function exportAndCheck(name){const after=state.observation;await page.screenshot({path:resolve(`artifacts/${prefix}-${name}.png`),fullPage:true});await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');const restored=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(restored.observation,after))throw Error('Save/load drift');state=restored;const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage destination mismatch');const bytes=await readFile(receipt.path);await writeFile(resolve(`artifacts/${prefix}-${name}-replay.json`),bytes);await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');await click('返回牌桌');if(!isDeepStrictEqual((await invoke('get_snapshot')).observation,after))throw Error('Live state changed');return {name,before:undefined,after:after.revision,checksum:JSON.parse(bytes).checksum,project_storage:receipt.path};}


 if(boot.releases.length!==expectedCatalogs)throw Error('Expected source catalog count');
 for(const release of boot.releases){const source=JSON.parse(await readFile(resolve('content/cards',release.id+'.json'),'utf8'));if(!isDeepStrictEqual(source,release.cards)){
   if(source.length!==release.cards.length||source.some(c=>!isDeepStrictEqual(c,release.cards.find(d=>d.id===c.id))))throw Error('Public definition drift '+release.id);
 }}
 async function load(name){const previous=await invoke('get_snapshot');await copyFile(resolve(prepared,name+'.tavern.json'),resolve(data,'quicksave.tavern.json'));await click('读取存档');state=await stable(s=>s.game_id!==previous?.game_id);}
 const replays=[];
 await load('spell-draw-self');
 const beforeDeck=state.observation.players[0].deck_count;const armor=state.observation.players[0].armor;
 await expect(page.locator('.hand-card').filter({hasText:'负伤剑圣'}).first()).toContainText('战吼：对自身造成 4 点伤害');
 await play('CS2_181');let body=state.observation.players[0].board.find(m=>m.card_id==='CS2_181');
 if(body.attack!==4||body.health!==3||state.observation.players[0].deck_count!==beforeDeck||state.observation.players[0].armor!==armor+1)throw Error('Self battlecry source/draw/Armor mismatch');
 await play('EX1_607',{Minion:body.handle});body=state.observation.players[0].board.find(m=>m.handle===body.handle);
 if(body.attack!==6||body.health!==2||state.observation.players[0].deck_count!==beforeDeck-1||state.observation.players[0].armor!==armor+2)throw Error('Spell cast draw mismatch');
 await play('DS1_055');body=state.observation.players[0].board.find(m=>m.handle===body.handle);
 if(body.attack!==6||body.health!==4||state.observation.players[0].deck_count!==beforeDeck-1)throw Error('Healing/draw mismatch');
 replays.push(await exportAndCheck('spell-draw-self-battlecry'));
 if((await page.locator('body').textContent()).includes('undefined')||errors.length)throw Error('UI errors '+errors.join('/'));
 const report={app_version:boot.app_version,build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'milestone-validation':'unreleased',catalogs:expectedCatalogs,all_public_definitions_equal_source:true,replays,checks:['source-bound self battlecry and Armorsmith','minion battlecry does not trigger Auctioneer','spell draw and second damage trigger','subsequent group healing','save load and actual replay equality','isolated project storage'],errors};await writeFile(resolve(`artifacts/${prefix}-spell-draw-self-qa.json`),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
