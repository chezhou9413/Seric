const $=id=>document.getElementById(id);
const c={ink:'#101726',slab:'#212c3e',milk:'#fcf4de',soft:'#aebfc8',mint:'#7deecc',gold:'#ffcc6d',coral:'#ff8991'};
export const roles=['立绘物理与表情','换装与属性驱动'], levels=['简单','普通','困难'];
const hints=['单键落拍','单键与长按','切分与双押'];
let settingsParent='menu', playingRole=0, counting=false;
function box(p,x,y,w,h,opt={}){
  const el=document.createElement(opt.tag??'div');el.className='box'+(opt.cls?' '+opt.cls:'');
  if(opt.id)el.id=opt.id;if(opt.text!=null)el.textContent=opt.text;
  const style=el.style;Object.assign(style,{left:x+'px',top:y+'px',width:w+'px',height:h+'px',
    background:opt.bg??'transparent',color:opt.fg??c.milk,justifyContent:opt.align==='center'?'center':opt.align==='right'?'flex-end':'flex-start',
    fontSize:opt.size?opt.size+'px':'inherit',lineHeight:'1'});
  p.append(el);return el;
}
const plate=(p,x,y,w,h,bg,id)=>box(p,x,y,w,h,{bg,id});
const text=(p,v,x,y,w,h,size,fg,align,id,cls)=>box(p,x,y,w,h,{text:v,size,fg,align,id,cls});
function click(p,v,x,y,w,h,bg,fg,size,id, action){
  const b=box(p,x,y,w,h,{tag:'button',text:v,bg,fg,size,id,align:'center'});
  b.type='button';if(action)b.onclick=action;return b;
}
function mark(p,x,y){[15,28,21,36].forEach((h,i)=>plate(p,x+i*7,y+(36-h)/2,4,h,c.mint));}
const source={
  settings:null,pause:null,back:null,again:null,choose:null,adjust:null
};
function settings(){
  settingsParent=$('stage').dataset.mode;
  panel('声音与校准','正偏移会让箭头晚到判定线。听到声音较晚时可调高。','settings');
  const parent=$('card');
  const rows=[['原声音量','volume',151],['打击音量','fxVolume',213],['判定偏移','offset',275]];
  for(const [label,id,y] of rows){
    text(parent,label,38,y,248,46,21,c.milk);
    click(parent,'−',390,y,55,45,c.slab,c.milk,24,null,()=>source.adjust(id,-1));
    text(parent,'',451,y,185,45,22,c.gold,'center',id+'-read');
    click(parent,'+',655,y,55,45,c.slab,c.milk,24,null,()=>source.adjust(id,1));
  }
  const hint=click(parent,'每次调整 10 ms  /  范围 −200 至 +200 ms',37,346,665,34,'transparent',c.soft,16,'advanced-trigger',showAdvanced);
  hint.style.justifyContent='flex-start';hint.title='高级校准（F2）';hint.setAttribute('aria-label','高级校准 · 每次调整 10 ms');
  click(parent,'返回',36,403,674,52,c.mint,c.ink,22,'settings-back',()=>closeSettings());
  const advanced=$('settings-controls');parent.append(advanced);advanced.hidden=false;
  $('calAdvanced').open=false;$('calAdvanced').hidden=true;
  settingsValues();source.settings?.(true);
}
function showAdvanced(){
  const a=$('calAdvanced');if(!$('settings-back'))return false;
  a.hidden=!a.hidden;a.open=!a.hidden;return true;
}
function settingsValues(){
  for(const id of ['volume','fxVolume','offset']){
    const out=$(id+'-read');if(!out)continue;const v=+$(id).value;
    out.textContent=id==='offset'?(v>0?'+':'')+v+' ms':Math.round(v*100)+'%';
  }
}
function stashSettings(){const el=$('settings-controls');if(el){el.hidden=true;$('stage').append(el);}}
function panel(title,subtitle,layout){
  stashSettings();const root=$('modal');root.hidden=false;root.replaceChildren();
  plate(root,0,0,1280,720,'rgba(9,15,26,.83)');
  const card=plate(root,265,117,750,487,c.ink,'card');
  card.dataset.card=layout;
  plate(card,0,0,750,6,c.mint);
  text(card,title,35,22,665,60,37,c.milk);
  text(card,subtitle,37,83,680,35,17,c.soft);
  plate(card,36,132,678,2,c.slab);
  return card;
}
function closeModal(){stashSettings();$('modal').hidden=true;$('modal').replaceChildren();}
function closeSettings(){
  source.settings?.(false);
  if(settingsParent==='paused')pauseCard(+$('role').value,+$('level').value);else closeModal();
}
function toggleSettings(){if($('settings-back')){closeSettings();return true;}return false;}
function pauseCard(role,level){
  const card=panel('演出暂停',roles[role]+'   /   '+levels[level],'pause');
  click(card,'继续演出',37,160,674,64,c.mint,c.ink,24,null,()=>source.pause());
  click(card,'声音与校准',37,244,324,58,c.slab,c.milk,21,null,settings);
  click(card,'重新演出',386,244,325,58,c.slab,c.milk,21,null,()=>source.again());
  click(card,'返回角色选择',37,326,674,55,c.slab,c.milk,21,'back',()=>source.back());
  text(card,'Esc  继续',38,408,675,36,16,c.soft,'center');
}
function resultCard(role,level,j){
  const card=panel(j.accuracy>=.75?'演出胜利':'演出落败',roles[role]+'   /   '+levels[level]+'   ·   胜利条件  75% 准确率','result');
  text(card,(j.accuracy*100).toFixed(1)+'%',37,151,360,74,52,c.gold);
  text(card,'最终准确率',39,221,210,30,17,c.soft);
  text(card,'分数  '+String(j.score).padStart(6,'0')+'      最高连击  '+j.best,306,169,403,54,20,c.milk,'right');
  ['完美','很好','命中','失误'].forEach((n,i)=>{
    const b=plate(card,37+170*i,278,157,82,c.slab);
    text(b,n,0,5,157,30,16,c.soft,'center');text(b,j.count[i],0,32,157,43,27,i===3?c.coral:c.milk,'center');
  });
  click(card,'返回角色选择',37,401,321,55,c.slab,c.milk,22,'back',()=>source.back());
  click(card,'再来一局',383,401,328,55,c.gold,c.ink,22,'again',()=>source.again());
  $('stats-check').textContent='判定 '+j.rated+'/'+j.notes.length;
}
function menuBoard(){
  const p=$('menu');
  plate(p,0,0,1280,102,c.ink);mark(p,40,31);
  text(p,'丝线节奏对决',90,6,690,85,53,c.milk);
  text(p,'四键音游   /   02:23',806,28,262,45,21,c.soft,'right');
  click(p,'设置',1100,29,139,44,c.slab,c.milk,19,'menu-settings',settings);
  plate(p,638,102,4,417,c.ink);
  roles.forEach((r,i)=>{
    const x=i*640, accent=i===0?c.mint:c.gold;
    const poster=click(p,'',x,103,638,417,'transparent',c.milk,1,null,()=>source.choose(i,null));
    poster.setAttribute('aria-label','选择'+r);
    const name=plate(p,x+22,389,257,93,c.ink);
    name.style.pointerEvents='none';
    plate(name,0,0,5,93,accent);
    text(name,i===0?'招手 · 轻摆':'展示 · 施法',18,7,215,25,15,accent);
    text(name,r,16,27,232,58,28,c.milk);
    const badge=text(p,'',x+451,119,165,35,16,c.soft,'center','badge'+i);badge.style.pointerEvents='none';
    plate(p,x,511,640,7,c.slab,'base'+i).style.pointerEvents='none';
  });
  plate(p,0,518,1280,202,c.ink);
  text(p,'演出难度',42,539,160,36,21,c.milk);
  levels.forEach((l,i)=>click(p,l,42+i*108,589,98,46,c.slab,c.milk,20,'levelButton'+i,()=>source.choose(null,i)));
  text(p,'',42,648,309,34,16,c.soft,null,'levelHint');
  plate(p,398,553,2,109,c.slab);
  text(p,'操作',433,545,80,30,18,c.soft);
  [...'ASWD'].forEach((k,i)=>{
    const b=plate(p,432+i*44,588,36,38,c.slab);
    plate(b,0,35,36,3,c.mint);text(b,k,0,0,36,37,21,c.milk,'center');
  });
  text(p,'箭头抵达判定线时按键',433,648,300,33,16,c.soft);
  click(p,'开始演出   ▶',905,565,330,64,c.gold,c.ink,30,'start',()=>source.again()).disabled=true;
  text(p,'Enter 开始    ·    方向键选择',870,643,365,33,16,c.soft,'right');
}
function playBoard(){
  const p=$('playpage');
  plate(p,0,0,1280,80,c.ink);mark(p,22,21);
  text(p,'丝线节奏对决',62,8,352,60,32,c.milk);
  text(p,'前奏',365,16,550,47,21,c.gold,'center','singer');
  click(p,'暂停 Ⅱ',1122,20,132,40,c.slab,c.milk,17,'pause',()=>source.pause());
  plate(p,638,80,4,502,c.ink);
  [18,1066].forEach((x,i)=>{
    const b=text(p,'',x,106,196,34,16,c.milk,'center','trackLabel'+i);
    const cv=box(p,x,140,196,394,{id:'lane'+i,tag:'canvas'});
    cv.width=196;cv.height=394;
    for(let j=0;j<4;j++)text(p,'ASWD'[j],x+j*49,495,49,32,16,c.soft,'center','trackKey'+i+j).style.pointerEvents='none';
  });
  const pads=document.createElement('div');pads.id='pads';p.append(pads);
  [...'ASWD'].forEach((k,i)=>{const b=document.createElement('button');b.type='button';b.dataset.lane=i;const icon=document.createElement('span');icon.textContent=['←','↓','↑','→'][i];icon.setAttribute('aria-hidden','true');b.append(icon);b.setAttribute('aria-label','轨道 '+['左','下','上','右'][i]+' '+k);pads.append(b);});
  text(p,'',386,385,508,61,43,c.gold,'center','grade','grade').style.pointerEvents='none';
  text(p,'',445,445,390,32,18,c.milk,'center','timing-error','grade-sub').style.pointerEvents='none';
  plate(p,0,582,1280,138,c.ink);
  plate(p,0,582,1280,7,c.gold);plate(p,0,582,640,7,c.mint,'power');
  text(p,'准确率',32,600,130,25,15,c.soft);
  text(p,'—',31,624,176,55,34,c.milk,null,'accuracy');
  text(p,'连击',232,600,110,25,15,c.soft);
  text(p,'0',232,625,140,54,34,c.mint,null,'combo');
  text(p,'',416,600,440,32,18,c.milk,'center','current-role');
  text(p,'00:00  /  02:23',414,633,445,43,23,c.soft,'center','time');
  text(p,'分数',925,600,317,25,15,c.soft,'right');
  text(p,'000000',897,625,347,53,35,c.gold,'right','score');
  plate(p,32,688,1212,5,c.slab);plate(p,32,688,0,5,c.milk,'progress-fill');
  const check=document.createElement('span');check.id='stats-check';check.hidden=true;$('stage').append(check);
}
function mount(){
  menuBoard();playBoard();
  const controls=document.createElement('div');controls.id='settings-controls';controls.hidden=true;
  controls.innerHTML='<input id="volume" type="hidden" value=".84"><input id="fxVolume" type="hidden" value=".55"><input id="offset" type="hidden" value="0"><details id="calAdvanced"><summary>高级：独立画面偏移与打拍校准</summary><label>画面提前 <input id="visualOffset" type="number" min="-200" max="200" value="0"> ms</label> <button id="calibrate">打拍校准</button> <button id="calTap" hidden>跟着声音点</button> <button id="calApply" hidden>应用建议</button><label><input id="diagnostic" type="checkbox"> 显示早晚毫秒数</label><p id="calText" role="status">画面偏移不改变按键判定。</p></details>';
  $('stage').append(controls);
  const resize=()=>$('stage').style.setProperty('--scale',Math.min(innerWidth/1280,innerHeight/720));
  addEventListener('resize',resize);resize();
}
function select(role,level){
  for(let i=0;i<2;i++){
    const selected=i===role, accent=i===0?c.mint:c.gold;
    const b=$('badge'+i);b.textContent=selected?'●  玩家角色':'选择此角色';
    b.style.background=selected?accent:c.ink;b.style.color=selected?c.ink:c.soft;
    $('base'+i).style.background=selected?accent:c.slab;
  }
  for(let i=0;i<3;i++){
    const b=$('levelButton'+i);b.style.background=i===level?c.mint:c.slab;b.style.color=i===level?c.ink:c.milk;
  }
  $('levelHint').textContent=hints[level];
}
function start(role,level){
  playingRole=role;
  [0,1].forEach(i=>{
    const b=$('trackLabel'+i), mine=i===role, accent=i===0?c.mint:c.gold;
    b.textContent=roles[i]+(mine?'  /  玩家':'  /  自动');
    b.style.background=mine?accent:c.slab;b.style.color=mine?c.ink:c.milk;
    for(let j=0;j<4;j++)$('trackKey'+i+j).style.color=mine?c.milk:c.soft;
  });
  $('pads').style.left=(role===0?18:1066)+'px';
  $('current-role').textContent=roles[role]+'  /  '+levels[level];
  hud({phrase:'前奏',seconds:0,duration:143.22,accuracy:0,rated:0,combo:0,score:0,balance:.5});
}
function hud({phrase,seconds,duration,accuracy,rated,combo,score,balance}){
  const secs=Math.floor(Math.max(0,seconds));
  $('singer').textContent=phrase;$('score').textContent=String(score).padStart(6,'0');
  $('accuracy').textContent=rated?(accuracy*100).toFixed(1)+'%':'—';$('combo').textContent=combo;
  $('time').textContent=String(secs/60|0).padStart(2,'0')+':'+String(secs%60).padStart(2,'0')+'  /  02:23';
  $('progress-fill').style.width=1212*Math.min(1,Math.max(0,seconds/duration))+'px';
  $('power').style.width=1280*balance+'px';
}
function mode(name,role,level,j){
  $('stage').dataset.mode=name;
  $('menu').hidden=!['menu','loading','starting'].includes(name);
  $('playpage').hidden=!['play','paused'].includes(name);
  if(name==='paused')pauseCard(role,level);
  else if(name==='result')resultCard(role,level,j);
  else closeModal();
}
function feedback(grade,sub){
  $('grade').textContent=['完 美','很 好','命 中','失 误'][grade]??'';
  $('grade').style.color=grade===3?c.coral:grade===0?c.gold:c.milk;
  $('timing-error').textContent=sub??'';
}
mount();
export const view={source,roles,levels,settingsValues,select,start,hud,mode,feedback,toggleSettings,showAdvanced};
