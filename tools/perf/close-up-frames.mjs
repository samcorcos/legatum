#!/usr/bin/env node
// What a finer pack for near views costs on the 3D map: the same build, save and camera with the pack and without it (its
// download is refused, so the lighter models stay). `docs/ops/loops/3d-units.md` asks for this on the Mac before such a pack merges.
//
//   node tools/perf/close-up-frames.mjs [--seconds 60] [--trials 3] [--pack town-ancient-close] [--hex 9,23] [--out FILE.json]
//        [--base DIR] [--open Munich]
//
// It needs a built game with the 3D map in app/dist (or --site DIR) and a graphics chip. On a Mac it opens a visible browser: leave
// that window in front and the machine alone. The size is 2880 x 1800. The city is Thun, the largest of its save; `--hex` takes
// others too, as 9,23/23,11. Every large town of that save has Walls: `--open` takes them from the towns it names. With `--base` the
// other side is that built game, say the main branch's, and not this one without the pack. For 1.25x, 2.4x, 4.8x and a sway from the
// first to the last, in milliseconds at p50, p95 and p99:
//   mapBetween   from one picture of the map to the next, and `over17` how many of them took more than 17.5
//   gpu          the graphics chip's own time for all passes of a picture (`timestamp-query`), but for the passes in `missed`
//   gpuSpan      from the start of the first of them to the end of the last. Apple's chips run passes side by side, so there it is less
// Then the strokes and triangles of a picture, shadows included.
import { readFileSync as read, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { cpus, loadavg } from 'node:os';
import { resolve } from 'node:path';
import { gunzipSync } from 'node:zlib';

const repo=resolve(import.meta.dirname,'../..'), app=repo+'/app';
const { chromium }=createRequire(app+'/package.json')('playwright');
const { startStaticServer }=await import(app+'/e2e-hosted/serve.mjs');
const { currentSave }=await import(app+'/src/test/currentSave.mjs');
const arg=(name,or)=>{const i=process.argv.indexOf('--'+name); return i<0?or:process.argv[i+1]};
const seconds=+arg('seconds',60), trials=+arg('trials',3), out=arg('out'), finer=arg('pack','town-ancient-close');
const save=arg('save','p892-fighter-t204-1432'), cities=arg('hex','9,23').split('/'), mac=process.platform==='darwin';
const server=await startStaticServer(0,resolve(arg('site',app+'/dist'))), base=arg('base')&&await startStaticServer(0,resolve(arg('base')));
const args=mac?['--enable-gpu','--use-angle=metal','--enable-unsafe-webgpu']:['--use-gl=angle','--use-angle=vulkan','--enable-features=Vulkan','--enable-unsafe-webgpu','--ignore-gpu-blocklist','--disable-software-rasterizer'];
// Without this the chip's times are rounded to 0.1 ms.
args.push('--enable-dawn-features=allow_unsafe_apis','--disable-dawn-features=timestamp_quantization');
const browser=await chromium.launch({headless:!mac,args});
// The game holds whole numbers too large for JavaScript (currentSave.mjs): they are passed on as they are written.
const unwalled=text=>{
  if(!arg('open')) return text;
  const own=JSON.parse(text), game=JSON.parse(own.game,(_,v,c)=>typeof v==='number'&&!Number.isSafeInteger(v)?JSON.rawJSON(c.source):v);
  for(const c of Object.values(game.cities)) if(arg('open').split('/').includes(c.name)) c.buildings=c.buildings.filter(b=>!/^(Walls|Castle|StarFort)$/.test(b));
  return JSON.stringify({...own,game:JSON.stringify(game)});
};
const rows=[], game=unwalled(currentSave(gunzipSync(read(`${app}/e2e/saves/${save}.current.legatum.gz`)).toString())), turn=JSON.parse(game).turn;
const probe=()=>{
  // Every pass writes its start and end, read back after the frame is sent.
  const P=GPUAdapter.prototype, ask=P.requestDevice;
  window.gpuMs=[]; window.gpuSpan=[]; window.calls=0; window.tris=0; window.watch=false; window.stamped=false; window.missed=0;
  P.requestDevice=async function(o={}){
    const can=this.features.has('timestamp-query'); window.stamped=can;
    const d=await ask.call(this,{...o,requiredFeatures:[...(o.requiredFeatures??[]),...(can?['timestamp-query']:[])]});
    if(!can) return d;
    const N=128, pool=[]; let now=null;
    const make=()=>({set:d.createQuerySet({type:'timestamp',count:N}),to:d.createBuffer({size:N*8,usage:GPUBufferUsage.QUERY_RESOLVE|GPUBufferUsage.COPY_SRC}),
      read:d.createBuffer({size:N*8,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST}),n:0});
    const take=()=>{if(!window.watch) return; now??=pool.pop()??make(); if(now.n+2>N){window.missed++; return} const at=now.n; now.n+=2; return {querySet:now.set,beginningOfPassWriteIndex:at,endOfPassWriteIndex:at+1}};
    window.stamp=take;
    const submit=GPUQueue.prototype.submit;
    window.closeFrame=()=>{
      const own=now; now=null; if(!own||!own.n) return;
      const e=d.createCommandEncoder(); e.resolveQuerySet(own.set,0,own.n,own.to,0); e.copyBufferToBuffer(own.to,0,own.read,0,own.n*8);
      submit.call(d.queue,[e.finish()]);
      own.read.mapAsync(GPUMapMode.READ,0,own.n*8).then(()=>{
        const t=new BigUint64Array(own.read.getMappedRange(0,own.n*8)); let ns=0, first=t[0], last=t[1];
        for(let k=0;k<own.n;k+=2) if(t[k+1]>t[k]){ns+=Number(t[k+1]-t[k]); if(t[k]<first) first=t[k]; if(t[k+1]>last) last=t[k+1]}
        own.read.unmap(); own.n=0; pool.push(own); window.gpuMs.push(ns/1e6); window.gpuSpan.push(Number(last-first)/1e6);
      },()=>{});
    };
    return d;
  };
  // The page asks for a device twice and gives the first one back, so only the newest is timed.
  for(const name of ['beginRenderPass','beginComputePass']){
    const E=GPUCommandEncoder.prototype, was=E[name];
    E[name]=function(desc={}){const t=desc.timestampWrites?undefined:window.stamp?.(); return was.call(this,t?{...desc,timestampWrites:t}:desc)};
  }
  for(const name of ['draw','drawIndexed']){
    const R=GPURenderPassEncoder.prototype, was=R[name];
    R[name]=function(n,many=1,...a){window.calls++; window.tris+=n*many/3; return was.call(this,n,many,...a)};
  }
};
async function open(arm){
  const from=arm==='light'&&base||server;
  const page=await browser.newPage({viewport:{width:1440,height:900},deviceScaleFactor:2,baseURL:from.url,bypassCSP:true,serviceWorkers:'block'});
  page.on('pageerror',e=>console.error('page',e.message));
  await page.route('**/*',r=>{const u=new URL(r.request().url()); return u.origin!==from.url||arm==='light'&&!base&&u.pathname.includes(finer)?r.abort():r.continue()});
  await page.addInitScript(probe);
  await page.addInitScript(game=>{
    localStorage.setItem('legatum.autosave.v1',game);
    localStorage.setItem('legatum.first-game-hints.v2',JSON.stringify({enabled:false,seen:[]}));
  },game);
  await page.goto('/?client=wasm');
  await page.getByRole('button',{name:/^Continue/}).click();
  await page.waitForFunction(turn=>document.querySelector('[data-testid="turn-number"]')?.textContent===String(turn)&&!document.querySelector('.loading-screen'),turn,{timeout:90000});
  await page.evaluate(()=>{window.legatum.setState({selection:null,report:null,reportOpen:false,anim:null,cues:null}); window.dispatchEvent(new CustomEvent('legatum-map-mode',{detail:'3d'}))});
  await page.waitForFunction(()=>document.querySelector('canvas.map-canvas')?.dataset.mapMode==='3d'&&window.legatumMap.camera.table&&!document.querySelector('.map-starting:not(.map-stopped)'),null,{timeout:90000});
  return page;
}
const run=(page,scene,seconds,hex)=>page.evaluate(async({scene,seconds,hex:[q,r]})=>{
  const m=window.legatumMap,c=m.camera,X=36*Math.sqrt(3)*(q+r/2),Y=54*r, raf=()=>new Promise(requestAnimationFrame);
  Object.assign(c.table,{lean:50,turn:0});
  const move=t=>{ // a slow sway over the city, or in and out of it
    const s=Math.sin(t*Math.PI/4);
    if(scene==='zoom') Object.assign(c,{x:X,y:Y,zoom:1.25*Math.pow(4.8/1.25,.5+.5*s)}); else Object.assign(c,{x:X+60/+scene*4*s,y:Y+30/+scene*4*Math.cos(t*Math.PI/4),zoom:+scene});
    m.redraw();
  };
  const go=async(for_,seen,drawn)=>{const t0=performance.now(); let last=t0, shown=0; while(last-t0<for_*1000){move((last-t0)/1000); const n=m.perf.frames; await raf(); window.closeFrame?.(); const now=performance.now(); seen?.push(now-last); if(m.perf.frames>n){if(shown) drawn?.push(now-shown); shown=now} last=now}};
  window.watch=true;
  await go(Math.min(10,seconds));
  window.closeFrame?.(); window.gpuMs=[]; window.gpuSpan=[]; window.missed=0; window.calls=0; window.tris=0; const f0=m.perf.frames, seen=[], drawn=[];
  await go(seconds,seen,drawn); window.watch=false;
  await new Promise(f=>setTimeout(f,300));
  const n=m.perf.frames-f0, at=(a,p)=>{a=[...a].sort((x,y)=>x-y); return +(a[Math.floor((a.length-1)*p)]??NaN).toFixed(2)}, ps=a=>[.5,.95,.99].map(p=>at(a,p));
  return {frames:n,rafs:seen.length,mapBetween:ps(drawn),over17:drawn.filter(s=>s>17.5).length,pageBetween:ps(seen),gpu:ps(window.gpuMs),gpuSpan:ps(window.gpuSpan),gpuFrames:window.gpuMs.length,missed:window.missed,stamped:window.stamped,calls:Math.round(window.calls/n),triangles:Math.round(window.tris/n),
    canvas:[document.querySelector('[data-map-surface="3d"]')?.width,document.querySelector('[data-map-surface="3d"]')?.height],dpr:devicePixelRatio,shown:document.visibilityState};
},{scene,seconds,hex});
try{
  for(let k=0;k<trials;k++) for(const arm of k%2?['fine','light']:['light','fine']){
    const page=await open(arm); await page.bringToFront();
    for(const city of cities) for(const scene of ['1.25','2.4','4.8','zoom']){
      const got={trial:k+1,arm,city,scene,load:+(loadavg()[0]/cpus().length).toFixed(2),...await run(page,scene,seconds,city.split(',').map(Number))};
      rows.push(got); console.log(JSON.stringify(got)); if(out) writeFileSync(out,JSON.stringify(rows,null,1));
    }
    await page.close();
  }
}finally{await browser.close(); await server.close(); await base?.close()}
