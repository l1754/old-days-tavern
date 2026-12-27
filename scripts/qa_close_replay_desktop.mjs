// Return the native UI to the table between independent concentrated QA cases.
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium}=require('@playwright/test');
let browser;
for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const context=browser.contexts()[0];
 const page=context.pages().find(p=>p.url().includes('tauri.localhost'))??context.pages()[0]??await context.waitForEvent('page');
 await page.waitForURL(/tauri\.localhost/);
 await page.getByRole('heading',{name:'旧日酒馆',exact:true}).waitFor();
 const replay=page.getByRole('dialog',{name:'全信息单机回放',exact:true});
 if(await replay.isVisible()){await replay.getByRole('button',{name:'返回牌桌',exact:true}).click();await replay.waitFor({state:'hidden'});}
}finally{await browser.close();}
