const weights=[20,15,8,0];
export class Judge {
  constructor(notes,rate,onGrade=()=>{},holdDeferred=()=>false){
    this.notes=notes; this.state=new Uint8Array(notes.length); this.head=new Uint8Array(notes.length);
    this.count=[0,0,0,0]; this.held=[-1,-1,-1,-1]; this.onGrade=onGrade; this.holdDeferred=holdDeferred;
    this.tight=Math.round(rate*.045); this.middle=Math.round(rate*.09); this.wide=Math.round(rate*.14);
    this.first=0; this.combo=0; this.best=0; this.rated=0; this.points=0;
  }
  get accuracy(){return this.rated ? this.points/(20*this.rated) : 0;}
  get score(){return this.points*50;}
  press(lane,sample){
    this.tick(sample); if(this.held[lane]>=0)return;
    let nearest=-1, delta=this.wide+1;
    for(let i=this.first;i<this.notes.length&&this.notes[i].sample<=sample+this.wide;i++){
      const n=this.notes[i],d=Math.abs(n.sample-sample);
      if(!this.state[i]&&n.lane===lane&&d<delta){nearest=i;delta=d;}
    }
    if(nearest<0)return;
    const grade=delta<=this.tight?0:delta<=this.middle?1:2;
    const error=sample-this.notes[nearest].sample;
    if(!this.notes[nearest].end){this.finish(nearest,grade,error);return;}
    this.held[lane]=nearest;this.state[nearest]=1;this.head[nearest]=grade;
    this.onGrade(lane,grade,true,error,'head');
  }
  release(lane,sample){const i=this.held[lane];if(i>=0)this.finish(i,sample>=this.notes[i].end-this.wide?this.head[i]:3);}
  tick(sample){
    for(let i=this.first;i<this.notes.length&&this.notes[i].sample<=sample;i++){
      if(this.state[i]===0&&sample>this.notes[i].sample+this.wide)this.finish(i,3);
      else if(this.state[i]===1&&sample>=this.notes[i].end&&!this.holdDeferred(this.notes[i].lane))this.finish(i,this.head[i]);
    }
    while(this.first<this.notes.length&&this.state[this.first]===2)this.first++;
  }
  finish(i,grade,error=null){
    const phase=this.state[i]===1?'tail':'tap';
    const lane=this.notes[i].lane;if(this.held[lane]===i)this.held[lane]=-1;
    this.state[i]=2;this.count[grade]++;this.rated++;this.points+=weights[grade];
    this.combo=grade===3?0:this.combo+1;this.best=Math.max(this.best,this.combo);
    this.onGrade(lane,grade,false,error,phase);
  }
}
