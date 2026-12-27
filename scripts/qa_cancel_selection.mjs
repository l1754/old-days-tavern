import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
import { resolve } from 'node:path';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const browser = await chromium.connectOverCDP('http://127.0.0.1:' + (process.env.DSH_WEBVIEW_PORT ?? '9224'));
let page;
try {
 const source = browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes(':1420'));
 const fixture = await source.evaluate(async()=>({boot:await window.__TAURI_INTERNALS__.invoke('bootstrap'),snapshot:await window.__TAURI_INTERNALS__.invoke('get_snapshot')}));
 const s=fixture.snapshot, o=s.observation;
 o.phase='Playing'; o.active_player='One'; s.computer_pending=false; s.timer.paused=false; s.timer.remaining_ms=75000;
 for (const p of o.players) { p.class='Mage'; p.mana=10; p.max_mana=10; p.board=[]; p.weapon=null; p.frozen=false; p.power_used=false; }
 o.players[0].hero_attack_bonus=1;
 o.hand=[{handle:9001,card_id:'CS2_024',name:'寒冰箭',cost:2},{handle:9002,card_id:'CS2_182',name:'冰风雪人',cost:4}];
 const actions=[...['One','Two'].flatMap(p=>[{type:'UseHeroPower',target:{Hero:p}},{type:'PlayCard',card:9001,target:{Hero:p},position:null}]),{type:'PlayCard',card:9002,target:null,position:0},{type:'Attack',attacker:{Hero:'One'},defender:{Hero:'Two'}}];
 o.legal_actions=actions.map((action,i)=>({action_id:i,action}));
 // Snapshot legal actions are supplied by the engine in the real app.
 s.legal_actions=o.legal_actions;
 page=await browser.contexts()[0].newPage();
 await page.addInitScript(f=>{window.__fixture=f;window.__submits=[];},fixture);
 await page.route('**/src/bridge.ts*',route=>route.fulfill({contentType:'application/javascript',body:'export const bridge = {bootstrap:async()=>window.__fixture.boot,snapshot:async()=>window.__fixture.snapshot,pollTimer:async()=>null,submit:async(c)=>{window.__submits.push(c);throw Error("Unexpected submission");}};'}));
 await page.goto('http://127.0.0.1:1420');
 await page.locator('.hero-row.mine .power:not(:disabled)').waitFor();
 for (const selector of ['.hero-row.enemy .hero','.hero-row.enemy .power','.hand-slot','.topbar']) {
   await page.locator('.hero-row.mine .power').click();
   assert.equal(await page.locator('.power.selected').count(),1);
   assert.equal(await page.locator('.hero-row.enemy .power.selected').count(),0);
   await page.locator(selector).first().dispatchEvent('contextmenu',{button:2,bubbles:true,cancelable:true});
   await page.waitForFunction(()=>!document.querySelector('.selected,.targetable,.placement'));
 }
 for(const selector of ['.hand-card[data-handle="9001"]','.hand-card[data-handle="9002"]','.hero-row.mine .hero']){
   await page.locator(selector).click();
   assert.ok(await page.locator('.selected').count());
   if(selector.includes('9001')) assert.equal(await page.locator('.power.selected').count(),0);
   await page.locator('.topbar').click({button:'right'});
   await page.waitForFunction(()=>!document.querySelector('.selected,.targetable'));
 }
 assert.equal(await page.evaluate(()=>window.__submits.length),0);
 for(const width of [1180,1680,2125]){
   await page.setViewportSize({width,height:900});
   assert.ok(await page.evaluate(()=>{const b=document.querySelector('.topbar');return b.scrollWidth<=b.clientWidth+1&&b.getBoundingClientRect().height<70;}));
 }
 await page.screenshot({path:resolve('artifacts/ui-refresh/header-cancel-verified.png')});
 console.log('PASS: own-only power highlight; spell, power, placement and attack cancellation; zero submissions; compact header at 3 sizes');
} finally {if(page) await page.close();await browser.close();}
