//离线预览的交互控件，仅使用随页面交付的资源。
const byId = id => document.getElementById(id);
async function startPreview() {
  const cv = byId('cv'), overlay = byId('overlay'), debug = overlay.getContext('2d');
  const player = await SericWebPlayer.create(SKEL, Uint8Array.from(atob(WASM), c => c.charCodeAt(0)));
  await Promise.all(Object.entries(TEXTURES).map(async ([id, url]) => {
    const image = new Image(); image.src = url; await image.decode();
    player.setTextureImage(Number(id), image);
  }));
  byId('title').textContent = document.title.replace(/ · Seric$/, '');
  const select = byId('animSel'), scrub = byId('scrub'), button = byId('playBtn');
  let playing = SKEL.animations.length > 0, zoom=1, panX=0, panY=0, drag=null, previous=0, pending=0;
  const renderSoon = () => { if (!pending) pending=requestAnimationFrame(draw); };
  player.bindSlotPicking(cv, (name, hits) => {
    byId('status').textContent = name ? name + (hits.length > 1 ? ' · Alt 单击切换重叠部件' : '') : '单击选图 · 拖动平移 · 滚轮缩放';
    renderSoon();
  });
  const fit = () => {
    const v = player.frame().vertices;
    if (v.length) {
      let left=Infinity, right=-Infinity, top=-Infinity, bottom=Infinity;
      for (let i=0; i<v.length; i+=8) {
        left=Math.min(left,v[i]); right=Math.max(right,v[i]); top=Math.max(top,v[i+1]); bottom=Math.min(bottom,v[i+1]);
      }
      zoom=Math.min(cv.clientWidth/Math.max(1,right-left),cv.clientHeight/Math.max(1,top-bottom))*0.8;
      panX=-(left+right)*0.5*zoom; panY=(bottom+top)*0.5*zoom;
    }
    renderSoon();
  };
  for (const [i, anim] of SKEL.animations.entries()) select.add(new Option(anim.name, i));
  select.onchange = () => { player.setAnimation(Number(select.value)); renderSoon(); };
  scrub.oninput = () => { player.evaluate(Number(scrub.value)*(SKEL.animations[player.animIndex]?.duration || 0)); renderSoon(); };
  button.onclick = () => { playing=!playing; previous=0; button.textContent=playing?'暂停':'播放'; renderSoon(); };
  button.disabled = scrub.disabled = select.disabled = !SKEL.animations.length;
  byId('debugChk').onchange = renderSoon;
  for (const [i, skin] of (SKEL.skins || []).entries()) {
    const label=document.createElement('label'), box=document.createElement('input');
    box.type='checkbox'; box.checked=player.activeSkins.includes(i);
    box.onchange=()=>{player.setSkins(box.checked?[...player.activeSkins,i]:player.activeSkins.filter(s=>s!==i)); renderSoon();};
    label.append(box, document.createTextNode(skin.name)); byId('skinBox').append(label);
  }
  cv.style.touchAction='none';
  cv.onpointerdown=e=>{cv.setPointerCapture(e.pointerId); drag=[e.clientX,e.clientY];};
  cv.onpointermove=e=>{if(drag){panX+=e.clientX-drag[0]; panY+=e.clientY-drag[1]; drag=[e.clientX,e.clientY]; renderSoon();}};
  cv.onlostpointercapture=()=>{drag=null;}; cv.ondblclick=fit;
  cv.addEventListener('wheel',e=>{e.preventDefault(); const factor=Math.max(0.02,Math.min(100,zoom*(e.deltaY<0?1.12:1/1.12)))/zoom;
    const rect=cv.getBoundingClientRect(), dx=e.clientX-rect.left-rect.width/2, dy=e.clientY-rect.top-rect.height/2;
    panX=dx+(panX-dx)*factor; panY=dy+(panY-dy)*factor; zoom*=factor; renderSoon();},{passive:false});

  function draw(now) {
    pending=0;
    if (playing && previous) player.update(Math.min((now-previous)/1000,0.1));
    previous=now;
    const dpr=window.devicePixelRatio || 1;
    const w=Math.max(1,Math.round(cv.clientWidth*dpr)), h=Math.max(1,Math.round(cv.clientHeight*dpr));
    if (cv.width!==w || cv.height!==h) { cv.width=overlay.width=w; cv.height=overlay.height=h; }
    const x=w/2+panX*dpr,y=h/2+panY*dpr,z=zoom*dpr;
    player.render(cv,x,y,z);
    debug.clearRect(0,0,w,h);
    if (byId('debugChk').checked) {
      debug.lineWidth=1.5*dpr;
      for (let i=0;i<SKEL.slots.length;i++) {
        const poly=player.getBoundingBoxWorld(i);
        if (poly?.length>=6) {
          debug.strokeStyle='#47dc7a'; debug.beginPath(); debug.moveTo(x+poly[0]*z,y-poly[1]*z);
          for(let j=2;j<poly.length;j+=2) debug.lineTo(x+poly[j]*z,y-poly[j+1]*z);
          debug.closePath(); debug.stroke();
        }
        const point=player.getPointWorld(i);
        if (point) {
          const px=x+point.x*z,py=y-point.y*z; debug.strokeStyle='#fad147'; debug.beginPath();
          debug.moveTo(px-6*dpr,py); debug.lineTo(px+6*dpr,py); debug.moveTo(px,py-6*dpr); debug.lineTo(px,py+6*dpr); debug.stroke();
        }
      }
    }
    const duration=SKEL.animations[player.animIndex]?.duration || 0;
    scrub.value=duration ? player.time/duration : 0; byId('timeTxt').textContent=player.time.toFixed(2)+'s';
    if (playing) renderSoon();
  }
  new ResizeObserver(renderSoon).observe(cv);
  window.addEventListener('pagehide',e=>{if(!e.persisted){cancelAnimationFrame(pending); player.dispose();}},{once:true});
  fit();
}
startPreview().catch(error=>{ byId('status').textContent='预览加载失败：'+error.message; });
