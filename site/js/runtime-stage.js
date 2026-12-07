//封装真实 seric-web（WebAssembly + WebGL 2）单角色与双人同台同步渲染、视角自适配、骨骼/线框叠加与像素级点图。
import { loadSericPlayer } from '../vendor/seric-web/src/index.js';

const WASM_URL = new URL('../vendor/seric-web/seric_ffi.wasm', import.meta.url);
let wasmModulePromise = null;

//全局只编译一次 seric_ffi.wasm，单双角色切换时瞬间复用。
export function getSharedWasmModule() {
  if (!wasmModulePromise) {
    wasmModulePromise = (async () => {
      const res = await fetch(WASM_URL);
      if (!res.ok) throw new Error(`无法加载 WASM (${res.status})`);
      const bytes = await res.arrayBuffer();
      return WebAssembly.compile(bytes);
    })();
  }
  return wasmModulePromise;
}

export class SericStageController {
  constructor(canvas, overlayCanvas, options = {}) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this.overlay = overlayCanvas;
    this.ctx2d = overlayCanvas ? overlayCanvas.getContext('2d') : null;
    this.options = options;

    this.actors = [];
    this.preset = null;
    this.loadToken = 0;

    this.playing = true;
    this.loop = true;
    this.speed = 1.0;

    this.showBones = Boolean(options.showBones);
    this.showWireframe = Boolean(options.showWireframe);
    this.showBounds = Boolean(options.showBounds);

    this.zoom = 1;
    this.panX = 0;
    this.panY = 0;
    this.duetOffsetX = 0;
    this.drag = null;
    this.clickPress = null;

    this.rafId = 0;
    this.lastTime = 0;
    this.inView = true;
    this.fpsSmooth = 60;
    this.lastSolveMs = 0;
    this.lastTelemetryTick = 0;

    this._bindInteractions();
    this._bindObservers();
  }

  //加载预设（单角色或双人同台），统一对齐舞台底边并定位到指定起始时间。
  async loadPreset(preset) {
    const token = ++this.loadToken;
    this.options.onLoading?.(true);
    try {
      const wasm = await getSharedWasmModule();
      const loaded = await Promise.all(
        preset.actors.map(async (meta) => ({
          meta,
          player: await loadSericPlayer(meta.url, { wasm }),
          offsetX: 0,
        })),
      );
      if (token !== this.loadToken) {
        for (const item of loaded) item.player.dispose();
        return null;
      }

      this._releaseActors();
      this.actors = loaded;
      this.preset = preset;

      for (const item of this.actors) {
        const animIdx = this._resolveAnimIndex(item.player, preset.defaultAnim);
        if (animIdx >= 0) {
          item.player.setAnimation(animIdx, this.loop);
          if (preset.startTime > 0) {
            item.player.evaluate(preset.startTime);
          }
        }
      }

      this.fitToStage(preset.fitPadding ?? 0.80);
      this.options.onLoaded?.(this.actors, preset);
      this.lastTime = performance.now();
      this._ensureLoop();
      return this.actors;
    } finally {
      if (token === this.loadToken) this.options.onLoading?.(false);
    }
  }

  _resolveAnimIndex(player, indexOrName) {
    const anims = player.skeleton.animations || [];
    if (!anims.length) return -1;
    if (typeof indexOrName === 'number') {
      return Math.max(0, Math.min(indexOrName, anims.length - 1));
    }
    const found = anims.findIndex(a => a.name === indexOrName);
    return found >= 0 ? found : 0;
  }

  //计算单角色或双人并排舞台的精确包围盒，保持两人相同缩放与底边基线。
  fitToStage(padding = 0.80) {
    if (!this.actors.length) return;
    const w = this.canvas.clientWidth || 640;
    const h = this.canvas.clientHeight || 420;

    const boundsList = this.actors.map(({ player }) => this._measureActorBounds(player));

    if (this.actors.length === 2) {
      const leftB = boundsList[0];
      const rightB = boundsList[1];
      const leftW = Math.max(1, leftB.maxX - leftB.minX);
      const rightW = Math.max(1, rightB.maxX - rightB.minX);
      const avgW = (leftW + rightW) * 0.5;
      const gap = avgW * 0.56;

      this.actors[0].offsetX = -gap - (leftB.minX + leftB.maxX) * 0.5;
      this.actors[1].offsetX = gap - (rightB.minX + rightB.maxX) * 0.5;

      const minX = leftB.minX + this.actors[0].offsetX;
      const maxX = rightB.maxX + this.actors[1].offsetX;
      const minY = Math.min(leftB.minY, rightB.minY);
      const maxY = Math.max(leftB.maxY, rightB.maxY);

      this.zoom = Math.min(w / Math.max(1, maxX - minX), h / Math.max(1, maxY - minY)) * padding;
      this.panX = -(minX + maxX) * 0.5 * this.zoom;
      this.panY = (minY + maxY) * 0.5 * this.zoom;
    } else {
      const b = boundsList[0];
      this.actors[0].offsetX = 0;
      const spanX = Math.max(1, b.maxX - b.minX);
      const spanY = Math.max(1, b.maxY - b.minY);
      this.zoom = Math.min(w / spanX, h / spanY) * padding;
      this.panX = -(b.minX + b.maxX) * 0.5 * this.zoom;
      this.panY = (b.minY + b.maxY) * 0.5 * this.zoom;
    }
    this.renderOnce();
  }

  _measureActorBounds(player) {
    const anim = player.skeleton.animations[player.animIndex];
    const duration = anim?.duration || 0;
    const savedTime = player.time;
    const samples = duration > 0
      ? [savedTime, Math.min(duration, savedTime + 0.5), Math.min(duration, savedTime + 1.2)]
      : [0];

    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const t of samples) {
      player.evaluate(t);
      const v = player.frame().vertices;
      for (let i = 0; i < v.length; i += 8) {
        const x = v[i], y = v[i + 1];
        if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
    player.evaluate(savedTime);
    if (!Number.isFinite(minX)) return { minX: -120, maxX: 120, minY: -120, maxY: 120 };
    return { minX, maxX, minY, maxY };
  }

  //同步切换全部在场角色到同名动作，duet_reference 默认跳至轮唱精彩段落。
  playAnimation(indexOrName, mixDuration = 0.2, startTime = null) {
    if (!this.actors.length) return;
    for (const { player } of this.actors) {
      const idx = this._resolveAnimIndex(player, indexOrName);
      if (idx < 0) continue;
      if (startTime !== null && startTime > 0) {
        player.setAnimation(idx, this.loop);
        player.evaluate(startTime);
      } else {
        player.setTrack(0, idx, this.loop, 1, mixDuration);
        player.animIndex = idx;
        player.looping = this.loop;
      }
    }
    this.renderOnce();
  }

  setPlaying(flag) {
    this.playing = flag;
    this.lastTime = performance.now();
    this._ensureLoop();
  }

  setLoop(flag) {
    this.loop = flag;
    for (const { player } of this.actors) {
      player.looping = flag;
    }
  }

  scrubNormalized(ratio) {
    if (!this.actors.length) return;
    const clamped = Math.max(0, Math.min(1, ratio));
    for (const { player } of this.actors) {
      const dur = player.skeleton.animations[player.animIndex]?.duration || 0;
      player.evaluate(clamped * dur);
    }
    this.renderOnce();
  }

  jumpToTime(seconds) {
    for (const { player } of this.actors) {
      const dur = player.skeleton.animations[player.animIndex]?.duration || 0;
      player.evaluate(dur > 0 ? Math.min(Math.max(0, seconds), dur) : 0);
    }
    this.renderOnce();
  }

  setOverlayOptions({ showBones, showWireframe, showBounds }) {
    if (showBones !== undefined) this.showBones = showBones;
    if (showWireframe !== undefined) this.showWireframe = showWireframe;
    if (showBounds !== undefined) this.showBounds = showBounds;
    this.renderOnce();
  }

  renderOnce() {
    if (!this.actors.length) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(this.canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(this.canvas.clientHeight * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
      if (this.overlay) {
        this.overlay.width = w;
        this.overlay.height = h;
      }
    }

    const baseOx = w * 0.5 + this.panX * dpr;
    const baseOy = h * 0.5 + this.panY * dpr;
    const scale = this.zoom * dpr;

    this.ctx.clearRect(0, 0, w, h);
    const t0 = performance.now();
    const renderItems = [];
    for (const entry of this.actors) {
      const ox = baseOx + entry.offsetX * scale;
      entry.player.renderCanvas2D(this.ctx, ox, baseOy, scale);
      renderItems.push({ entry, frame: entry.player.frame(), ox, oy: baseOy });
    }
    this.lastSolveMs = performance.now() - t0;

    if (this.ctx2d) {
      this._drawOverlay(renderItems, scale, dpr);
    }
    this._emitTelemetry(renderItems);
  }

  //使用 WASM 输出的实时矩阵与变形顶点叠加绘制骨骼、线框和挂点。
  _drawOverlay(renderItems, scale, dpr) {
    const ctx = this.ctx2d;
    ctx.clearRect(0, 0, this.overlay.width, this.overlay.height);
    if (!this.showWireframe && !this.showBones && !this.showBounds) return;

    for (const { entry, frame, ox, oy } of renderItems) {
      const player = entry.player;

      if (this.showWireframe) {
        const v = frame.vertices;
        const idx = frame.indices;
        ctx.save();
        ctx.strokeStyle = 'rgba(56, 198, 244, 0.45)';
        ctx.lineWidth = Math.max(1, 0.9 * dpr);
        ctx.beginPath();
        for (let i = 0; i < idx.length; i += 3) {
          const a = idx[i] * 8, b = idx[i + 1] * 8, c = idx[i + 2] * 8;
          ctx.moveTo(ox + v[a] * scale, oy - v[a + 1] * scale);
          ctx.lineTo(ox + v[b] * scale, oy - v[b + 1] * scale);
          ctx.lineTo(ox + v[c] * scale, oy - v[c + 1] * scale);
          ctx.closePath();
        }
        ctx.stroke();
        ctx.restore();
      }

      if (this.showBones) {
        const bones = player.skeleton.bones || [];
        ctx.save();
        for (let i = 0; i < bones.length; i++) {
          const m = player.getBoneTransform(i);
          if (!m) continue;
          const sx = ox + m.x * scale;
          const sy = oy - m.y * scale;
          const len = Math.max(14, Number(bones[i].length) || 26);
          const ex = ox + (m.a * len + m.x) * scale;
          const ey = oy - (m.c * len + m.y) * scale;
          const dx = ex - sx, dy = ey - sy;
          const dist = Math.hypot(dx, dy);

          if (dist > 3 * dpr) {
            const nx = -dy / dist, ny = dx / dist;
            const bw = Math.min(6 * dpr, dist * 0.16);
            const mx = sx + dx * 0.22, my = sy + dy * 0.22;
            ctx.beginPath();
            ctx.moveTo(sx, sy);
            ctx.lineTo(mx + nx * bw, my + ny * bw);
            ctx.lineTo(ex, ey);
            ctx.lineTo(mx - nx * bw, my - ny * bw);
            ctx.closePath();
            ctx.fillStyle = 'rgba(242, 178, 73, 0.26)';
            ctx.strokeStyle = 'rgba(242, 178, 73, 0.94)';
            ctx.lineWidth = 1.25 * dpr;
            ctx.fill();
            ctx.stroke();
          }
          ctx.beginPath();
          ctx.arc(sx, sy, 3.2 * dpr, 0, Math.PI * 2);
          ctx.fillStyle = '#38c6f4';
          ctx.fill();
        }
        ctx.restore();
      }

      if (this.showBounds) {
        const slots = player.skeleton.slots || [];
        ctx.save();
        ctx.lineWidth = 1.4 * dpr;
        for (let i = 0; i < slots.length; i++) {
          const poly = player.getBoundingBoxWorld(i);
          if (poly && poly.length >= 6) {
            ctx.strokeStyle = '#45d483';
            ctx.beginPath();
            ctx.moveTo(ox + poly[0] * scale, oy - poly[1] * scale);
            for (let j = 2; j < poly.length; j += 2) {
              ctx.lineTo(ox + poly[j] * scale, oy - poly[j + 1] * scale);
            }
            ctx.closePath();
            ctx.stroke();
          }
          const pt = player.getPointWorld(i);
          if (pt) {
            const px = ox + pt.x * scale, py = oy - pt.y * scale;
            const arm = 6 * dpr;
            ctx.strokeStyle = '#f2b249';
            ctx.beginPath();
            ctx.moveTo(px - arm, py);
            ctx.lineTo(px + arm, py);
            ctx.moveTo(px, py - arm);
            ctx.lineTo(px, py + arm);
            ctx.stroke();
          }
        }
        ctx.restore();
      }
    }
  }

  _emitTelemetry(renderItems) {
    const now = performance.now();
    if (now - this.lastTelemetryTick < 110) return;
    this.lastTelemetryTick = now;

    let bones = 0, vertices = 0, triangles = 0, draws = 0;
    for (const { entry, frame } of renderItems) {
      bones += entry.player.skeleton.bones?.length || 0;
      vertices += Math.floor(frame.vertices.length / 8);
      triangles += Math.floor(frame.indices.length / 3);
      draws += Math.floor(frame.commands.length / 4);
    }
    const primary = this.actors[0]?.player;
    const anim = primary?.skeleton.animations[primary.animIndex];
    this.options.onTelemetry?.({
      fps: Math.round(this.fpsSmooth),
      bones,
      vertices,
      triangles,
      draws,
      solveMs: this.lastSolveMs,
      time: primary?.time || 0,
      duration: anim?.duration || 0,
      srbSize: this.preset?.srbSize || '',
    });
  }

  _ensureLoop() {
    if (this.rafId || !this.inView) return;
    this.lastTime = performance.now();
    this.rafId = requestAnimationFrame(this._tick);
  }

  _tick = (now) => {
    this.rafId = 0;
    if (!this.actors.length || !this.inView) return;
    const rawDt = Math.min(Math.max((now - this.lastTime) / 1000, 0), 0.08);
    this.lastTime = now;
    if (rawDt > 0.001) {
      this.fpsSmooth = this.fpsSmooth * 0.9 + (1 / rawDt) * 0.1;
    }

    if (this.playing) {
      const step = rawDt * this.speed;
      for (const { player } of this.actors) {
        player.update(step);
      }
      this.renderOnce();
      this.rafId = requestAnimationFrame(this._tick);
    }
  };

  //支持同台双角色的像素级透明穿透点图，Alt 单击可穿透重叠插槽。
  _handlePick(e) {
    if (!this.actors.length) return;
    let picked = null;
    for (let i = this.actors.length - 1; i >= 0; i--) {
      const entry = this.actors[i];
      const hits = entry.player.pickAtClient(this.canvas, e.clientX, e.clientY);
      if (hits.length) {
        const nextIdx = e.altKey
          ? (hits.indexOf(entry.player.highlightedSlot) + 1) % hits.length
          : 0;
        entry.player.highlightSlot(hits[nextIdx]);
        picked = { actor: entry.meta, name: entry.player.highlightedSlot, hits };
        for (const other of this.actors) {
          if (other !== entry) other.player.highlightSlot(null);
        }
        break;
      }
    }
    if (!picked) {
      for (const entry of this.actors) entry.player.highlightSlot(null);
    }
    this.options.onPick?.(picked);
    this.renderOnce();
  }

  _bindInteractions() {
    const cv = this.canvas;
    cv.style.touchAction = 'none';

    cv.addEventListener('pointerdown', (e) => {
      if (!e.isPrimary || e.button !== 0) return;
      cv.setPointerCapture(e.pointerId);
      this.drag = { x: e.clientX, y: e.clientY };
      this.clickPress = { id: e.pointerId, x: e.clientX, y: e.clientY };
    });

    cv.addEventListener('pointermove', (e) => {
      if (this.clickPress?.id === e.pointerId && Math.hypot(e.clientX - this.clickPress.x, e.clientY - this.clickPress.y) > 4) {
        this.clickPress = null;
      }
      if (!this.drag) return;
      this.panX += e.clientX - this.drag.x;
      this.panY += e.clientY - this.drag.y;
      this.drag.x = e.clientX;
      this.drag.y = e.clientY;
      this.renderOnce();
    });

    cv.addEventListener('pointerup', (e) => {
      const wasClick = this.clickPress?.id === e.pointerId && e.button === 0;
      this.clickPress = null;
      this.drag = null;
      if (wasClick) this._handlePick(e);
    });

    cv.addEventListener('pointercancel', () => {
      this.clickPress = null;
      this.drag = null;
    });

    cv.addEventListener('lostpointercapture', () => {
      this.drag = null;
    });

    cv.addEventListener('dblclick', () => {
      this.fitToStage(this.preset?.fitPadding ?? 0.80);
    });

    cv.addEventListener('wheel', (e) => {
      e.preventDefault();
      const nextZoom = Math.max(0.08, Math.min(12, this.zoom * (e.deltaY < 0 ? 1.12 : 1 / 1.12)));
      const factor = nextZoom / this.zoom;
      const rect = cv.getBoundingClientRect();
      const dx = e.clientX - rect.left - rect.width * 0.5;
      const dy = e.clientY - rect.top - rect.height * 0.5;
      this.panX = dx + (this.panX - dx) * factor;
      this.panY = dy + (this.panY - dy) * factor;
      this.zoom = nextZoom;
      this.renderOnce();
    }, { passive: false });
  }

  _bindObservers() {
    this.resizeObserver = new ResizeObserver(() => this.renderOnce());
    this.resizeObserver.observe(this.canvas);
    this.intersectionObserver = new IntersectionObserver((entries) => {
      this.inView = entries[0]?.isIntersecting ?? true;
      if (this.inView) this._ensureLoop();
      else if (this.rafId) {
        cancelAnimationFrame(this.rafId);
        this.rafId = 0;
      }
    }, { threshold: 0.05 });
    this.intersectionObserver.observe(this.canvas);
  }

  _releaseActors() {
    for (const entry of this.actors) {
      entry.player.dispose();
    }
    this.actors = [];
  }

  dispose() {
    if (this.rafId) cancelAnimationFrame(this.rafId);
    this.resizeObserver?.disconnect();
    this.intersectionObserver?.disconnect();
    this._releaseActors();
  }
}
