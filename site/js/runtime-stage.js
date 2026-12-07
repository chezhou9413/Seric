//封装真实 seric-web（WebAssembly + WebGL 2）运行时舞台：渲染、自适配视角、骨骼/线框叠加、选图与物理交互。
import { loadSericPlayer } from '../vendor/seric-web/src/index.js';

const WASM_URL = new URL('../vendor/seric-web/seric_ffi.wasm', import.meta.url);
let wasmModulePromise = null;

//全局只编译一次 seric_ffi.wasm，后续切换所有角色瞬间复用。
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
    this.overlay = overlayCanvas;
    this.ctx2d = overlayCanvas ? overlayCanvas.getContext('2d') : null;
    this.options = options;

    this.player = null;
    this.demo = null;
    this.detachPick = null;
    this.loadToken = 0;

    this.playing = true;
    this.loop = true;
    this.speed = 1.0;
    this.wind = 0;
    this.gravity = 1.0;
    this.gustWind = 0;
    this.pointerWind = 0;

    this.showBones = Boolean(options.showBones);
    this.showWireframe = Boolean(options.showWireframe);
    this.showBounds = Boolean(options.showBounds);

    this.zoom = 1;
    this.panX = 0;
    this.panY = 0;
    this.drag = null;

    this.rafId = 0;
    this.lastTime = 0;
    this.inView = true;
    this.fpsSmooth = 60;
    this.lastSolveMs = 0;
    this.lastTelemetryTick = 0;

    this._bindInteractions();
    this._bindObservers();
  }

  //加载指定 .srb 角色包并自动计算完整动作包围盒视角。
  async loadDemo(demo) {
    const token = ++this.loadToken;
    this.options.onLoading?.(true);
    try {
      const wasm = await getSharedWasmModule();
      const player = await loadSericPlayer(demo.url, { wasm });
      if (token !== this.loadToken) {
        player.dispose();
        return null;
      }
      this._releasePlayer();
      this.player = player;
      this.demo = demo;
      this.wind = 0;
      this.gravity = 1.0;
      this.gustWind = 0;
      this.pointerWind = 0;

      const animIdx = Math.min(demo.defaultAnim ?? 0, Math.max(0, player.skeleton.animations.length - 1));
      if (player.skeleton.animations.length > 0) {
        player.setAnimation(animIdx, this.loop);
      }
      player.setPhysics(true, 0, 1.0);
      this.detachPick = player.bindSlotPicking(this.canvas, (name, hits) => {
        this.options.onPick?.(name, hits, player);
        this.renderOnce();
      });

      this.fitToAnimation(demo.fitPadding ?? 0.78);
      this.options.onLoaded?.(player, demo);
      this.lastTime = performance.now();
      this._ensureLoop();
      return player;
    } finally {
      if (token === this.loadToken) this.options.onLoading?.(false);
    }
  }

  //采样动画多时刻顶点并集，避免跳跃或技能特效画面边缘被裁切。
  fitToAnimation(padding = 0.78) {
    if (!this.player) return;
    const w = this.canvas.clientWidth || 640;
    const h = this.canvas.clientHeight || 420;
    const anim = this.player.skeleton.animations[this.player.animIndex];
    const duration = anim?.duration || 0;
    const savedTime = this.player.time;
    const samples = duration > 0 ? [0, 0.2, 0.4, 0.6, 0.8] : [0];

    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const ratio of samples) {
      this.player.evaluate(duration * ratio);
      const v = this.player.frame().vertices;
      for (let i = 0; i < v.length; i += 8) {
        const x = v[i], y = v[i + 1];
        if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
    this.player.evaluate(savedTime);
    if (Number.isFinite(minX) && maxX > minX && maxY > minY) {
      const spanX = Math.max(1, maxX - minX);
      const spanY = Math.max(1, maxY - minY);
      this.zoom = Math.min(w / spanX, h / spanY) * padding;
      this.panX = -(minX + maxX) * 0.5 * this.zoom;
      this.panY = (minY + maxY) * 0.5 * this.zoom;
    } else {
      this.zoom = 1;
      this.panX = 0;
      this.panY = 0;
    }
    this.renderOnce();
  }

  playAnimation(indexOrName, mixDuration = 0.2) {
    if (!this.player) return;
    const idx = typeof indexOrName === 'number'
      ? indexOrName
      : this.player.skeleton.animations.findIndex(a => a.name === indexOrName);
    if (idx < 0) return;
    this.player.setTrack(0, idx, this.loop, 1, mixDuration);
    this.player.animIndex = idx;
    this.player.looping = this.loop;
    this.renderOnce();
  }

  setSkins(indices) {
    if (!this.player) return;
    this.player.setSkins(indices);
    this.renderOnce();
  }

  setPlaying(flag) {
    this.playing = flag;
    this.lastTime = performance.now();
    this._ensureLoop();
  }

  setLoop(flag) {
    this.loop = flag;
    if (this.player) this.player.looping = flag;
  }

  scrubNormalized(ratio) {
    if (!this.player) return;
    const dur = this.player.skeleton.animations[this.player.animIndex]?.duration || 0;
    this.player.evaluate(Math.max(0, Math.min(1, ratio)) * dur);
    this.renderOnce();
  }

  setPhysicsParams(wind, gravity) {
    this.wind = wind;
    this.gravity = gravity;
    this._applyPhysics();
  }

  //施加一次自然衰减的阵风脉冲，直观演示实时物理响应。
  triggerGust(strength = 26) {
    this.gustWind = strength * (Math.random() > 0.35 ? 1 : -1);
    this._ensureLoop();
  }

  resetPhysics() {
    this.gustWind = 0;
    this.pointerWind = 0;
    this.player?.resetPhysics();
    this.renderOnce();
  }

  setOverlayOptions({ showBones, showWireframe, showBounds }) {
    if (showBones !== undefined) this.showBones = showBones;
    if (showWireframe !== undefined) this.showWireframe = showWireframe;
    if (showBounds !== undefined) this.showBounds = showBounds;
    this.renderOnce();
  }

  _applyPhysics() {
    if (!this.player) return;
    const totalWind = this.wind + this.gustWind + this.pointerWind;
    this.player.setPhysics(true, totalWind, this.gravity);
  }

  renderOnce() {
    if (!this.player) return;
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
    const originX = w * 0.5 + this.panX * dpr;
    const originY = h * 0.5 + this.panY * dpr;
    const scale = this.zoom * dpr;

    const t0 = performance.now();
    this.player.render(this.canvas, originX, originY, scale);
    const frame = this.player.frame();
    this.lastSolveMs = performance.now() - t0;

    if (this.ctx2d) {
      this._drawOverlay(frame, originX, originY, scale, dpr);
    }
    this._emitTelemetry(frame);
  }

  //使用 WASM 返回的实时世界矩阵与变形顶点绘制骨骼、线框和挂点。
  _drawOverlay(frame, ox, oy, scale, dpr) {
    const ctx = this.ctx2d;
    ctx.clearRect(0, 0, this.overlay.width, this.overlay.height);
    if (!this.showWireframe && !this.showBones && !this.showBounds) return;

    if (this.showWireframe) {
      const v = frame.vertices;
      const idx = frame.indices;
      ctx.save();
      ctx.strokeStyle = 'rgba(56, 198, 244, 0.42)';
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
      const bones = this.player.skeleton.bones || [];
      ctx.save();
      for (let i = 0; i < bones.length; i++) {
        const m = this.player.getBoneTransform(i);
        if (!m) continue;
        const sx = ox + m.x * scale;
        const sy = oy - m.y * scale;
        const len = Math.max(10, Number(bones[i].length) || 18);
        const ex = ox + (m.a * len + m.x) * scale;
        const ey = oy - (m.c * len + m.y) * scale;
        const dx = ex - sx, dy = ey - sy;
        const dist = Math.hypot(dx, dy);

        if (dist > 3 * dpr) {
          const nx = -dy / dist, ny = dx / dist;
          const w = Math.min(5.5 * dpr, dist * 0.16);
          const mx = sx + dx * 0.22, my = sy + dy * 0.22;
          ctx.beginPath();
          ctx.moveTo(sx, sy);
          ctx.lineTo(mx + nx * w, my + ny * w);
          ctx.lineTo(ex, ey);
          ctx.lineTo(mx - nx * w, my - ny * w);
          ctx.closePath();
          ctx.fillStyle = 'rgba(242, 178, 73, 0.26)';
          ctx.strokeStyle = 'rgba(242, 178, 73, 0.92)';
          ctx.lineWidth = 1.2 * dpr;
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
      const slots = this.player.skeleton.slots || [];
      ctx.save();
      ctx.lineWidth = 1.4 * dpr;
      for (let i = 0; i < slots.length; i++) {
        const poly = this.player.getBoundingBoxWorld(i);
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
        const pt = this.player.getPointWorld(i);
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

  _emitTelemetry(frame) {
    const now = performance.now();
    if (now - this.lastTelemetryTick < 110) return;
    this.lastTelemetryTick = now;
    const anim = this.player.skeleton.animations[this.player.animIndex];
    this.options.onTelemetry?.({
      fps: Math.round(this.fpsSmooth),
      bones: this.player.skeleton.bones?.length || 0,
      vertices: Math.floor(frame.vertices.length / 8),
      triangles: Math.floor(frame.indices.length / 3),
      draws: Math.floor(frame.commands.length / 4),
      solveMs: this.lastSolveMs,
      time: this.player.time,
      duration: anim?.duration || 0,
      srbSize: this.demo?.srbSize || '',
    });
  }

  _ensureLoop() {
    if (this.rafId || !this.inView) return;
    this.lastTime = performance.now();
    this.rafId = requestAnimationFrame(this._tick);
  }

  _tick = (now) => {
    this.rafId = 0;
    if (!this.player || !this.inView) return;
    const rawDt = Math.min(Math.max((now - this.lastTime) / 1000, 0), 0.08);
    this.lastTime = now;
    if (rawDt > 0.001) {
      this.fpsSmooth = this.fpsSmooth * 0.9 + (1 / rawDt) * 0.1;
    }

    //阵风与鼠标拂风指数衰减，保持柔和物理反馈。
    const decay = Math.exp(-rawDt * 2.4);
    this.gustWind *= decay;
    this.pointerWind *= Math.exp(-rawDt * 5.0);
    if (Math.abs(this.gustWind) < 0.05) this.gustWind = 0;
    if (Math.abs(this.pointerWind) < 0.05) this.pointerWind = 0;

    if (this.playing) {
      this._applyPhysics();
      this.player.update(rawDt * this.speed);
      const events = this.player.events();
      if (events.length) this.options.onEvents?.(events);
      this.renderOnce();
      this.rafId = requestAnimationFrame(this._tick);
    } else if (Math.abs(this.gustWind) > 0 || Math.abs(this.pointerWind) > 0) {
      this._applyPhysics();
      this.player.update(0);
      this.renderOnce();
      this.rafId = requestAnimationFrame(this._tick);
    }
  };

  _bindInteractions() {
    const cv = this.canvas;
    cv.style.touchAction = 'none';
    let lastPointerX = 0;

    cv.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      cv.setPointerCapture(e.pointerId);
      this.drag = { x: e.clientX, y: e.clientY, moved: false };
    });

    cv.addEventListener('pointermove', (e) => {
      if (this.drag) {
        const dx = e.clientX - this.drag.x;
        const dy = e.clientY - this.drag.y;
        if (Math.hypot(dx, dy) > 3) this.drag.moved = true;
        this.panX += dx;
        this.panY += dy;
        this.drag.x = e.clientX;
        this.drag.y = e.clientY;
        this.renderOnce();
        return;
      }
      if (this.options.pointerWind && this.demo?.hasPhysics) {
        const vx = e.clientX - lastPointerX;
        if (Math.abs(vx) < 80) {
          this.pointerWind = Math.max(-22, Math.min(22, this.pointerWind + vx * 0.45));
        }
      }
      lastPointerX = e.clientX;
    });

    cv.addEventListener('lostpointercapture', () => {
      this.drag = null;
    });

    cv.addEventListener('dblclick', () => {
      this.fitToAnimation(this.demo?.fitPadding ?? 0.78);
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

  _releasePlayer() {
    if (this.detachPick) {
      this.detachPick();
      this.detachPick = null;
    }
    if (this.player) {
      this.player.dispose();
      this.player = null;
    }
  }

  dispose() {
    if (this.rafId) cancelAnimationFrame(this.rafId);
    this.resizeObserver?.disconnect();
    this.intersectionObserver?.disconnect();
    this._releasePlayer();
  }
}
