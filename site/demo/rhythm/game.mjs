import {loadDemoActors} from '../../js/demo-player.js';
import {DEMO_ACTORS} from '../../js/demos-catalog.js';
import {Judge} from './judge.mjs';
import {arrows} from './unity-highway.mjs';
import {view} from './unity-view.mjs';
import {menuPort} from './mobile.mjs';
import {PlayerPoseGate} from './pose-gate.mjs';
import {TapCalibration,clamp,eventTime,inputSample,outputSeconds,settledThrough,visualSample} from './timing.mjs';

const $=id=>document.getElementById(id);
const keys=['KeyA','KeyS','KeyW','KeyD'];
const pads=[...document.querySelectorAll('[data-lane]')];
const roads=[$('lane0').getContext('2d'),$('lane1').getContext('2d')];
const actorCanvases=[$('portrait'),$('outfit')];
const roadShape=[null,null];
const roadObserver=new ResizeObserver(entries=>{for(const entry of entries){
  const {width,height}=entry.contentRect;
  if(width>0&&height>0){const target=clamp(Math.min(width/18,height/11),11,17)/16;
    roadShape[entry.target.id==='lane0'?0:1]=[target*196/width,target*394/height];}
}});
roads.forEach(r=>roadObserver.observe(r.canvas));
const storage={get(key,fallback){try{return localStorage.getItem(key)??fallback;}catch{return fallback;}},set(key,value){try{localStorage.setItem(key,value);}catch{}}};
for(const n of ['offset','visualOffset','volume','fxVolume']){$(n).value=storage.get('duel.web.'+n,$(n).value);$(n).addEventListener('change',()=>{storage.set('duel.web.'+n,$(n).value);if(gain)gain.gain.value=+$('volume').value;});}
const state={mode:'loading',role:0,level:1,rate:0,cursor:0,hitUntil:0,singer:-2};
let chart,actors,judge,audio,music,gain,source,fx={},rawAssets,anchor=0,pausedAt=0,menuStart=0,run=0,resumeGrace=-Infinity,frozenJudgeSample=0;
const inputSources=Array.from({length:4},()=>new Set());
const flash=new Float64Array(4), physicalKeys=new Set();
let calibration=null, calPending=0, calProposal=null;
let rival=[],rivalIndex=0;const rivalFlash=new Float64Array(4);
const playerPose=new PlayerPoseGate(),actorPose=[null,null];

async function fetchOk(path){const res=await fetch(path);if(!res.ok)throw Error(path+' · HTTP '+res.status);return res;}
function setMode(mode){
  state.mode=mode;view.mode(mode,state.role,state.level,judge);
}
function select(){
  state.role=+$('role').value; state.level=+$('level').value;view.select(state.role,state.level);menuPort.select(state.role,state.level);
  if(chart){const n=part();$('status').textContent=n.length+' 个音符 · 原声 '+Math.round(chart.durationSamples/chart.rate)+' 秒 · 两位丝线角色已就绪';}
}
function part(){return chart.charts.find(x=>x.performer===state.role&&x.difficulty===state.level).notes;}
//两个模板各有自己的待机与演出动作。
const clips=[['Sway','WaveHello'],['Showcase','CastSpell']];
let lastPoseTime=0;
function setPose(index,perform){
  const name=clips[index][Number(perform)];
  if(actorPose[index]===name)return;
  if(!actors[index].playAnimation(name,true,.15))throw Error('丝线动作缺失：'+name);
  actorPose[index]=name;actorCanvases[index].dataset.pose=name;
}
function menu(){
  stopSource();resetInput();playerPose.reset();setPose(0,false);setPose(1,false);menuStart=performance.now();setMode('menu');select();$('start').disabled=false;$('start').textContent='开始演出   ▶';
}
function stopSource(){if(source){try{source.stop();}catch{}source.disconnect();source=null;}}
function resetInput(){pads.forEach((p,i)=>{inputSources[i].clear();p.classList.remove('on');});}
function sfx(grade){
  if(!audio)return;
  const buffer=fx[grade===3?'Drop':grade===0?'Accent':'Hit'];if(!buffer)return;
  const node=audio.createBufferSource(),g=audio.createGain();
  node.buffer=buffer;g.gain.value=(grade===3?.28:.73)*(+$('fxVolume').value);node.connect(g).connect(audio.destination);node.start();
}
function feedback(lane,grade,hold,error,phase){
  const now=performance.now();state.hitUntil=now+480;
  if(grade!==3)flash[lane]=now+270;
  let sub=hold?'持续按住':judge.combo>=3?judge.combo+'  连击':'';
  if($('diagnostic').checked&&error!=null){
    const ms=Math.round(Math.abs(error)*1000/state.rate);
    sub=ms<3?'踩准拍点':(error<0?'早 ':'晚 ')+ms+' ms';
  }
  view.feedback(grade,sub);menuPort.feedback(grade,sub);
  if(phase!=='tail'||grade===3)sfx(grade);
}
function audible(stamp, now=performance.now()){
  return outputSeconds(audio,eventTime(stamp,now,performance.timeOrigin),now);
}
function timer(stamp){
  return state.mode==='paused'?pausedAt:audible(stamp)-anchor;
}
function inputPosition(stamp){return inputSample(timer(stamp),state.rate,$('offset').value);}

function stopCalibration(result=false){
  calPending++;
  const previous=calibration;calibration=null;
  if(previous){
    clearTimeout(previous.timeout);
    for(const node of previous.nodes){try{node.stop();}catch{}}
  }
  $('calibrate').textContent='打拍校准';
  $('calTap').hidden=true;
  calProposal=result&&previous?previous.tap.summary():null;
  $('calApply').hidden=calProposal?.offset==null;
  if(result){
    $('calText').textContent=calProposal.offset==null
      ?'有效拍数不足或波动太大。听到滴声再按，至少记录 8 拍。'
      :'建议 '+(calProposal.offset>0?'+':'')+calProposal.offset+' ms（'+calProposal.count+' 拍），确认后才会应用。';
  }else if(previous)$('calText').textContent='已取消。判定补偿没有改变。';
}
async function calibrate(){
  if(calibration){stopCalibration();return;}
  const seal=++calPending;
  audio??=new AudioContext({latencyHint:'interactive'});
  try{await audio.resume();}catch{$('calText').textContent='声音还未获准。请再次点打拍校准。';return;}
  if(seal!==calPending||!['menu','paused'].includes(state.mode)||audio.state!=='running')return;
  const tap=new TapCalibration(audio.currentTime+.55), nodes=[];
  for(let i=0;i<tap.beats;i++){
    const t=tap.start+i*tap.interval, oscillator=audio.createOscillator(), volume=audio.createGain();
    oscillator.frequency.value=i<tap.warmup?590:900;
    volume.gain.setValueAtTime(.0001,t);volume.gain.exponentialRampToValueAtTime(.19,t+.004);
    volume.gain.exponentialRampToValueAtTime(.0001,t+.045);
    oscillator.connect(volume).connect(audio.destination);
    oscillator.start(t);oscillator.stop(t+.047);nodes.push(oscillator);
  }
  const timeout=setTimeout(()=>stopCalibration(true),(tap.start-audio.currentTime+tap.interval*tap.beats+.4)*1000);
  calibration={tap,nodes,timeout};calProposal=null;
  $('calibrate').textContent='取消校准';$('calTap').hidden=false;$('calApply').hidden=true;
  $('calText').textContent='前两拍先听。后面听到滴声就按空格或点按钮，不用看画面。';
}
function calibrationTap(stamp){
  if(calibration?.tap.add(audible(stamp))){
    $('calText').textContent='已记录 '+calibration.tap.offsets.size+' 拍，继续跟着滴声按。';
  }
}
function input(lane,down,token,stamp){
  if(state.mode!=='play')return;
  const held=inputSources[lane],before=held.size;
  if(down)held.add(token);else held.delete(token);
  pads[lane].classList.toggle('on',held.size>0);
  if(!before&&held.size){
    playerPose.press(timer());
    judge.press(lane,inputPosition(stamp));
  }
  else if(before&&!held.size)judge.release(lane,inputPosition(stamp));
}
function audioFrom(time){
  stopSource();
  const now=audio.currentTime,lead=.06;
  anchor=now+lead-time;
  const offset=Math.max(0,time);
  if(offset>=music.duration)return;
  source=audio.createBufferSource();source.buffer=music;
  source.connect(gain);source.start(now+lead+Math.max(0,-time),offset);
}
async function play(){
  if(!['menu','result','paused'].includes(state.mode))return;
  stopCalibration();physicalKeys.clear();
  setMode('starting');$('start').disabled=true;$('start').textContent='正在启动…';
  const active=++run;
  try{
    audio??=new AudioContext({latencyHint:'interactive'});
    await audio.resume();
    if(!music){
      const assets=await rawAssets;
      [music,fx.Hit,fx.Accent,fx.Drop]=await Promise.all(assets.map(x=>audio.decodeAudioData(x.slice(0))));
      if(Math.abs(music.duration-chart.durationSamples/chart.rate)>.005)throw Error('音轨与谱面长度不匹配');
      gain=audio.createGain();gain.connect(audio.destination);
    }
    if(active!==run)return;
    gain.gain.value=+$('volume').value;state.rate=chart.rate;
    judge=new Judge(part(),chart.rate,feedback,lane=>resumeGrace!==-Infinity&&!inputSources[lane].size);
    rival=chart.charts.find(x=>x.performer===1-state.role&&x.difficulty===state.level).notes;rivalIndex=0;rivalFlash.fill(0);view.start(state.role,state.level);menuPort.start(state.role,state.level);
    state.singer=-2;state.cursor=0;state.hitUntil=0;resumeGrace=-Infinity;flash.fill(0);resetInput();playerPose.reset();setPose(state.role,false);setPose(1-state.role,true);
    $('progress').value=0;setMode('play');audioFrom(-chart.beatSeconds*3);
  }catch(error){setMode('menu');$('start').disabled=false;$('start').textContent='重试';$('status').classList.add('error');$('status').textContent=error.message;console.error(error);}
}
function pause(){
  if(state.mode==='play'){
    pausedAt=timer();playerPose.reset();
    frozenJudgeSample=inputSample(pausedAt,state.rate,$('offset').value);
    resetInput();stopSource();setMode('paused');
  }else if(state.mode==='paused'){
    const resumeAt=pausedAt;
    const resume=()=>{
      if(state.mode!=='paused'||audio.state!=='running')return;
      audioFrom(resumeAt);resumeGrace=resumeAt+.14;setMode('play');
      for (const key of physicalKeys){
        const lane=keys.indexOf(key);
        if(lane>=0&&judge.held[lane]>=0){
          inputSources[lane].add(key);pads[lane].classList.add('on');
        }
      }
    };
    if(audio.state==='running')resume();else audio.resume().then(resume).catch(()=>{});

  }
}
function end(){stopSource();resetInput();playerPose.reset();setMode('result');}
function phraseAt(sample){
  if(sample<0)return '准备   '+Math.ceil(-sample/(chart.rate*chart.beatSeconds));
  let singer=-1,next=-1;
  for(const p of chart.phrases){
    if(p.start<=sample&&p.end>sample)singer=p.performer;
    if(next<0&&p.start>sample&&p.performer===state.role)next=p.start;
  }
  if(singer===state.role)return '你的唱段';
  if(next>=0&&next-sample<=chart.rate*chart.beatSeconds)return '下一拍   ·   准备入场';
  if(singer>=0)return next<0?'对手演唱   ·   尾声':'对手演唱';
  return sample<9*chart.rate?'前奏':'间奏';
}
let nextActorDraw=0,lastActorMode="";
function frame(now){
  requestAnimationFrame(frame);
  if(!actors||state.mode==='loading')return;
  if(state.mode==='result'||state.mode==='starting')return;
  const playing=state.mode==='play'||state.mode==='paused';
  let seconds=playing?timer():((now-menuStart)/1000)%1.6;
  if(playing){
    const sample=inputSample(seconds,state.rate,$('offset').value);
    if(state.mode==='play'){
      if(seconds>=resumeGrace&&resumeGrace!==-Infinity){
        for(let i=0;i<4;i++)if(!inputSources[i].size)judge.release(i,frozenJudgeSample);
        resumeGrace=-Infinity;
      }
      judge.tick(settledThrough(sample,state.rate));
    }
    $('progress').value=clamp(seconds/music.duration,0,1);
    const screenSample=visualSample(seconds,state.rate,$('visualOffset').value);
    while(rivalIndex<rival.length&&rival[rivalIndex].sample<=screenSample){
      const note=rival[rivalIndex++];
      if(note.sample>screenSample-state.rate*.15)rivalFlash[note.lane]=now+270;
    }
    const balance=judge.rated?clamp(.5+(judge.accuracy-.5)*.65*(state.role===0?1:-1),.08,.92):.5;
    const hud={phrase:phraseAt(screenSample),seconds:screenSample/chart.rate,duration:music.duration,accuracy:judge.accuracy,rated:judge.rated,combo:judge.combo,score:judge.score,balance};view.hud(hud);menuPort.hud(hud);
    if(now>=state.hitUntil){view.feedback(-1);menuPort.feedback(-1);}
    for(let i=0;i<2;i++){
      const mine=i===state.role;
      if(!mine&&menuPort.active())continue;
      arrows(roads[i],{chart,notes:mine?judge.notes:rival,flags:judge.state,automatic:!mine,sample:screenSample,
        flash:mine?flash:rivalFlash,down:mine?inputSources:null,now,shape:menuPort.active()?roadShape[i]:null});
    }
    if(state.mode==='play'&&settledThrough(sample,state.rate)>chart.durationSamples+judge.wide){judge.tick(chart.durationSamples+state.rate);end();return;}
  }
  if(state.mode===lastActorMode&&(state.mode==='paused'||now+.5<nextActorDraw))return;
  nextActorDraw=(state.mode===lastActorMode&&now-nextActorDraw<100?nextActorDraw:now)+1000/60;
  lastActorMode=state.mode;
  const realHold=state.mode==='play'&&judge.held.some((note,lane)=>note>=0&&inputSources[lane].size>0);
  const rapping=state.mode==='play'&&playerPose.active(seconds,realHold);
  const mobile=menuPort.active(),factor=mobile?.75:1;
  const step=state.mode==='paused'?0:clamp((now-lastPoseTime)/1000,0,.08);
  lastPoseTime=now;
  for(let i=0;i<actors.length;i++){
    const a=actors[i],c=actorCanvases[i];
    if(c.width!==1280*factor){c.width=1280*factor;c.height=720*factor;}
    const perform=playing&&(i!==state.role||rapping);
    setPose(i,perform);
    a.update(step);
    const impact=playing&&i===state.role?Math.max(0,(state.hitUntil-now-280)/160):0;
    //两个全身模板均以画面中心为原点，演出时留出两侧音轨。
    const x=mobile?(i===0?300:960):(i===0?403:862);
    const y=mobile?368:playing?337:312,scale=mobile?1.88:playing?1.35:1.10;
    a.render(c,(x+(i===0?1:-1)*impact*9)*factor,(y-impact*6.5)*factor,scale*factor);
  }
}
for(const id of ['role','level'])$(id).addEventListener('change',select);
view.source.pause=pause;view.source.back=menu;view.source.again=play;
view.source.settings=open=>{if(!open)stopCalibration();};
view.source.choose=(role,level)=>{
  if(role!=null)$('role').value=role;if(level!=null)$('level').value=level;select();
};
view.source.adjust=(id,dir)=>{
  const el=$(id); el.value=id==='offset'?clamp(+el.value+dir*10,-200,200):clamp(+el.value+dir*.1,0,1).toFixed(2);
  el.dispatchEvent(new Event('change'));view.settingsValues();
};
$('diagnostic').checked=storage.get('duel.web.diagnostic','0')==='1';
$('diagnostic').onchange=()=>storage.set('duel.web.diagnostic',$('diagnostic').checked?'1':'0');

$('calibrate').onclick=calibrate;$('calTap').onpointerdown=e=>{e.preventDefault();calibrationTap(e.timeStamp);};
$('calTap').onclick=e=>{if(e.detail===0)calibrationTap(e.timeStamp);};
$('calApply').onclick=()=>{
  if(calProposal?.offset==null)return;
  $('offset').value=calProposal.offset;$('offset').dispatchEvent(new Event('change'));
  $('calText').textContent='建议值已应用到判定补偿，画面偏移保持不变。';$('calApply').hidden=true;calProposal=null;
};
for(const [i,p] of pads.entries()){
  p.addEventListener('pointerdown',e=>{p.setPointerCapture(e.pointerId);input(i,true,e.pointerId,e.timeStamp);});
  for(const event of ['pointerup','pointercancel','lostpointercapture'])p.addEventListener(event,e=>input(i,false,e.pointerId,e.timeStamp));
}
addEventListener('keydown',e=>{
  if(calibration&&e.code==='Space'&&!e.repeat){e.preventDefault();calibrationTap(e.timeStamp);return;}
  if(calibration&&e.code==='Escape'){stopCalibration();return;}
  if(e.code==='F2'&&view.showAdvanced()){e.preventDefault();return;}
  if(/^(INPUT|SELECT|SUMMARY)$/.test(e.target?.tagName??'')&&state.mode!=='play')return;
  if(e.code==='Enter'&&e.target?.tagName==='BUTTON'&&state.mode!=='play')return;
  const lane=keys.indexOf(e.code);
  if(lane>=0&&['play','paused'].includes(state.mode)){
    e.preventDefault();
    if(!e.repeat){physicalKeys.add(e.code);input(lane,true,e.code,e.timeStamp);}
  }
  if(e.code==='Escape'&&!e.repeat){if(view.toggleSettings())return;if(state.mode==='result')menu();else pause();}
  if(state.mode==='menu'&&!$('settings-back')){
    if(e.code==='ArrowLeft'||e.code==='ArrowRight'){e.preventDefault();view.source.choose(e.code==='ArrowLeft'?0:1,null);}
    if(e.code==='ArrowUp'||e.code==='ArrowDown'){e.preventDefault();view.source.choose(null,clamp(state.level+(e.code==='ArrowUp'?1:-1),0,2));}
  }
  if(e.code==='Enter'&&!e.repeat&&!$('settings-back')&&['menu','result'].includes(state.mode)){e.preventDefault();play();}
});
addEventListener('keyup',e=>{const lane=keys.indexOf(e.code);physicalKeys.delete(e.code);if(lane>=0)input(lane,false,e.code,e.timeStamp);});
function interrupt(){physicalKeys.clear();if(state.mode==='play')pause();if(calibration)stopCalibration();}
addEventListener('blur',interrupt);
document.addEventListener('visibilitychange',()=>{if(document.hidden)interrupt();});
setMode('loading');
(async()=>{
  try{
    rawAssets=Promise.all(['Duel','Hit','Accent','Drop'].map(async x=>(await fetchOk('assets/Music/'+x+'.wav')).arrayBuffer()));
    [chart,actors]=await Promise.all([
      fetchOk('assets/Charts/DuelChart.json').then(r=>r.json()),
      loadDemoActors([DEMO_ACTORS.portrait,DEMO_ACTORS.outfit])
    ]);
    await rawAssets;
    if(chart.charts.length!==6||!actors.every(a=>a.skeleton.textures.length>0))throw Error('原版谱面或丝线图集不完整');
    menu();requestAnimationFrame(frame);
  }catch(error){$('status').classList.add('error');$('status').textContent='加载失败：'+error.message;console.error(error);}
})();
