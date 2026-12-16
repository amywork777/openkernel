import {chromium} from '@playwright/test';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import path from 'node:path';
const root=path.resolve(import.meta.dirname,'..');
const data=JSON.parse(await readFile(path.join(root,'public/data.json'),'utf8'));
assert.equal(data.parts.length,8);assert.equal(data.suites.reduce((a,s)=>a+s.n,0),197);assert.equal(data.suites.reduce((a,s)=>a+s.calibrated,0),182);
for(const p of data.parts){const m=JSON.parse(await readFile(path.join(root,`public/meshes/${p.id}.json`),'utf8'));assert.equal(m.triangles.length,p.triangles[0]);assert.equal(m.normals.length,m.triangles.length);for(const t of m.triangles)for(const i of t)assert.ok(i>=0&&i<m.points.length);}
const url=process.env.DEMO_URL||'http://127.0.0.1:5173';
await mkdir(path.join(root,'artifacts'),{recursive:true});
const browser=await chromium.launch({headless:true,args:['--enable-webgl','--use-gl=angle','--use-angle=swiftshader']});
const context=await browser.newContext({viewport:{width:1440,height:1000},recordVideo:{dir:path.join(root,'artifacts'),size:{width:1440,height:1000}}});
const page=await context.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));
await page.goto(url);await page.locator('#viewer canvas').waitFor();await page.waitForTimeout(1500);
await page.screenshot({path:path.join(root,'artifacts/gallery.png')});
for(const i of [1,2,3,4,5,6,7]){await page.locator(`[data-part="${i}"]`).click();await page.locator('#viewer canvas').waitFor();await page.waitForTimeout(700);}
await page.getByRole('button',{name:'Wireframe',exact:true}).click();assert.equal(await page.getByRole('button',{name:'Wireframe',exact:true}).getAttribute('aria-pressed'),'true');await page.waitForTimeout(700);await page.getByRole('button',{name:'Wireframe',exact:true}).click();
await page.locator('nav a[href="#parity"]').click();await page.locator('.suite-row').first().waitFor();assert.equal(await page.locator('.suite-row').count(),9);await page.waitForTimeout(1800);await page.screenshot({path:path.join(root,'artifacts/parity.png')});await page.getByRole('button',{name:'Strict',exact:true}).click();await page.waitForTimeout(800);await page.getByRole('button',{name:'Calibrated',exact:true}).click();await page.locator('#native-record').selectOption('9');await page.locator('.native').scrollIntoViewIfNeeded();await page.waitForTimeout(1400);
await page.locator('nav a[href="#race"]').click();await page.evaluate(()=>scrollTo(0,0));await page.waitForTimeout(4000);await page.screenshot({path:path.join(root,'artifacts/race.png')});await page.getByRole('button',{name:'Mesh',exact:true}).click();await page.waitForTimeout(4000);
const video=page.video();await context.close();await video.saveAs(path.join(root,'artifacts/openkernel-demo.webm'));
const mobile=await browser.newContext({viewport:{width:390,height:844},isMobile:true,deviceScaleFactor:1});const mp=await mobile.newPage();
for(const route of ['gallery','parity','race']){await mp.goto(`${url}/#${route}`);await mp.locator('h1').waitFor();if(route==='gallery')await mp.locator('canvas').waitFor();assert.ok(await mp.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),`${route} overflows mobile`);await mp.screenshot({path:path.join(root,`artifacts/mobile-${route}.png`),fullPage:true});}
await mobile.close();await browser.close();assert.deepEqual(errors,[]);await writeFile(path.join(root,'artifacts/verification.json'),JSON.stringify({checkedAt:new Date().toISOString(),parts:8,nativeRecords:data.native.length,suites:9,mobileWidth:390,browserErrors:errors,video:'openkernel-demo.webm'},null,2)+'\n');console.log('Verified source totals, mesh counts, all routes, controls, mobile layout; recorded artifacts/openkernel-demo.webm');
