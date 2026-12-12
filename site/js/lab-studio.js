//模板预览与编辑器步骤共用一份动画实例，按需加载。
import { STAGE_PRESETS, ANIM_LABELS } from './demos-catalog.js';
import { SericStageController } from './runtime-stage.js';

const workflow = ['portrait', 'koi', 'leap', 'outfit'];

//绑定模板选择、动作、皮肤和时间轴。
export function initLabStudio(getLocalePack, getLang) {
  const actorsEl = document.getElementById('lab-actors');
  const canvas = document.getElementById('lab-canvas');
  const overlay = document.getElementById('lab-overlay');
  const loadingEl = document.getElementById('lab-loading');
  const playBtn = document.getElementById('lab-play');
  const scrubEl = document.getElementById('lab-scrub');
  const timeEl = document.getElementById('lab-time');
  const refitBtn = document.getElementById('lab-refit');

  const summaryEl = document.getElementById('lab-summary');
  const sourceEl = document.getElementById('lab-source');
  const animListEl = document.getElementById('lab-anims');
  const animCountEl = document.getElementById('lab-anim-count');
  const speedInput = document.getElementById('lab-speed');
  const speedOut = document.getElementById('lab-speed-out');

  const togBones = document.getElementById('lab-tog-bones');
  const togWire = document.getElementById('lab-tog-wire');
  const togBounds = document.getElementById('lab-tog-bounds');
  const togLoop = document.getElementById('lab-tog-loop');
  const pickBox = document.getElementById('lab-pick-box');
  const labTelEl = document.getElementById('lab-telemetry');

  let activePreset = STAGE_PRESETS[0];
  let currentActors = [];
  let lastPick = null;
  let lastTel = null;
  let scrubbing = false;
  let loaded = false;
  let page = 'demo';
  const inspector = document.querySelector('.lab-inspector');
  const steps = document.getElementById('steps');

  //编辑器页用制作步骤选择样例，演示页直接选择模板。
  const renderActors = () => {
    actorsEl.hidden = page === 'editor';
    actorsEl.replaceChildren();
    steps.replaceChildren();
    if (page === 'editor') {
      getLocalePack().editor.steps.forEach(([title, detail], index) => {
        const a = document.createElement('a');
        a.href = '#editor/' + workflow[index];
        if (workflow[index] === activePreset.id) a.setAttribute('aria-current', 'step');
        a.innerHTML = `<b>0${index + 1}</b><strong>${title}</strong><p>${detail}</p>`;
        steps.append(a);
      });
      return;
    }
    for (const preset of STAGE_PRESETS) {
      const info = preset[getLang()];
      const btn = document.createElement('a');
      btn.href = '#demo/' + preset.id;
      btn.className = 'actor-btn';
      btn.setAttribute('role', 'tab');
      btn.setAttribute('aria-selected', String(preset.id === activePreset.id));
      btn.innerHTML = `<span class="actor-btn-name">${info.name}</span><span class="actor-btn-tag">${info.tag}</span>`;
      actorsEl.appendChild(btn);
    }
    //直达后面的案例时让手机上的选中标签也可见。
    const selected = actorsEl.querySelector('[aria-selected=true]');
    actorsEl.scrollLeft += selected.getBoundingClientRect().left - actorsEl.getBoundingClientRect().left
      - (actorsEl.clientWidth - selected.clientWidth) / 2;
  };

  //显示与当前动画对应的文件名与操作说明。
  const renderMeta = () => {
    const lang = getLang();
    summaryEl.textContent = activePreset[lang].summary;
    sourceEl.textContent = activePreset[lang].source;
  };

  //从包内获取可用皮肤，切换时保持时间轴继续播放。
  const renderSkins = () => {
    const player = currentActors[0]?.player;
    const skins = player?.skeleton.skins ?? [];
    document.getElementById('lab-skin-section').hidden = skins.length < 2;
    const list = document.getElementById('lab-skins');
    list.replaceChildren();
    if (skins.length < 2) return;
    skins.forEach((skin, i) => {
      const button = document.createElement('button');
      button.className = 'chip-btn';
      button.textContent = getLang() === 'en' && activePreset.skins ? activePreset.skins[i] : skin.name;
      button.setAttribute('aria-pressed', String(player.activeSkins.includes(i)));
      button.addEventListener('click', () => {
        player.setSkins([i]);
        player.highlightSlot(null);
        lastPick = null;
        renderPickBox();
        for (const option of list.children) option.setAttribute('aria-pressed', String(option === button));
        stage.renderOnce();
      });
      list.append(button);
    });
  };

  //列出导出文件内的全部动作。
  const renderAnimations = () => {
    animListEl.innerHTML = '';
    const primary = currentActors[0]?.player;
    if (!primary) return;
    const lang = getLang();
    const anims = primary.skeleton.animations || [];
    animCountEl.textContent = `${anims.length}`;

    anims.forEach((anim, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'chip-btn';
      btn.setAttribute('aria-pressed', String(idx === primary.animIndex));
      btn.textContent = ANIM_LABELS[anim.name]?.[lang] || anim.name;
      btn.addEventListener('click', () => {
        stage.playAnimation(anim.name);
        for (const option of animListEl.children) option.setAttribute('aria-pressed', String(option === btn));
      });
      animListEl.appendChild(btn);
    });
  };

  //显示重叠部件的命中顺序。
  const renderPickBox = () => {
    const t = getLocalePack().demo;
    if (!lastPick?.name) {
      pickBox.textContent = t.pickEmpty;
      return;
    }
    pickBox.textContent = t.pickHitPrefix + lastPick.name + '\n' + t.pickStack + lastPick.hits.join(' / ');
  };

  //时间轴拖动期间不覆盖用户选择。
  const renderTelemetry = () => {
    if (!lastTel) return;
    const th = getLocalePack().hero;
    labTelEl.innerHTML = `
      <div class="telemetry-group">
        <span>${th.telBones} <strong>${lastTel.bones}</strong></span>
        <span>${th.telTris} <strong>${lastTel.triangles}</strong></span>
        <span>${th.telDraws} <strong>${lastTel.draws}</strong></span>
        <span>${th.telSolve} <strong>${lastTel.solveMs.toFixed(2)} ms</strong></span>
      </div>
      <div class="telemetry-group">
        <span><strong>${lastTel.fps} FPS</strong> · WASM</span>
      </div>
    `;
    if (!scrubbing) {
      scrubEl.value = lastTel.duration > 0 ? String(lastTel.time / lastTel.duration) : '0';
    }
    timeEl.textContent = `${lastTel.time.toFixed(2)}s / ${lastTel.duration.toFixed(2)}s`;
  };

  //同步播放按钮的动作提示。
  const syncPlayButton = () => {
    const t = getLocalePack().demo;
    playBtn.textContent = stage.playing ? t.pause : t.play;
  };

  const stage = new SericStageController(canvas, overlay, {
    showBones: false,
    showWireframe: false,
    showBounds: false,
    onLoading: (busy) => {
      loadingEl.hidden = !busy;
      if (busy) {
        inspector.inert = true;
        currentActors = [];
        renderAnimations();
        renderSkins();
        loadingEl.textContent = getLocalePack().demo.loading;
      }
    },
    onLoaded: (actors) => {
      inspector.inert = false;
      currentActors = actors;
      lastPick = null;
      renderMeta();
      renderAnimations();
      renderSkins();
      renderPickBox();
      syncPlayButton();
    },
    onPick: (picked) => {
      lastPick = picked;
      renderPickBox();
    },
    onTelemetry: (tel) => {
      lastTel = tel;
      renderTelemetry();
    },
  });

  playBtn.addEventListener('click', () => {
    stage.setPlaying(!stage.playing);
    syncPlayButton();
  });

  refitBtn.addEventListener('click', () => {
    stage.fitToStage(activePreset.fitPadding ?? 0.80);
  });

  scrubEl.addEventListener('pointerdown', () => { scrubbing = true; });
  scrubEl.addEventListener('pointerup', () => { scrubbing = false; });
  scrubEl.addEventListener('pointercancel', () => { scrubbing = false; });
  scrubEl.addEventListener('input', () => {
    stage.scrubNormalized(Number(scrubEl.value));
  });

  speedInput.addEventListener('input', () => {
    const s = Number(speedInput.value);
    speedOut.textContent = `${s.toFixed(2)}x`;
    stage.speed = s;
  });

  //检视开关同时控制叠加层和无障碍状态。
  const bindToggle = (btn, key) => {
    btn.addEventListener('click', () => {
      const next = btn.getAttribute('aria-pressed') !== 'true';
      btn.setAttribute('aria-pressed', String(next));
      if (key === 'loop') stage.setLoop(next);
      else stage.setOverlayOptions({ [key]: next });
    });
  };
  bindToggle(togBones, 'showBones');
  bindToggle(togWire, 'showWireframe');
  bindToggle(togBounds, 'showBounds');
  bindToggle(togLoop, 'loop');

  syncPlayButton();

  //忽略已经离开模板的加载结果，避免旧请求覆盖新舞台。
  const select = preset => {
    const changed = preset !== activePreset;
    activePreset = preset;
    renderActors();
    renderMeta();
    if (loaded && !changed) return;
    loaded = true;
    stage.loadPreset(preset).catch(err => {
      loaded = false;
      loadingEl.hidden = false;
      loadingEl.textContent = err.message;
    });
  };

  return {
    //在制作步骤和案例库之间切换同一个舞台。
    setVisible(visible, next, id) {
      stage.setActive(visible);
      if (!visible) return;
      const wasEditor = page === 'editor';
      page = next;
      const editor = page === 'editor';
      const preset = STAGE_PRESETS.find(p => p.id === id && (!editor || workflow.includes(id))) || STAGE_PRESETS[0];
      if (editor || wasEditor) {
        const showBones = editor && preset.id === 'portrait';
        const showWireframe = editor && preset.id === 'koi';
        togBones.setAttribute('aria-pressed', String(showBones));
        togWire.setAttribute('aria-pressed', String(showWireframe));
        stage.setOverlayOptions({ showBones, showWireframe });
      }
      select(preset);
    },
    //按当前语言更新已有控件。
    refreshLocale() {
      renderActors();
      renderMeta();
      renderAnimations();
      renderSkins();
      renderPickBox();
      syncPlayButton();
      renderTelemetry();
    },
    //离开页面时释放绘制资源。
    dispose() {
      stage.dispose();
    },
  };
}
