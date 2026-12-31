#!/usr/bin/env node
// What a finer pack for near views costs on the 3D map: the same build, save and camera with the pack and without it (its
// download is refused, so the lighter models stay). `docs/ops/loops/3d-units.md` asks for this on the Mac before such a pack merges.
//
//   node tools/perf/close-up-frames.mjs [--seconds 60] [--trials 3] [--pack town-ancient-close] [--hex 9,23] [--scenes first,pan,...]
//        [--out FILE.json] [--raw FOLDER] [--site DIR] [--base DIR] [--open Munich] [--window] [--flat-out]
//
// It needs a built game with the 3D map in app/dist (or --site DIR) and a graphics chip, and stops if the browser draws without one.
// It opens no window, so the cost of showing one is not in its numbers. `--window` opens one: ask whoever uses that computer first,
// then leave the window in front and the machine alone. The size is 2880 x 1800. With `--base` the other side is that built game, say the main
// branch's, and not this one without the pack. Every large town of the save has Walls: `--open` takes them from the towns it names.
//
// The scenes, in the order given:
//   first        a fresh page that pans over the Ancient towns at 2.4x at once, so the finer pack arrives while the player moves
//   first-zoom   a fresh page that zooms in and out over the town at once
//   pan          the same pan, dense: a sway over the busiest place of the save at 2.4x
//   1.25 2.4 4.8 the town of `--hex` (Thun, the largest of its save; others too, as 9,23/23,11) at that zoom
//   zoom         from 1.25x to 4.8x and back over that town
// All but the first two begin after ten seconds of the same movement; `before` is the longest picture of those. In milliseconds, at
// p50, p95 and p99:
//   mapBetween   from one picture of the map to the next; `worst` is the longest, `over17`, `over33` and `over50` how many took longer
//   gpuSpan      from the start of the first pass of a picture to the end of the last (`timestamp-query`): the limit is on this
//   gpu          all passes of a picture added up. Apple's chips run passes side by side, so there it is more than the span
//   each         every pass by its name, p50 and p95
// `gpuFrames` is how many pictures were timed, `badPasses` and `missed` how many passes were not. Then the draw calls and triangles of
// a picture, shadows included.
// With time to spare a chip slows down, and the less there is to draw the more, so at 60 pictures a second `gpuSpan` does not say what a
// pack costs. `--flat-out` lifts that limit: each picture starts once the last is done, and between them the chip works out one fixed
// sum. `gauge` is how long that took, so it shows the chip's speed, of which there are several. The last lines give, for each scene and
// side, the median trial's span with every picture brought to one speed. What the player sees, `mapBetween`, comes from a run without it. `--raw` keeps every picture: what it took, what the page sent to the chip in it, and its passes.
import { mkdirSync, readFileSync as read, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { cpus, loadavg } from 'node:os';
import { resolve } from 'node:path';
import { gunzipSync, gzipSync } from 'node:zlib';

const repo=resolve(import.meta.dirname,'../..'), app=repo+'/app';
const { chromium }=createRequire(app+'/package.json')('playwright');
const { startStaticServer }=await import(app+'/e2e-hosted/serve.mjs');
const { currentSave }=await import(app+'/src/test/currentSave.mjs');
const arg=(name,or)=>{const i=process.argv.indexOf('--'+name); return i<0?or:process.argv[i+1]};
const seconds=+arg('seconds',60), trials=+arg('trials',3), out=arg('out'), rawTo=arg('raw'), scenes=arg('scenes','first,first-zoom,pan,dense,1.25,2.4,4.8,zoom').split(','), finer=arg('pack','town-ancient-close');
const save=arg('save','p892-fighter-t204-1432'), cities=arg('hex','9,23').split('/'), mac=process.platform==='darwin';
const server=await startStaticServer(0,resolve(arg('site',app+'/dist'))), base=arg('base')&&await startStaticServer(0,resolve(arg('base')));
const args=mac?['--enable-gpu','--use-angle=metal','--enable-unsafe-webgpu']:['--use-gl=angle','--use-angle=vulkan','--enable-features=Vulkan','--enable-unsafe-webgpu','--ignore-gpu-blocklist','--disable-software-rasterizer'];
// Without this the chip's times are rounded to 0.1 ms.
args.push('--enable-dawn-features=allow_unsafe_apis','--disable-dawn-features=timestamp_quantization');
const flat=process.argv.includes('--flat-out'); if(flat) args.push('--disable-frame-rate-limit','--disable-gpu-vsync');
// The headless browser that Playwright takes by itself has no Metal.
const headless=!process.argv.includes('--window'), browser=await chromium.launch({headless,args,...(mac&&headless?{channel:'chromium'}:{})});
// The game holds whole numbers too large for JavaScript (currentSave.mjs): they are passed on as they are written.
const unwalled=text=>{
  if(!arg('open')) return text;
  const own=JSON.parse(text), game=JSON.parse(own.game,(_,v,c)=>typeof v==='number'&&!Number.isSafeInteger(v)?JSON.rawJSON(c.source):v);
  for(const c of Object.values(game.cities)) if(arg('open').split('/').includes(c.name)) c.buildings=c.buildings.filter(b=>!/^(Walls|Castle|StarFort)$/.test(b));
  return JSON.stringify({...own,game:JSON.stringify(game)});
};
const rows=[], even=[], game=unwalled(currentSave(gunzipSync(read(`${app}/e2e/saves/${save}.current.legatum.gz`)).toString())), turn=JSON.parse(game).turn;
const probe=flat=>{
  performance.setResourceTimingBufferSize(5000); window.sent=0; window.made=0; window.textures=0; window.script=0;
  const raf0=window.requestAnimationFrame.bind(window);
  // Flat out, the page may draw its next picture only once the last one is measured: until then what it asks for waits.
  let held=null; const call=f=>t=>{if(held) return void held.push(f); const a=performance.now(); try{f(t)}finally{window.script+=performance.now()-a}};
  window.requestAnimationFrame=f=>raf0(call(f));
  window.hold=()=>{held??=[]}; window.release=()=>{const all=held??[]; held=null; for(const f of all) raf0(call(f))};
  for(const [name,size] of [['writeBuffer',a=>a[4]??a[2].byteLength],['writeTexture',a=>a[1].byteLength??0]]){const Q=GPUQueue.prototype, was=Q[name]; Q[name]=function(...a){window.sent+=size(a); return was.apply(this,a)}}
  for(const name of ['createBuffer','createTexture']){const D=GPUDevice.prototype, was=D[name]; D[name]=function(o){name==='createBuffer'?window.made+=o.size:window.textures++; return was.call(this,o)}}
  // Every pass writes its start and end, read back after the frame is sent.
  const P=GPUAdapter.prototype, ask=P.requestDevice;
  window.gpuMs=[]; window.gpuSpan=[]; window.each={}; window.calls=0; window.tris=0; window.watch=false; window.stamped=false; window.missed=0;
  P.requestDevice=async function(o={}){
    const can=this.features.has('timestamp-query'); window.stamped=can; const i=this.info; window.adapter=[i.vendor,i.architecture,i.description,i.isFallbackAdapter?'software':''].filter(Boolean).join(' ');
    const d=await ask.call(this,{...o,requiredFeatures:[...(o.requiredFeatures??[]),...(can?['timestamp-query']:[])]});
    if(!can) return d;
    const N=128, pool=[]; let now=null;
    const make=()=>({set:d.createQuerySet({type:'timestamp',count:N}),to:d.createBuffer({size:N*8,usage:GPUBufferUsage.QUERY_RESOLVE|GPUBufferUsage.COPY_SRC}),
      read:d.createBuffer({size:N*8,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST}),n:0,names:[]});
    const take=name=>{if(!window.watch) return; now??=pool.pop()??make(); if(now.n+2>N){window.missed++; return} const at=now.n; now.n+=2; now.names[at/2]=name; return {querySet:now.set,beginningOfPassWriteIndex:at,endOfPassWriteIndex:at+1}};
    window.stamp=take;
    const submit=GPUQueue.prototype.submit;
    // One long sum in which every step needs the last, so that it takes as long as the chip's clock says.
    window.gauge=[];
    const store=d.createBuffer({size:256,usage:GPUBufferUsage.STORAGE}), sum=flat&&d.createComputePipeline({layout:'auto',compute:{module:d.createShaderModule({code:`
      @group(0) @binding(0) var<storage,read_write> o:array<u32>;
      @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) g:vec3u){var x=g.x+o[g.x]; for(var i=0u;i<40000u;i++){x=x*1664525u+1013904223u; x^=x>>13u;} o[g.x]=x;}`})}});
    const bind=flat&&d.createBindGroup({layout:sum.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:store}}]});
    const work=p=>{p.setPipeline(sum); p.setBindGroup(0,bind); p.dispatchWorkgroups(1); p.end()};
    const measure=async id=>{
      await d.queue.onSubmittedWorkDone();
      const own=pool.pop()??make(), e=d.createCommandEncoder(), p=e.beginComputePass({timestampWrites:{querySet:own.set,beginningOfPassWriteIndex:0,endOfPassWriteIndex:1}});
      work(p); e.resolveQuerySet(own.set,0,2,own.to,0); e.copyBufferToBuffer(own.to,0,own.read,0,16); submit.call(d.queue,[e.finish()]);
      await own.read.mapAsync(GPUMapMode.READ,0,16); const t=new BigUint64Array(own.read.getMappedRange(0,16)); window.gauge.push([id,Number(t[1]-t[0])/1e6]); own.read.unmap(); pool.push(own);
      // Something to do while the page prepares the next picture, or the chip would slow down in between.
      const more=d.createCommandEncoder(), was=window.watch; window.watch=false; for(let k=0;k<3;k++) work(more.beginComputePass()); window.watch=was; submit.call(d.queue,[more.finish()]);
    };
    window.closeFrame=(id)=>{
      const own=now; now=null; if(!own||!own.n) return;
      const e=d.createCommandEncoder(); e.resolveQuerySet(own.set,0,own.n,own.to,0); e.copyBufferToBuffer(own.to,0,own.read,0,own.n*8);
      submit.call(d.queue,[e.finish()]);
      own.read.mapAsync(GPUMapMode.READ,0,own.n*8).then(()=>{
        const t=new BigUint64Array(own.read.getMappedRange(0,own.n*8)); let ns=0, first=t[0], last=t[1], bad=0; const n=own.n;
        for(let k=0;k<own.n;k+=2) if(t[k+1]>t[k]){ns+=Number(t[k+1]-t[k]); if(t[k]<first) first=t[k]; if(t[k+1]>last) last=t[k+1]}
        for(let k=0;k<n;k+=2) if(!(t[k+1]>t[k])) bad++;
        const passes=[], took={}; for(let k=0;k<n;k++) passes.push(Number(t[k]-first)/1e3|0);
        for(let k=0;k<n;k+=2) if(t[k+1]>t[k]) took[own.names[k/2]]=(took[own.names[k/2]]??0)+Number(t[k+1]-t[k])/1e6;
        for(const [k,ms] of Object.entries(took)) (window.each[k]??=[]).push(ms);
        own.read.unmap(); own.n=0; pool.push(own); window.passLog?.push([id,+(ns/1e6).toFixed(3),+(Number(last-first)/1e6).toFixed(3),bad,passes]); window.gpuMs.push(ns/1e6); window.gpuSpan.push(Number(last-first)/1e6);
      },()=>{});
      if(flat){window.hold(); return measure(id).finally(window.release)}
    };
    return d;
  };
  // The page asks for a device twice and gives the first one back, so only the newest is timed.
  for(const name of ['beginRenderPass','beginComputePass']){
    const E=GPUCommandEncoder.prototype, was=E[name];
    E[name]=function(desc={}){const t=desc.timestampWrites?undefined:window.stamp?.(desc.label||(name==='beginRenderPass'?'draw':'compute')); return was.call(this,t?{...desc,timestampWrites:t}:desc)};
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
  await page.addInitScript(probe,flat);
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
const HEX=36*Math.sqrt(3), center=([q,r])=>[HEX*(q+r/2),54*r];
// What this seat sees of the save: its Ancient towns, a tour of them, and the busiest place.
const survey=page=>page.evaluate(({HEX})=>{
  const g=window.legatum.getState(), v=g.views[g.seat], xy=p=>{const [q,r]=Array.isArray(p)?p:[p.q,p.r]; return [HEX*(q+r/2),54*r]};
  const era=new Map(v.players.map(p=>[p.id,p.era])), towns=v.cities.map(c=>({name:c.name,era:era.get(c.owner),pop:c.population,at:xy(c.pos)})), units=v.units.map(u=>({at:xy(u.pos)}));
  const old=towns.filter(t=>t.era===1), d=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
  const tour=[]; let left=[...old].sort((a,b)=>b.pop-a.pop||(a.name<b.name?-1:1));
  if(left.length){tour.push(left.shift()); while(left.length){const at=tour.at(-1).at; left.sort((a,b)=>d(a.at,at)-d(b.at,at)); tour.push(left.shift())}}
  const inView=(a,c)=>Math.abs(a[0]-c[0])<300&&Math.abs(a[1]-c[1])<240;
  const busy=(t,list)=>list.filter(u=>inView(u.at,t.at)).length;
  const dense=[...towns].map(t=>({name:t.name,at:t.at,towns:busy(t,towns),ancient:busy(t,old),units:busy(t,units)})).sort((a,b)=>b.ancient*3+b.towns*2+b.units-a.ancient*3-a.towns*2-a.units);
  return {turn:v.turn,eras:Object.fromEntries(v.players.map(p=>[p.name??p.id,p.era])),cities:towns.length,towns:towns.map(({name,at})=>({name,at})),ancient:old.length,units:units.length,tour:tour.map(t=>[t.name,...t.at]),dense:dense.slice(0,5)};
},{HEX});
const run=(page,scene,seconds,hex,seen)=>page.evaluate(async({scene,seconds,home:[X,Y],tour})=>{
  const m=window.legatumMap,c=m.camera, raf=()=>new Promise(requestAnimationFrame);
  Object.assign(c.table,{lean:50,turn:0});
  const legs=tour.map((p,i)=>{const n=tour[(i+1)%tour.length]; return {p,n,long:Math.hypot(n[0]-p[0],n[1]-p[1])}}), round=legs.reduce((s,l)=>s+l.long,0);
  const move=t=>{
    const s=Math.sin(t*Math.PI/4);
    if(scene.endsWith('zoom')) Object.assign(c,{x:X,y:Y,zoom:1.25*Math.pow(4.8/1.25,.5+.5*s)});
    else if(+scene) Object.assign(c,{x:X+60/+scene*s,y:Y+30/+scene*Math.cos(t*Math.PI/4),zoom:+scene});
    else if(scene==='dense') Object.assign(c,{x:X+60/2.4*4*s,y:Y+30/2.4*4*Math.cos(t*Math.PI/4),zoom:2.4});
    else{let far=(t*300/2.4)%round; for(const l of legs){if(far>l.long){far-=l.long; continue} const k=far/l.long; Object.assign(c,{x:l.p[0]+(l.n[0]-l.p[0])*k,y:l.p[1]+(l.n[1]-l.p[1])*k,zoom:2.4}); break}}
    m.redraw();
  };
  const log=[], early=[]; let id=0, on=false;
  const go=async for_=>{const t0=performance.now(); let last=t0; while(last-t0<for_*1000){move((last-t0)/1000); const n=m.perf.frames, was=[window.script,window.sent,window.made,window.textures]; await raf(); await window.closeFrame?.(id); const now=performance.now(), drew=m.perf.frames>n;
    (on?log:early).push([id,+(now-t0).toFixed(3),+(now-last).toFixed(1),+drew,+c.zoom.toFixed(3),+(window.script-was[0]).toFixed(1),window.sent-was[1],window.made-was[2],window.textures-was[3]]); id++; last=now}};
  if(!scene.startsWith('first')){window.watch=true; await go(Math.min(10,seconds)); window.closeFrame?.(-1); window.watch=false}
  await new Promise(f=>setTimeout(f,200));
  window.watch=true; window.gauge=[]; window.gpuMs=[]; window.gpuSpan=[]; window.each={}; window.missed=0; window.calls=0; window.tris=0; window.passLog=[]; id=0; on=true;
  const f0=m.perf.frames, began=performance.now();
  await go(seconds); window.watch=false;
  await new Promise(f=>setTimeout(f,300));
  // The first picture counts from the start of the movement, and a last one that did not come counts until the end.
  const between=log=>{const all=[]; let shown=0; for(const [,t,,drew] of log) if(drew){all.push(t-shown); shown=t}
    const end=log.at(-1)[1]; if(end>shown) all.push(end-shown); return all}, drawn=between(log), over=ms=>drawn.filter(s=>s>ms).length;
  const n=m.perf.frames-f0, at=(a,p)=>{a=[...a].sort((x,y)=>x-y); return +(a[Math.floor((a.length-1)*p)]??NaN).toFixed(2)}, ps=a=>[.5,.95,.99].map(p=>at(a,p));
  const slow=new Set(log.filter(r=>r[2]>12).flatMap(r=>[r[0]-1,r[0],r[0]+1])), passes=window.passLog.map(p=>p[0]%10&&!slow.has(p[0])?p.slice(0,4):p);
  const fetched=performance.getEntriesByType('resource').filter(e=>e.name.includes('-close/')&&e.startTime>=began).map(e=>[e.name.split('/').slice(-2).join('/').split('?')[0],+(e.startTime-began).toFixed(0),+(e.responseEnd-began).toFixed(0)]);
  return {row:{frames:n,rafs:log.length,mapBetween:ps(drawn),worst:+Math.max(...drawn).toFixed(1),over17:over(17.5),over33:over(33),over50:over(50),before:early.length?+Math.max(...between(early)).toFixed(1):null,pageBetween:ps(log.map(r=>r[2])),gpu:ps(window.gpuMs),gpuSpan:ps(window.gpuSpan),...(window.gauge.length?{gauge:[.05,.5,.95].map(p=>at(window.gauge.map(g=>g[1]),p))}:{}),each:Object.fromEntries(Object.entries(window.each).map(([k,a])=>[k,ps(a).slice(0,2)])),gpuFrames:window.gpuMs.length,badPasses:window.passLog.reduce((s,p)=>s+p[3],0),missed:window.missed,stamped:window.stamped,script:ps(log.map(r=>r[5])),calls:Math.round(window.calls/n),triangles:Math.round(window.tris/n),fetched,
    canvas:[document.querySelector('[data-map-surface="3d"]')?.width,document.querySelector('[data-map-surface="3d"]')?.height],dpr:devicePixelRatio,adapter:window.adapter,shown:document.visibilityState},
    raw:{picture:['id','ms since start','ms since last','drew','zoom','script ms','bytes written','buffer bytes made','textures made'],pictures:log,chip:['id','sum ms','span ms','passes without a time','start and end of each pass, microseconds since the first'],passes,gauge:window.gauge}};
},{scene,seconds,home:hex,tour:seen.tour.map(t=>t.slice(1))});
if(rawTo) mkdirSync(rawTo,{recursive:true});
try{
  for(let k=0;k<trials;k++) for(const arm of k%2?['fine','light']:['light','fine']){
    let page, seen;
    for(const scene of scenes) for(const hex of +scene||scene.endsWith('zoom')?cities:cities.slice(0,1)){
      if(!page||scene.startsWith('first')){await page?.close(); page=await open(arm); await page.bringToFront(); seen=await survey(page)}
      const own=center(hex.split(',').map(Number)), home=scene==='dense'?seen.dense[0].at:own, {row,raw}=await run(page,scene,seconds,home,seen);
      const place=scene==='dense'?seen.dense[0]:scene==='pan'||scene==='first'?seen.tour.map(t=>t[0]):seen.towns.find(t=>Math.hypot(t.at[0]-own[0],t.at[1]-own[1])<1)?.name??hex;
      if(mac?!/apple/i.test(row.adapter):/software|swiftshader|llvmpipe/i.test(row.adapter)) throw new Error(`no graphics chip: ${row.adapter}`);
      const got={trial:k+1,arm,headless,flat,scene,place,load:+(loadavg()[0]/cpus().length).toFixed(2),at:new Date().toISOString(),...row};
      rows.push(got); console.log(JSON.stringify(got)); if(out) writeFileSync(out,JSON.stringify(rows,null,1));
      if(flat){const all=raw.gauge.map(g=>g[1]), own=new Map(raw.gauge.map(([id],i)=>[id,all.slice(Math.max(0,i-2),i+3).sort((a,b)=>a-b)])); even.push({arm,scene,spans:raw.passes.filter(p=>own.has(p[0])).map(p=>{const near=own.get(p[0]); return [p[2],near[near.length>>1]]})})}
      if(rawTo) writeFileSync(`${rawTo}/${arm}-${scene}-${hex.replace(',','-')}-${k+1}.json.gz`,gzipSync(JSON.stringify({...got,...raw})));
    }
    await page.close();
  }
  const at=(a,p)=>a.sort((x,y)=>x-y)[Math.floor((a.length-1)*p)], fast=flat&&at(even.flatMap(e=>e.spans.map(s=>s[1])),.05);
  if(flat) for(const scene of new Set(even.map(e=>e.scene))) for(const arm of ['light','fine']){
    const own=even.filter(e=>e.scene===scene&&e.arm===arm).map(e=>e.spans.map(([ms,gauge])=>ms*fast/gauge));
    console.log(scene,arm,'span at one speed, p50 and p95:',...[.5,.95].map(p=>at(own.map(t=>at(t,p)),.5).toFixed(2)));
  }
}finally{await browser.close(); await server.close(); await base?.close()}
