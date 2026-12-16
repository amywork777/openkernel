import {chromium} from '@playwright/test';
import {writeFile,readFile} from 'node:fs/promises';
import path from 'node:path';
const root=path.resolve(import.meta.dirname,'..'),out=path.join(root,'artifacts'),data=JSON.parse(await readFile(root+'/public/showcase.json','utf8'));
const browser=await chromium.launch({args:['--use-angle=metal']}),context=await browser.newContext({viewport:{width:1920,height:1080},recordVideo:{dir:out,size:{width:1920,height:1080}}}),page=await context.newPage(),start=Date.now(),chapters=[];
await page.goto('http://127.0.0.1:58317');
for(let i=0;i<data.parts.length;i++){chapters.push({seconds:(Date.now()-start)/1000,name:data.parts[i].id});console.log(data.parts[i].id);await page.locator('#hero-part').selectOption(String(i));await page.locator('#hero-stage[data-ready=true]').waitFor();await page.waitForTimeout(i===0?9000:6500);}
chapters.push({seconds:(Date.now()-start)/1000,name:'Actual limits and measurement protocol'});await page.locator('.showcase-evidence').evaluate(e=>e.scrollIntoView({behavior:'smooth',block:'center'}));await page.waitForTimeout(5000);await page.goto('http://127.0.0.1:58317/#parity');await page.waitForTimeout(5000);await page.goto('http://127.0.0.1:58317/#gallery');await page.locator('#hero-part').selectOption('0');await page.locator('#hero-stage[data-ready=true]').waitFor();await page.waitForTimeout(Math.max(4500,78000-(Date.now()-start)));
const elapsed=(Date.now()-start)/1000,video=page.video();await context.close();await video.saveAs(out+'/openkernel-demo.webm');await browser.close();await writeFile(out+'/walkthrough.json',JSON.stringify({recordedAt:new Date().toISOString(),width:1920,height:1080,approximateSeconds:elapsed,chapters},null,2));console.log('Recorded',elapsed,'seconds');
