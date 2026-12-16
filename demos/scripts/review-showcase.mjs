import {chromium} from '@playwright/test';
import {readFile,writeFile} from 'node:fs/promises';
import {gunzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
import path from 'node:path';
const root=path.resolve(import.meta.dirname,'..'),d=JSON.parse(await readFile(root+'/public/showcase.json','utf8'));
for(const p of d.parts){const m=JSON.parse(gunzipSync(await readFile(root+'/public/meshes/'+p.meshFile)));assert.equal(m.triangles.length,p.triangles);assert.equal(m.normals.length,p.triangles);}
const b=await chromium.launch({args:['--use-angle=metal']}),page=await b.newPage({viewport:{width:1920,height:1080}}),errors=[];page.on('pageerror',e=>errors.push(e.message));await page.goto('http://127.0.0.1:58317');
for(let i=0;i<d.parts.length;i++){await page.locator('#hero-part').selectOption(String(i));await page.locator('#hero-stage[data-ready=true]').waitFor();await page.waitForTimeout(3200);await page.screenshot({path:root+'/artifacts/showcase-'+d.parts[i].id+'.png'});console.log(d.parts[i].id);assert.ok((await page.locator('#show-stats').textContent()).includes(pad(d.parts[i].faces)));}
function pad(n){return n.toLocaleString('en-US');}
await page.setViewportSize({width:390,height:844});await page.locator('#hero-part').selectOption('0');await page.locator('#hero-stage[data-ready=true]').waitFor();assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:root+'/artifacts/showcase-mobile.png',fullPage:true});await b.close();assert.deepEqual(errors,[]);await writeFile(root+'/artifacts/showcase-verification.json',JSON.stringify({models:d.parts.length,meshCounts:true,desktop:[1920,1080],mobile:[390,844],errors},null,2));
