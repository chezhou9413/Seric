// 所有单位在这里转换。确认判定窗保持原样；仅推迟无输入时的自动结算。
export const settleLagMs = 35;
export const clamp = (v, min, max) => Math.min(max, Math.max(min, v));
const integerMs = value => clamp(Math.round(Number(value) || 0), -200, 200);
export const msSamples = (rate, ms) => Math.round(rate * ms / 1000);

export function eventTime(stamp, now, timeOrigin = 0) {
  if (!Number.isFinite(stamp) || stamp <= 0) return now;
  const time = stamp > 1e12 ? stamp - timeOrigin : stamp;
  return time < now - 2000 || time > now + 25 ? now : time;
}

// 映射浏览器单调事件时间到扬声器时间；支持没有输出时间戳的浏览器。
export function outputSeconds(audio, when, now = performance.now()) {
  const stamp = audio.getOutputTimestamp?.();
  if (Number.isFinite(stamp?.contextTime) && stamp.performanceTime > 0 &&
      stamp.performanceTime <= now + 30 && stamp.performanceTime >= now - 500) {
    return stamp.contextTime + (when - stamp.performanceTime) / 1000;
  }
  const seconds = value => Number.isFinite(value) ? clamp(value, 0, .5) : 0;
  return audio.currentTime + (when - now) / 1000 -
    seconds(audio.baseLatency) - seconds(audio.outputLatency);
}

export const inputSample = (songSeconds, rate, ms) =>
  Math.round(songSeconds * rate) - msSamples(rate, integerMs(ms));
export const visualSample = (songSeconds, rate, ms) =>
  Math.round(songSeconds * rate) + msSamples(rate, integerMs(ms));
export const settledThrough = (sample, rate) => sample - msSamples(rate, settleLagMs);

const median = values => {
  const ordered = [...values].sort((a,b) => a-b);
  const mid = ordered.length >> 1;
  return ordered.length % 2 ? ordered[mid] : (ordered[mid-1]+ordered[mid])/2;
};

export class TapCalibration {
  constructor(start, interval=.52, beats=18, warmup=2) {
    this.start=start; this.interval=interval; this.beats=beats; this.warmup=warmup;
    this.offsets=new Map();
  }
  add(time){
    const i=Math.round((time-this.start)/this.interval);
    const error=(time-(this.start+i*this.interval))*1000;
    if(i<this.warmup || i>=this.beats || this.offsets.has(i) || Math.abs(error)>200) return false;
    this.offsets.set(i,error);
    return true;
  }
  summary(){
    const samples=[...this.offsets.values()];
    if(samples.length<8)return {count:samples.length,offset:null};
    const center=median(samples);
    const mad=median(samples.map(x=>Math.abs(x-center)));
    const confidence=clamp(3*mad,35,95);
    const clean=samples.filter(x=>Math.abs(x-center)<=confidence);
    if(clean.length<8 || mad>55)return {count:clean.length,offset:null,mad:Math.round(mad)};
    return {count:clean.length,offset:integerMs(median(clean)),mad:Math.round(mad)};
  }
}
