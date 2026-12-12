//原画坐标固定。各部件绕自己的关节旋转，画布只做等比缩放。
export const view = { w: 1400, h: 1270, x: 68, y: 58 };
const eyes = [
  { x: 420, y: 400, sx: 111, sy: 131, lid: new Path2D('M373 405 Q395 383 427 388 Q448 390 457 404 Q444 415 406 418 Q385 420 373 405Z') },
  { x: 596, y: 379, sx: 283, sy: 115, lid: new Path2D('M557 392 Q584 357 642 369 Q635 392 607 395 Q579 398 557 392Z') },
];
const rear = new Path2D('M755 0 H1254 V1254 H520 V748 L706 538 L717 409 L726 290 Z');
const front = new Path2D('M144 0 H772 L755 295 L739 398 L712 564 L691 740 L486 932 H144 Z');
const neck = new Path2D('M437 531 L614 528 L605 659 L444 650Z');
const heart = new Path2D('M0 12 C-27 -6 -9 -19 0 -8 C9 -19 27 -6 0 12Z');
const star = new Path2D('M0 -18 Q2 -2 13 0 Q2 2 0 18 Q-2 2 -13 0 Q-2 -2 0 -18Z');

//等所有表情解码完再显示，避免第一次眨眼时出现空帧。
export async function loadPortrait() {
  const art = {};
  await Promise.all(['coat', 'neck', 'head', 'blink', 'smile', 'surprise'].map(async name => {
    const image = new Image();
    image.src = new URL('../assets/character/' + name + '.webp', import.meta.url).href;
    await image.decode();
    art[name] = image;
  }));
  return art;
}

//以关节为原点应用局部转角。
function turn(c, x, y, angle) {
  c.translate(x, y);
  c.rotate(angle);
  c.translate(-x, -y);
}

//虹膜只在原画眼睑内移动，上睑的投影保持在眼睛上方。
function gaze(c, art, eye, dx, dy) {
  const { x, y, sx, sy, lid } = eye;
  c.save();
  c.clip(lid);
  c.fillStyle = '#fffcfc';
  c.fillRect(x - 55, y - 30, 115, 60);
  c.save();
  const ix = x + dx * 10, iy = y + dy * 4;
  c.beginPath();
  c.arc(ix, iy, 25.8, 0, 2 * Math.PI);
  c.clip();
  c.drawImage(art.surprise, sx - 27, sy - 27, 54, 54, ix - 26, iy - 26, 52, 52);
  c.restore();
  const shade = c.createLinearGradient(x, y - 16, x + 3, y + 6);
  shade.addColorStop(0, 'rgba(54,20,43,.53)');
  shade.addColorStop(1, 'rgba(77,43,69,0)');
  c.fillStyle = shade;
  c.fillRect(x - 55, y - 30, 115, 60);
  c.restore();
}

//在局部覆盖画师绘制的表情，保留发丝、耳坠和轮廓线。
function cel(c, image, top, cx, cy, rx, ry, alpha = 1) {
  c.save();
  c.globalAlpha = alpha;
  c.beginPath();
  c.ellipse(cx, cy, rx, ry, -0.1, 0, 2 * Math.PI);
  c.clip();
  c.drawImage(image, 312, top);
  c.restore();
}

//按音节打开唇线，用笑脸素材补出嘴里的细节，嘴角始终对准原稿。
function speak(c, art, amount) {
  c.save();
  c.beginPath();
  c.moveTo(487, 520);
  c.quadraticCurveTo(524, 525, 571, 511);
  c.bezierCurveTo(551, 527 + amount * 23, 506, 527 + amount * 22, 487, 520);
  c.closePath();
  c.strokeStyle = '#702635';
  c.lineWidth = 2;
  c.stroke();
  c.clip();
  c.drawImage(art.smile, 312, 318);
  c.restore();
}

//说话口型和眼睑独立计时，单眼眨动时另一只眼仍能跟随。
function face(c, art, pose) {
  const { expression, blink, mouth, gazeX, gazeY } = pose;
  if (expression === 'surprise') {
    cel(c, art.surprise, 264, 510, 378, 188, 105);
    cel(c, art.surprise, 264, 528, 527, 54, 36);
    return;
  }
  const happy = expression === 'happy';
  eyes.forEach((eye, i) => {
    const closed = happy || expression === (i ? 'right' : 'left');
    const amount = closed ? 1 : blink;
    if (amount < 1 && Math.hypot(gazeX, gazeY) > .02) gaze(c, art, eye, gazeX, gazeY);
    if (amount > 0) cel(c, happy ? art.smile : art.blink, 318, eye.x - (i ? -8 : 8), eye.y, 82, 46, amount);
  });
  if (happy) cel(c, art.smile, 318, 529, 523, 59, 39);
  else if (mouth) speak(c, art, mouth);
}

//浮起的心形和星光都从触碰处发出。
function glints(c, pose) {
  const { age, touch, expression } = pose;
  if (!touch || age > 1.15) return;
  c.save();
  const love = expression === 'happy';
  for (let i = 0; i < 5; i++) {
    const t = (age - i * 0.064) / 0.86;
    if (t <= 0 || t >= 1) continue;
    c.save();
    c.translate(touch.x + Math.sin(i * 4) * (30 + 82 * t), touch.y - 24 - 144 * t);
    c.rotate(Math.sin(i * 3 + t) * .38);
    const k = Math.sin(t * Math.PI) ** 0.6 * (i % 2 ? 0.75 : 1.25);
    c.scale(k, k);
    c.globalAlpha = Math.min(1, (1 - t) * 4);
    c.lineWidth = 3;
    c.strokeStyle = '#fff';
    c.fillStyle = love ? '#f2637b' : '#ffca51';
    c.stroke(love ? heart : star);
    c.fill(love ? heart : star);
    c.restore();
  }
  c.restore();
}

//后发跟随头部但有独立的摆动，领口压在脖子前，鬓发再盖住衣肩。
export function paintPortrait(c, art, pose) {
  const scale = c.canvas.width / view.w;
  c.setTransform(scale, 0, 0, scale, 0, 0);
  c.clearRect(0, 0, view.w, view.h + 1);
  c.translate(view.x, view.y);
  c.save();
  c.translate(0, pose.breath);
  turn(c, 540, 1130, pose.body);
  //头部两层始终使用同一枢轴。
  const head = () => {
    c.translate(pose.shift, pose.nod);
    turn(c, 524, 563, pose.tilt);
  };
  c.save();
  head();
  turn(c, 750, 287, pose.hair);
  c.clip(rear);
  c.drawImage(art.head, 144, 0);
  c.restore();
  c.save();
  c.clip(neck);
  c.fillStyle = '#e7b3ac';
  c.fillRect(430, 520, 190, 150);
  //下颌以下使用原稿阴影，转头时不露出原来的下颌描线。
  c.clip(new Path2D('M434 563 Q487 603 541 614 Q559 612 614 565 L614 688 H434Z'));
  c.drawImage(art.neck, 409, 505);
  c.restore();
  c.drawImage(art.coat, 0, 580);
  head();
  c.clip(front);
  c.drawImage(art.head, 144, 0);
  face(c, art, pose);
  c.restore();
  glints(c, pose);
}
