//官网主入口：双语状态管理、真实双语编辑器截图切换与灯箱、优势矩阵、引擎代码区与下载中心。
import { I18N, REPO_URL, RELEASES_URL } from './i18n-data.js';
import { initHeroStage } from './hero-stage.js';
import { initLabStudio } from './lab-studio.js';
import { buildReleaseState, fetchLatestRelease } from './releases.js';

function detectInitialLang() {
  const saved = localStorage.getItem('seric-lang');
  if (saved === 'zh' || saved === 'en') return saved;
  return navigator.language?.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

let currentLang = detectInitialLang();
let activeEditorTab = 'animate';
let activeEngineTab = 'web';
let releaseState = buildReleaseState();

const getLang = () => currentLang;
const getPack = () => I18N[currentLang];

//按点路径读取文案表并更新所有声明式节点。
function lookup(obj, path) {
  return path.split('.').reduce((acc, part) => acc?.[part], obj);
}

function applyStaticI18n() {
  const pack = getPack();
  document.documentElement.lang = currentLang === 'zh' ? 'zh-CN' : 'en';
  document.title = pack.metaTitle;
  const metaDesc = document.querySelector('meta[name="description"]');
  if (metaDesc) metaDesc.setAttribute('content', pack.metaDesc);

  document.querySelectorAll('[data-i18n]').forEach(el => {
    const val = lookup(pack, el.dataset.i18n);
    if (typeof val === 'string') el.textContent = val;
  });

  document.querySelectorAll('.lang-btn').forEach(btn => {
    btn.setAttribute('aria-pressed', String(btn.dataset.lang === currentLang));
  });
}

//渲染真实双语编辑器实景标签与当前主画面。
function renderEditorShowcase() {
  const ed = getPack().editor;
  const tabsEl = document.getElementById('editor-tabs');
  const imgEl = document.getElementById('editor-shot-img');
  const titleBarEl = document.getElementById('editor-frame-title');
  const captionEl = document.getElementById('editor-caption');
  const zoomHintEl = document.getElementById('editor-zoom-hint');

  const current = ed.tabs.find(t => t.id === activeEditorTab) || ed.tabs[0];
  tabsEl.innerHTML = '';

  for (const item of ed.tabs) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'editor-tab';
    btn.setAttribute('role', 'tab');
    btn.setAttribute('aria-selected', String(item.id === current.id));
    btn.innerHTML = `
      <span class="editor-tab-title">${item.title}</span>
      <span class="editor-tab-desc">${item.desc}</span>
    `;
    btn.addEventListener('click', () => {
      activeEditorTab = item.id;
      renderEditorShowcase();
    });
    tabsEl.appendChild(btn);
  }

  imgEl.src = current.img;
  imgEl.alt = current.caption;
  titleBarEl.textContent = `Seric Editor · ${current.title}`;
  captionEl.textContent = current.caption;
  zoomHintEl.textContent = ed.zoomHint;
}

//渲染商业与技术六大优势 + 对比表。
function renderAdvantages() {
  const adv = getPack().advantages;
  const pillarsEl = document.getElementById('pillars-grid');
  pillarsEl.innerHTML = adv.pillars.map(p => `
    <article class="pillar">
      <div class="pillar-head">
        <span class="pillar-mark ${p.cyan ? 'is-cyan' : ''}" aria-hidden="true"></span>
        <h3>${p.title}</h3>
      </div>
      <p>${p.body}</p>
      <div class="pillar-metric">${p.metric}</div>
    </article>
  `).join('');

  const headEl = document.getElementById('compare-head');
  const bodyEl = document.getElementById('compare-body');
  headEl.innerHTML = `<tr>${adv.compareHead.map(h => `<th scope="col">${h}</th>`).join('')}</tr>`;
  bodyEl.innerHTML = adv.compareRows.map(([dim, sericVal, legacyVal]) => `
    <tr>
      <th scope="row">${dim}</th>
      <td class="col-seric">${sericVal}</td>
      <td class="col-legacy">${legacyVal}</td>
    </tr>
  `).join('');
}

//渲染跨引擎接入标签与对应真实代码。
function renderEngines() {
  const eng = getPack().engines;
  const tabsEl = document.getElementById('engine-tabs');
  const titleEl = document.getElementById('engine-title');
  const descEl = document.getElementById('engine-desc');
  const bulletsEl = document.getElementById('engine-bullets');
  const docLinkEl = document.getElementById('engine-doc-link');
  const codeEl = document.getElementById('engine-code');
  const copyBtn = document.getElementById('engine-copy');

  const current = eng.items.find(item => item.id === activeEngineTab) || eng.items[0];
  tabsEl.innerHTML = '';

  for (const item of eng.items) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'engine-tab';
    btn.setAttribute('role', 'tab');
    btn.setAttribute('aria-selected', String(item.id === current.id));
    btn.textContent = item.label;
    btn.addEventListener('click', () => {
      activeEngineTab = item.id;
      renderEngines();
    });
    tabsEl.appendChild(btn);
  }

  titleEl.textContent = current.title;
  descEl.textContent = current.desc;
  bulletsEl.innerHTML = current.bullets.map(b => `<li>${b}</li>`).join('');
  docLinkEl.href = current.docUrl;
  docLinkEl.textContent = eng.readDocs;
  codeEl.textContent = current.code;
  copyBtn.textContent = eng.copy;
}

//渲染 GitHub Releases 下载矩阵。
function renderDownloads() {
  const dl = getPack().download;
  const tagEl = document.getElementById('release-version-pill');
  const allBtn = document.getElementById('release-all-link');
  const gridEl = document.getElementById('download-grid');
  const navDlBtn = document.getElementById('nav-dl-btn');

  tagEl.textContent = releaseState.tag;
  allBtn.href = releaseState.htmlUrl;
  const srcGuide = document.getElementById('source-guide-link');
  if (srcGuide) {
    srcGuide.href = currentLang === 'zh' ? `${REPO_URL}#源码构建` : `${REPO_URL}#readme`;
  }
  navDlBtn.textContent = currentLang === 'zh' ? `获取 ${releaseState.tag}` : `Get ${releaseState.tag}`;

  gridEl.innerHTML = dl.cards.map(card => {
    const asset = releaseState.resolveAsset(card.asset);
    return `
      <article class="dl-item ${card.featured ? 'is-featured' : ''}">
        <div>
          <h3>${card.title}</h3>
          <p>${card.desc}</p>
          <div class="dl-file">${asset.name}</div>
        </div>
        <div class="dl-actions">
          <a class="btn ${card.featured ? 'btn-primary' : 'btn-secondary'} btn-sm" href="${asset.url}" target="_blank" rel="noopener noreferrer">${card.cta}</a>
          <a class="sha-link" href="${asset.shaUrl}" target="_blank" rel="noopener noreferrer">${dl.shaLabel}</a>
        </div>
      </article>
    `;
  }).join('');
}

function renderFooter() {
  const ft = getPack().footer;
  const linksEl = document.getElementById('footer-links');
  linksEl.innerHTML = ft.links
    .map(l => `<a href="${l.href}" target="_blank" rel="noopener noreferrer">${l.label}</a>`)
    .join('');
}

//初始化灯箱、代码复制、语言切换与克制的滚动显现。
function bindPageControls(onLocaleChanged) {
  document.querySelectorAll('.lang-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const next = btn.dataset.lang;
      if (next !== 'zh' && next !== 'en' || next === currentLang) return;
      currentLang = next;
      localStorage.setItem('seric-lang', next);
      refreshAll();
      onLocaleChanged();
    });
  });

  //编辑器原图灯箱。
  const lightbox = document.getElementById('lightbox');
  const lightboxImg = document.getElementById('lightbox-img');
  const lightboxCaption = document.getElementById('lightbox-caption');
  const closeBtn = document.getElementById('lightbox-close');
  const shotBtn = document.getElementById('editor-shot-btn');

  const closeLightbox = () => {
    lightbox.hidden = true;
    document.body.style.overflow = '';
  };

  shotBtn.addEventListener('click', () => {
    const ed = getPack().editor;
    const current = ed.tabs.find(t => t.id === activeEditorTab) || ed.tabs[0];
    lightboxImg.src = current.img;
    lightboxImg.alt = current.caption;
    lightboxCaption.textContent = current.caption;
    lightbox.hidden = false;
    document.body.style.overflow = 'hidden';
    closeBtn.focus();
  });

  closeBtn.addEventListener('click', closeLightbox);
  lightbox.addEventListener('click', (e) => {
    if (e.target === lightbox) closeLightbox();
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !lightbox.hidden) closeLightbox();
  });

  //代码一键复制。
  const copyBtn = document.getElementById('engine-copy');
  copyBtn.addEventListener('click', async () => {
    const code = document.getElementById('engine-code').textContent || '';
    try {
      await navigator.clipboard.writeText(code);
      copyBtn.textContent = getPack().engines.copied;
      setTimeout(() => {
        copyBtn.textContent = getPack().engines.copy;
      }, 1500);
    } catch {
      copyBtn.textContent = getPack().engines.copy;
    }
  });

  //轻量滚动显现（无跳动、尊重减少动态效果设置）。
  const revealTargets = document.querySelectorAll('[data-reveal]');
  if ('IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          entry.target.classList.add('is-visible');
          io.unobserve(entry.target);
        }
      }
    }, { threshold: 0.08 });
    revealTargets.forEach(el => io.observe(el));
  } else {
    revealTargets.forEach(el => el.classList.add('is-visible'));
  }

  //直达 GitHub 的固定入口兜底赋值。
  document.querySelectorAll('[data-repo-link]').forEach(a => { a.href = REPO_URL; });
  document.querySelectorAll('[data-releases-link]').forEach(a => { a.href = RELEASES_URL; });
}

function refreshAll() {
  applyStaticI18n();
  renderEditorShowcase();
  renderAdvantages();
  renderEngines();
  renderDownloads();
  renderFooter();
}

refreshAll();

const heroStage = initHeroStage(getPack, getLang);
const labStudio = initLabStudio(getPack, getLang);

bindPageControls(() => {
  heroStage.refreshLocale();
  labStudio.refreshLocale();
});

//后台静默拉取 GitHub Releases 最新版本；请求受限或离线时保持 v0.0.1 可用链接。
fetchLatestRelease()
  .then(latest => {
    releaseState = latest;
    renderDownloads();
  })
  .catch(() => {});

window.addEventListener('pagehide', () => {
  heroStage.dispose();
  labStudio.dispose();
}, { once: true });
