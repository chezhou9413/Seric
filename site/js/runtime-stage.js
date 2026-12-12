//封装真实 seric-web（WebAssembly + WebGL 2）单角色与双人同台同步渲染、视角自适配、骨骼/线框叠加与像素级点图。
import { loadDemoActors } from './demo-player.js';
import { WireframeGlRenderer } from './wireframe-gl.js';

//统一管理演示舞台的播放、取景和拾取。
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
    this.wireGl = null;

    this.zoom = 1;
    this.panX = 0;
    this.panY = 0;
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
      const players = await loadDemoActors(preset.actors);
      if (token !== this.loadToken) {
        for (const player of players) player.dispose();
        return null;
      }

      this._releaseActors();
      this.lastTelemetryTick = -Infinity;
      this.actors = players.map((player, index) => ({ player, meta: preset.actors[index], offsetX: 0 }));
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
    } catch (error) {
      if (token !== this.loadToken) return null;
      throw error;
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

    //同一段动作只采样一次，窗口缩放时直接复用原画坐标的边界。
    const boundsList = this.actors.map(entry => {
      const { player } = entry;
      const key = player.animIndex + '/' + player.activeSkins.join(',');
      if (entry.boundsKey !== key) {
        entry.bounds = this._measureActorBounds(player);
        entry.boundsKey = key;
      }
      return entry.bounds;
    });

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

  //覆盖整个动作周期，避免漏掉挥斩或起跳的最高点。
  _measureActorBounds(player) {
    const anim = player.skeleton.animations[player.animIndex];
    const duration = anim?.duration || 0;
    const savedTime = player.time;
    const samples = duration > 0
      ? Array.from({ length: 13 }, (_, index) => duration * index / 12)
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

  //切换动作后按照整段轨迹重新取景。
  playAnimation(name) {
    for (const { player } of this.actors) player.playAnimation(name, this.loop, 0);
    this.lastTelemetryTick = -Infinity;
    this.fitToStage(this.preset.fitPadding);
  }

  //变更播放状态时重置帧间隔。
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
    this.lastTelemetryTick = -Infinity;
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

  //使用 WebGL 2 GL_LINES 绘制去重三角线框，再用 2D 层绘制少量骨骼箭头与挂点。
  _drawOverlay(renderItems, scale, dpr) {
    const ctx = this.ctx2d;
    ctx.clearRect(0, 0, this.overlay.width, this.overlay.height);
    if (!this.showWireframe && !this.showBones && !this.showBounds) return;

    if (this.showWireframe) {
      this.wireGl ??= new WireframeGlRenderer();
      if (this.wireGl.render(renderItems, this.overlay.width, this.overlay.height, scale)) {
        ctx.drawImage(this.wireGl.canvas, 0, 0);
      }
    }

    if (!this.showBones && !this.showBounds) return;

    for (const { entry, ox, oy } of renderItems) {
      const player = entry.player;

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

  //切换分页时暂停或恢复渲染循环，重新显示后按新尺寸取景。
  setActive(visible) {
    this.inView = Boolean(visible);
    if (!this.inView) {
      if (this.rafId) {
        cancelAnimationFrame(this.rafId);
        this.rafId = 0;
      }
      return;
    }
    requestAnimationFrame(() => {
      if (!this.inView) return;
      if (this.actors.length) {
        this.fitToStage(this.preset?.fitPadding ?? 0.80);
      }
      this.lastTime = performance.now();
      this._ensureLoop();
    });
  }

  //取景尺寸随容器改变，在视口外暂停渲染。
  _bindObservers() {
    this.resizeObserver = new ResizeObserver(() => {
      if (this.inView && this.canvas.clientWidth && this.actors.length) this.fitToStage(this.preset.fitPadding);
    });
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
    ++this.loadToken;
    if (this.rafId) cancelAnimationFrame(this.rafId);
    this.resizeObserver?.disconnect();
    this.intersectionObserver?.disconnect();
    this.wireGl?.dispose();
    this.wireGl = null;
    this._releaseActors();
  }
}
