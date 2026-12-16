// Shared helpers for the desktop prototype pages.
const A='../../../../app/src/assets/';
const mi=(f,s=15,c='')=>`<i class="mi ${c}" style="--m:url(${A}icons/${f}.svg);width:${s}px;height:${s}px"></i>`;
const g=(n,s=18)=>`<svg class="gi" width="${s}" height="${s}" viewBox="0 0 24 24"><path d="${G[n]}"/></svg>`;
const G={menu:'M5 7h14M5 12h14M5 17h14',chev:'M9 5l7 7-7 7',x:'M6 6l12 12M18 6L6 18',check:'M5 12.5l4.5 4.5L19 7',layers:'M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4',more:'M6 12h.01M12 12h.01M18 12h.01',book:'M5 5h6a2 2 0 012 2v12a2 2 0 00-2-2H5zM19 5h-6a2 2 0 00-2 2v12a2 2 0 012-2h6z',gear:'M12 9a3 3 0 100 6 3 3 0 000-6zM12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1',back:'M15 5l-7 7 7 7',plus:'M12 5v14M5 12h14',search:'M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l4.5 4.5',list:'M9 7h11M9 12h11M9 17h11M4.5 7h.01M4.5 12h.01M4.5 17h.01',swords:'M5 4l9 9M4 9l5-5M14 13l3 3M19 4l-9 9M20 9l-5-5M10 13l-3 3M5 19l2-2M19 19l-2-2',handshake:'M3 12l4-4 4 2 3-2 7 4-4 5-3-1-3 2-4-2z',flag:'M6 21V4M6 5h11l-2 4 2 4H6',scroll:'M7 4h11v13a3 3 0 01-3 3H6a2 2 0 01-2-2v-1h10M7 4a2 2 0 00-2 2v11M10 8h5M10 12h5'};
const img=(p,c='',st='')=>`<img class="${c}" style="${st}" src="${A}${p}" alt="">`;
const seal=(f,s=20)=>img(`heraldry/seal-${f}.svg`,'seal',`width:${s}px;height:${s}px`);
const pt=(f,s=30,c='')=>img(`art/people-${f}-112.jpg`,'pt '+c,`width:${s}px;height:${s}px`);
const unit=(u,s=128)=>`${A}units/${u}-${s}.png`;
const K=k=>`<span class="k">${k}</span>`;
const pips=(a,b=0)=>`<span class="pips">${'<i></i>'.repeat(a)}${'<i class="o"></i>'.repeat(b)}</span>`;
const meter=(p,c='')=>`<span class="meter ${c}"><i style="width:${p}%"></i></span>`;
const st=(icon,cls,v)=>`<span class="st">${mi(icon,14,cls)}<b>${v}</b></span>`;
const vpb=(n,c)=>`<span class="vpb" style="--c:${c||''}">${Array.from({length:10},(_,i)=>`<i class="${i<n?'f':''}"></i>`).join('')}</span>`;
const EMP=[['switzerland',7,1],['sparta',8],['mongols',5],['rome',4],['egypt',4],['athens',3],['india',2],['celts',1]];
const desk=(id,map,inner,note='')=>`<div class="cell"><h3>${id.t}</h3><div class="desk" data-id="${id.id}" style="background-image:url(maps/${map}.jpg)">${inner}</div><p>${note} <span class="pct" data-pct></span></p></div>`;
// Share of the frame under no chrome, sampled on a 10 px grid.
function measure(){for(const d of document.querySelectorAll('.desk[data-id]')){const r=d.getBoundingClientRect();if(!r.width)continue;
  const rs=[...d.querySelectorAll('*')].filter(e=>!e.closest('.ov')&&!e.closest('.nochrome')).map(e=>e.getBoundingClientRect()).filter(b=>b.width&&b.height);
  let n=0,c=0;for(let y=5;y<r.height;y+=10)for(let x=5;x<r.width;x+=10){n++;const X=r.left+x,Y=r.top+y;if(!rs.some(b=>X>=b.left&&X<=b.right&&Y>=b.top&&Y<=b.bottom))c++;}
  const p=Math.round(100*c/n);d.dataset.clear=p;const s=d.parentElement.querySelector('[data-pct]');if(s&&d.dataset.floor){s.textContent=`Clear map ${p}% (floor ${d.dataset.floor}%).`;s.classList.toggle('bad',p<+d.dataset.floor);}}}
