import {view} from './unity-view.mjs';

const $=id=>document.getElementById(id);
const menu=document.createElement('div');
menu.id='menu-mobile';
menu.innerHTML='<header><h1>丝线节奏对决</h1><button id="settings-mobile">设置</button></header><div class="mobile-choices"><div class="options" aria-label="角色"><button data-mobile-role="0">立绘物理与表情</button><button data-mobile-role="1">换装与属性驱动</button></div><div class="options" aria-label="难度"><button data-mobile-level="0">简单</button><button data-mobile-level="1">普通</button><button data-mobile-level="2">困难</button></div><p class="mobile-how">箭头到线时点下方对应键；长条按住到底。</p><button id="start-mobile" disabled>正在加载…</button></div>';
$('menu').append(menu);
const play=document.createElement('div');
play.id='game-mobile';
play.innerHTML='<header><div class="match"><strong id="singer-mobile">前奏</strong><span>分数 <b id="score-mobile">000000</b> · 连击 <b id="combo-mobile">0</b> · <b id="accuracy-mobile">—</b></span></div><button id="pause-mobile">暂停</button></header><span id="hint-mobile"></span><div class="mobile-lane" aria-hidden="true"></div><span id="feedback-mobile"></span>';
$('playpage').prepend(play);
const roles=[...menu.querySelectorAll('[data-mobile-role]')],levels=[...menu.querySelectorAll('[data-mobile-level]')];
roles.forEach((b,i)=>b.onclick=()=>view.source.choose(i,null));
levels.forEach((b,i)=>b.onclick=()=>view.source.choose(null,i));
$('settings-mobile').onclick=()=>$('menu-settings').click();
$('start-mobile').onclick=()=>$('start').click();
$('pause-mobile').onclick=()=>view.source.pause();
const desktopStart=$('start'),mobileStart=$('start-mobile');
function syncButton(){
  mobileStart.disabled=desktopStart.disabled;
  mobileStart.textContent=desktopStart.disabled
    ? desktopStart.textContent.includes('启动')?'正在启动…':'正在加载…'
    : desktopStart.textContent.includes('重试')?'重试':'开始演出 ▶';
}
new MutationObserver(syncButton).observe(desktopStart,{attributes:true,attributeFilter:['disabled'],childList:true,subtree:true});
syncButton();
const singer=$('singer-mobile'),scoreEl=$('score-mobile'),comboEl=$('combo-mobile'),acc=$('accuracy-mobile'),gradeEl=$('feedback-mobile');
function update(el,text){if(el.textContent!==String(text))el.textContent=text;}
const media=matchMedia('(max-width:767px), (pointer:coarse) and (max-height:550px)');
const menuPort={
  active:()=>media.matches,
  select(role,level){
    roles.forEach((b,i)=>b.setAttribute('aria-pressed',i===role));
    levels.forEach((b,i)=>b.setAttribute('aria-pressed',i===level));
  },
  start(role,level){
    $('stage').dataset.player=role;
    $('hint-mobile').textContent=view.roles[role]+' · '+view.levels[level]+' / 对手自动';
  },
  hud({phrase,accuracy,rated,combo,score}){
    if(!media.matches)return;
    update(singer,phrase);update(scoreEl,String(score).padStart(6,'0'));update(comboEl,combo);update(acc,rated?(accuracy*100).toFixed(1)+'%':'—');
  },
  feedback(grade,sub){
    if(!media.matches)return;
    update(gradeEl,['完美','很好','命中','失误'][grade]??'');
    if(grade>=0&&sub)gradeEl.textContent+=' · '+sub;
  }
};
export {menuPort};
