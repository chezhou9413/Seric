const tint=[[255,122,151],[97,210,255],[242,194,255],[100,239,195]];
const cos=[0,-1,1,0],sin=[-1,0,0,1],strike=343,travel=304,horizon=1.58;
const rgb=(q,a=1)=>'rgba('+q.join(',')+','+a+')';
function arrow(c,x,y,r,l,color,xAspect=1,yAspect=1){
  const pt=(a,b)=>[x+r*xAspect*(a*cos[l]-b*sin[l]),y+r*yAspect*(a*sin[l]+b*cos[l])];
  c.fillStyle=color;c.beginPath();c.moveTo(...pt(0,-1));c.lineTo(...pt(1,.03));c.lineTo(...pt(-1,.03));c.closePath();c.fill();
  c.beginPath();c.moveTo(...pt(-.38,0));c.lineTo(...pt(.38,0));c.lineTo(...pt(.38,.86));c.lineTo(...pt(-.38,.86));c.closePath();c.fill();
}
export function arrows(ctx,{chart,notes,flags,automatic,sample,flash,down,now,shape}){
  const sec=sample/chart.rate,col=49;
  const ax=shape?.[0]??1, ay=shape?.[1]??1;
  function rect(x,y,w,h,style){ctx.fillStyle=style;ctx.fillRect(x,y,w,h);}
  ctx.clearRect(0,0,196,394);
  rect(0,0,196,394,automatic?'rgba(10,16,28,.6902)':'rgba(10,16,28,.88235)');
  for(let i=0;i<4;i++){if(i%2===0)rect(i*col,0,col,394,'rgba(255,255,255,.035)');if(i)rect(i*col,0,1,394,'rgba(255,255,255,.12)');}
  const firstBeat=Math.ceil((sec-chart.beatOrigin)/chart.beatSeconds);
  for(let b=firstBeat;b<firstBeat+4;b++){
    const y=strike-(chart.beatOrigin+b*chart.beatSeconds-sec)*travel/horizon;
    if(y>=0&&y<=strike)rect(0,y,196,b%4===0?2:1,b%4===0?'rgba(255,255,255,.27)':'rgba(255,255,255,.12)');
  }
  rect(0,strike-1,196,2,'rgba(249,230,172,.784)');
  for(let l=0;l<4;l++){
    const x=(l+.5)*col;
    arrow(ctx,x,strike,15,l,automatic?'rgba(255,255,255,.32)':'rgba(255,255,255,.61)',ax,ay);
    arrow(ctx,x,strike,11,l,down?.[l]?.size?rgb(tint[l]):'#152032',ax,ay);
  }
  for(let i=0;i<notes.length;i++){
    const n=notes[i],dt=(n.sample-sample)/chart.rate;
    if(dt>horizon+.22)break;
    if(Math.max(n.sample,n.end)<sample-chart.rate*.24||(!automatic&&flags[i]===2)||(automatic&&sample>=Math.max(n.sample,n.end)))continue;
    const x=(n.lane+.5)*col,active=automatic?sample>=n.sample:flags[i]===1;
    const y=active?strike:strike-dt*travel/horizon;
    const hue=automatic?tint[n.lane].map((v,j)=>Math.round(v*.4+[125,144,162][j]*.6)):tint[n.lane];
    if(n.end>0){
      const tail=Math.max(2,strike-(n.end-sample)/chart.rate*travel/horizon),bottom=Math.min(387,y);
      if(bottom>tail){rect(x-5,tail,10,bottom-tail,rgb(hue,active?.96:.62));rect(x-1,tail,2,bottom-tail,'white');rect(x-7,tail,14,3,rgb(hue));}
    }
    if(y<17||y>380)continue;
    arrow(ctx,x,y+2,18,n.lane,'#090f1c',ax,ay);arrow(ctx,x,y,16,n.lane,rgb(hue),ax,ay);
  }
  for(let l=0;l<4;l++){
    const f=Math.min(1,Math.max(0,(flash[l]-now)*.0037));if(!f)continue;
    ctx.beginPath();const radius=17+(1-f)*13;ctx.ellipse((l+.5)*col,strike,radius*ax,radius*ay,0,0,Math.PI*2);
    ctx.strokeStyle=rgb(tint[l],f);ctx.lineWidth=1+3*f;ctx.stroke();
    rect(l*col+2,382,col-4,3,rgb(tint[l],f*.7));
  }
}
