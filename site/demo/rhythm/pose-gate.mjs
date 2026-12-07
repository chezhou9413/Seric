// A short click opens the performance pose without changing audio or judgement.
export class PlayerPoseGate {
  constructor(pulseSeconds=.22){this.pulseSeconds=pulseSeconds;this.reset();}
  reset(){this.until=-Infinity;}
  press(songSeconds){
    if(Number.isFinite(songSeconds)&&songSeconds>=0)this.until=Math.max(this.until,songSeconds+this.pulseSeconds);
  }
  active(songSeconds,realHold=false){
    return songSeconds>=0&&(realHold||songSeconds<this.until);
  }
}
