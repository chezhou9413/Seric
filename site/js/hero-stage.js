import { loadPortrait, paintPortrait, view } from './portrait.js';
import { initDialogue } from './dialogue.js';

//把网页坐标投回立绘原稿，眼神、触摸与星光使用同一坐标系。
function localPoint(event, rect) {
  return {
    x: (event.clientX - rect.left) * view.w / rect.width - view.x,
    y: (event.clientY - rect.top) * view.h / rect.height - view.y,
  };
}

//避开背景空白区域，区分头发、发饰、两边脸颊和衣领。
function region({ x, y }) {
  if (x > 694 && x < 1010 && y > 70 && y < 460) return 'knot';
  if (((x - 492) / 308) ** 2 + ((y - 285) / 294) ** 2 < 1) {
    if (y < 337 || x < 336 || x > 691) return 'pat';
    return x < 515 ? 'left' : 'right';
  }
  if (x > 756 && x < 1110 && y > 396 && y < 867) return 'pat';
  if (x > 155 && x < 884 && y > 650) return 'coat';
  return '';
}

//控制眨眼、视线、跟随动作和局部点击，离开首屏时停止绘制。
export function initHeroStage(getLang) {
  const canvas = document.getElementById('hero-canvas');
  const ctx = canvas.getContext('2d');
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const lifetime = new AbortController();
  const { signal } = lifetime;
  let art, rect, frame = 0, visible = false, inView = false, loading = false;
  let targetX = 0, targetY = 0, gazeX = 0, gazeY = 0, lookX = 0, lookY = 0;
  let hair = 0, hairSpeed = 0;
  let last = 0, blinkAt = 2.1, seconds = 0, drag, petUntil = 0;
  let reaction = { mood: '', start: -10, duration: 0 };
  const dialogue = initDialogue(getLang, (mood, touch, duration) => {
    reaction = { mood, touch, duration, start: seconds };
    schedule();
  }, signal);

  //仅在布局或滚动变化时更新坐标，限制高分屏的实际像素数。
  function measure() {
    rect = canvas.getBoundingClientRect();
    if (!rect.width) return;
    const w = Math.min(view.w, Math.round(rect.width * devicePixelRatio));
    if (canvas.width !== w) {
      canvas.width = w;
      canvas.height = Math.round(w * view.h / view.w);
    }
    schedule();
  }

  //眼珠先到，头部和发梢再跟上。离开页面时视线回正。
  function follow(event) {
    if (!visible || !inView || !rect?.width || !event.isPrimary) return;
    const p = localPoint(event, rect);
    const x = (p.x - 510) / 490, y = (p.y - 390) / 460;
    const distance = Math.max(1, Math.hypot(x, y));
    targetX = x / distance;
    targetY = y / distance;
    if (event.target === canvas) canvas.style.cursor = region(p) ? 'pointer' : 'auto';
    if (drag && drag.id === event.pointerId && region(p) === 'pat') {
      drag.travel += Math.hypot(p.x - drag.x, p.y - drag.y);
      drag.x = p.x;
      drag.y = p.y;
      if (drag.travel > 36) {
        petUntil = seconds + .5;
        drag.travel = 0;
        if (seconds - reaction.start > 1.15) dialogue.say('pat', p);
      }
    }
    schedule();
  }

  //同时清理触摸和桌面指针的跟随状态。
  function reset() {
    drag = null;
    targetX = targetY = 0;
    schedule();
  }
  window.addEventListener('pointermove', follow, { passive: true, signal });
  document.documentElement.addEventListener('pointerleave', reset, { signal });
  window.addEventListener('blur', reset, { signal });
  window.addEventListener('scroll', measure, { signal, passive: true });
  canvas.addEventListener('pointerdown', event => {
    if (!event.isPrimary || event.button !== 0) return;
    follow(event);
    const point = localPoint(event, rect);
    const key = region(point);
    if (!key) return;
    if (key === 'pat') {
      drag = { id: event.pointerId, ...point, travel: 0 };
      canvas.setPointerCapture(event.pointerId);
    }
    dialogue.say(key, point);
  }, { signal });
  window.addEventListener('pointerup', event => {
    if (event.pointerId === drag?.id) drag = null;
    if (event.pointerType !== 'mouse') reset();
  }, { signal });
  window.addEventListener('pointercancel', reset, { signal });
  canvas.addEventListener('keydown', event => {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      if (!event.repeat) dialogue.say('pat', { x: 450, y: 160 });
    }
  }, { signal });

  //闭眼时间短于睁眼时间，偶尔连续眨两次。
  function blinkAmount() {
    const t = seconds - blinkAt;
    if (t < 0) return 0;
    if (t > .175) {
      blinkAt = seconds + (Math.random() < .12 ? .16 : 2.4 + Math.random() * 3);
      return 0;
    }
    return Math.min(1, t / .045, (.175 - t) / .074);
  }

  //交互期间提高刷新频率，静止时降低绘制频率。
  function draw(now) {
    frame = 0;
    const active = seconds - reaction.start < 2.6 || Math.abs(targetX - lookX) + Math.abs(targetY - lookY) > .015;
    if (now - last < (active ? 15 : 32)) return schedule();
    const dt = Math.min(.06, (now - last) / 1000);
    seconds += dt;
    last = now;
    const ease = 1 - Math.exp(-dt * 18), slow = 1 - Math.exp(-dt * 5);
    gazeX += (targetX - gazeX) * ease;
    gazeY += (targetY - gazeY) * ease;
    lookX += (targetX - lookX) * slow;
    lookY += (targetY - lookY) * slow;
    const age = seconds - reaction.start, mood = reaction.mood;
    const pet = seconds < petUntil;
    const hold = mood === 'happy' || mood === 'soft' ? 1.05 : .54;
    const expression = pet ? 'happy' : age < hold ? mood : '';
    const blink = expression === 'soft' ? 1 : reduced.matches ? 0 : blinkAmount();
    const wave = Math.sin(seconds * 1.68);
    const bob = pet ? .8 : Math.sin(Math.min(1, age / hold) * Math.PI);
    const lean = mood === 'right' ? .088 : mood === 'left' ? -.08 : -.045;
    const motion = reduced.matches ? 0 : 1;
    const tilt = .014 * wave + .043 * lookX + (pet ? .06 * gazeX : lean * bob);
    //马尾在转头时略微滞后，停下后再自然回摆。
    const rest = .015 * Math.sin(seconds * 1.68 - .85) - .55 * tilt;
    hairSpeed += (58 * (rest - hair) - 6.8 * hairSpeed) * dt;
    hair += hairSpeed * dt;
    const syllable = Math.sin(age * 21 + Math.sin(age * 7));
    paintPortrait(ctx, art, {
      gazeX, gazeY, blink, expression, age,
      touch: motion && reaction.touch,
      mouth: motion && age < reaction.duration && syllable > 0 ? syllable : 0,
      breath: motion * 4 * wave,
      body: motion * (.007 * Math.sin(seconds * 1.17) + .009 * lookX),
      tilt: motion * tilt,
      nod: motion * (6 * lookY + (mood === 'surprise' ? -13 : 11) * bob),
      shift: motion * 7 * lookX,
      hair: motion * hair,
    });
    if (!reduced.matches || active || pet) schedule();
  }

  //最多保留一个待绘制帧，后台标签和其他栏目不占用动画循环。
  function schedule() {
    if (visible && inView && art && !document.hidden && !frame) frame = requestAnimationFrame(draw);
  }

  //首页可见时才开始解码立绘，路由切换保留原有素材。
  function sync() {
    if (!visible || !inView || document.hidden) {
      cancelAnimationFrame(frame);
      frame = 0;
      reset();
      return;
    }
    measure();
    if (!art && !loading) {
      loading = true;
      loadPortrait().then(images => {
        art = images;
        schedule();
      }).catch(error => {
        console.error('互动立绘加载失败', error);
        document.getElementById('art-error').hidden = false;
      });
    }
  }
  const observer = new IntersectionObserver(([entry]) => {
    inView = entry.isIntersecting;
    sync();
  });
  observer.observe(canvas);
  const size = new ResizeObserver(measure);
  size.observe(canvas);
  document.addEventListener('visibilitychange', sync, { signal });
  reduced.addEventListener('change', schedule, { signal });

  return {
    setVisible(show) { visible = show; sync(); },
    refreshLocale: dialogue.refreshLocale,
    dispose() {
      visible = false;
      cancelAnimationFrame(frame);
      observer.disconnect();
      size.disconnect();
      lifetime.abort();
    },
  };
}
