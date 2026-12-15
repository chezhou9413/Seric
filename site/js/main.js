//管理官网分页、双语导航、运行时示例、项目案例与下载。
import { I18N, REPO_URL } from './i18n-data.js';
import { initHeroStage } from './hero-stage.js';
import { initLabStudio } from './lab-studio.js';
import { buildReleaseState, fetchLatestRelease } from './releases.js';
import { STAGE_PRESETS } from './demos-catalog.js';

const HASH_ALIASES = {
  '': 'overview',
  top: 'overview',
  home: 'overview',
  overview: 'overview',
  editor: 'editor',
  'editor-showcase': 'editor',
  demo: 'demo',
  'runtime-lab': 'demo',
  playground: 'demo',
  runtimes: 'runtimes',
  engines: 'runtimes',
  advantages: 'runtimes',
  projects: 'projects',
  'projects/dotnet': 'projects',
  download: 'download',
};

//优先沿用访客上次选择的语言。
function detectInitialLang() {
  const saved = localStorage.getItem('seric-lang');
  if (saved === 'zh' || saved === 'en') return saved;
  return navigator.language?.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

//模板链接与浏览器的前进、后退使用同一条路由。
function route() {
  const hash = location.hash.slice(1).replace(/^\//, '').toLowerCase();
  const [page, id] = hash.split('/');
  return { page: Object.hasOwn(HASH_ALIASES, page) ? HASH_ALIASES[page] : 'overview', id };
}

//根据桌面系统选择下载包。
function isLinuxUserAgent() {
  const ua = (navigator.userAgent || '').toLowerCase();
  return ua.includes('linux') && !ua.includes('android');
}

let currentLang = detectInitialLang();
let activePage = '';
let activeEngineTab = 'web';
let releaseState = buildReleaseState();

const getLang = () => currentLang;
const getPack = () => I18N[currentLang];

//解析静态元素的翻译键。
function lookup(obj, path) {
  return path.split('.').reduce((acc, part) => acc?.[part], obj);
}

//同步标题、正文和辅助说明。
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
  document.getElementById('hero-canvas').setAttribute('aria-label',
    currentLang === 'zh' ? '互动立绘，按空格或回车摸头' : 'Interactive portrait. Press Space or Enter to pat.');
}

//每张封面对应一套真实模板，可收藏或分享直达链接。
function renderGallery() {
  const gallery = document.getElementById('showcase');
  gallery.replaceChildren();
  for (const preset of STAGE_PRESETS) {
    const info = preset[currentLang];
    const link = document.createElement('a');
    link.href = '#demo/' + preset.id;
    link.className = 'example';
    link.innerHTML = `
      <div class="cover cover-${preset.id}">
        <img loading="lazy" src="${preset.cover}" alt="" />
        <span class="play-symbol" aria-hidden="true"></span>
      </div>
      <h3>${info.name}</h3>
      <p>${info.tag}</p>`;
    gallery.append(link);
  }
}

//按引擎展示对应文档与接入代码。
function renderRuntimesPage() {
  const rt = getPack().runtimes;
  const tabsEl = document.getElementById('engine-tabs');
  const titleEl = document.getElementById('engine-title');
  const descEl = document.getElementById('engine-desc');
  const bulletsEl = document.getElementById('engine-bullets');
  const docLinkEl = document.getElementById('engine-doc-link');
  const codeEl = document.getElementById('engine-code');
  const copyBtn = document.getElementById('engine-copy');

  const current = rt.items.find(item => item.id === activeEngineTab) || rt.items[0];
  tabsEl.innerHTML = '';

  for (const item of rt.items) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'engine-tab';
    btn.setAttribute('role', 'tab');
    btn.setAttribute('aria-selected', String(item.id === current.id));
    btn.textContent = item.label;
    btn.addEventListener('click', () => {
      activeEngineTab = item.id;
      renderRuntimesPage();
    });
    tabsEl.appendChild(btn);
  }

  titleEl.textContent = current.title;
  descEl.textContent = current.desc;
  bulletsEl.innerHTML = current.bullets.map(b => `<li>${b}</li>`).join('');
  docLinkEl.href = current.docUrl;
  docLinkEl.textContent = rt.readDocs;
  document.getElementById('engine-project-link').hidden = current.id !== 'native';
  codeEl.textContent = current.code;
  copyBtn.textContent = rt.copy;
}

//渲染桌面和运行时下载，以及 .NET 开发包对应的项目案例入口。
function renderDownloadPage() {
  const dl = getPack().download;
  const tagEl = document.getElementById('release-version-pill');
  const allBtn = document.getElementById('release-all-link');
  const srcGuide = document.getElementById('source-guide-link');
  const navDlBtn = document.getElementById('nav-dl-btn');

  tagEl.textContent = releaseState.tag;
  allBtn.href = releaseState.htmlUrl;
  if (srcGuide) {
    srcGuide.href = currentLang === 'zh' ? `${REPO_URL}#源码构建` : `${REPO_URL}#readme`;
  }
  navDlBtn.textContent = currentLang === 'zh' ? `下载 ${releaseState.tag}` : `Get ${releaseState.tag}`;

  const linuxOs = isLinuxUserAgent();
  const recCard = linuxOs ? dl.cardsDesktop[1] : dl.cardsDesktop[0];
  const recAsset = releaseState.resolveAsset(recCard.asset);

  document.getElementById('dl-rec-title').textContent = linuxOs ? dl.recLinuxTitle : dl.recWinTitle;
  document.getElementById('dl-rec-desc').textContent = linuxOs ? dl.recLinuxDesc : dl.recWinDesc;
  document.getElementById('dl-rec-file').textContent = recAsset.name;
  const recBtn = document.getElementById('dl-rec-btn');
  recBtn.textContent = linuxOs ? dl.recLinuxCta : dl.recWinCta;
  recBtn.href = recAsset.url;
  document.getElementById('dl-rec-sha').href = recAsset.shaUrl;

  //保留独立托管的开发包与发行版的校验链接。
  const renderCards = (cards) => cards.map(card => {
    const name = card.siteAsset;
    const asset = name
      ? { name, url: `./downloads/${name}`, shaUrl: `./downloads/${name}.sha256` }
      : releaseState.resolveAsset(card.asset);
    const isRecommended = (linuxOs && card.key === 'linux') || (!linuxOs && card.key === 'win');
    return `
      <article class="dl-item ${isRecommended ? 'is-featured' : ''}">
        <div>
          <h3>${card.title}</h3>
          <p>${card.desc}</p>
          <div class="dl-file">${asset.name}</div>
        </div>
        <div class="dl-actions">
          <a class="btn ${isRecommended ? 'btn-primary' : 'btn-secondary'} btn-sm" href="${asset.url}" target="_blank" rel="noopener noreferrer">${card.cta}</a>
          <a class="sha-link" href="${asset.shaUrl}" target="_blank" rel="noopener noreferrer">${dl.shaLabel}</a>
          ${card.key === 'dotnet-dev' ? `<a class="btn btn-ghost btn-sm" href="#projects/dotnet">${getPack().projects.openCase}</a>` : ''}
        </div>
      </article>
    `;
  }).join('');

  document.getElementById('download-desktop-grid').innerHTML = renderCards(dl.cardsDesktop);
  document.getElementById('download-runtime-grid').innerHTML = renderCards(dl.cardsRuntimes);

  document.getElementById('dl-cli-code').textContent = dl.cliSnippet;
  document.getElementById('dl-cli-copy').textContent = dl.cliCopy;
}

//构建页脚文档链接。
function renderFooter() {
  const ft = getPack().footer;
  const linksEl = document.getElementById('footer-links');
  linksEl.innerHTML = ft.links
    .map(l => `<a href="${l.href}" target="_blank" rel="noopener noreferrer">${l.label}</a>`)
    .join('');
}

//给代码示例和命令行片段绑定复制操作。
function bindCopy(buttonId, codeId, section, copy, copied) {
  const button = document.getElementById(buttonId);
  let timer;
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(document.getElementById(codeId).textContent);
      button.textContent = getPack()[section][copied];
    } catch (error) {
      console.error('剪贴板写入失败', error);
      button.textContent = currentLang === 'zh' ? '请手动复制' : 'Copy manually';
    }
    clearTimeout(timer);
    timer = setTimeout(() => { button.textContent = getPack()[section][copy]; }, 1600);
  });
}

//两页共用一个预览舞台，切换栏目时保留加载过的实例。
function navigate() {
  const { page, id } = route();
  const changed = page !== activePage;
  activePage = page;
  for (const section of document.querySelectorAll('[data-page]')) {
    section.hidden = section.dataset.page !== page;
  }
  for (const link of document.querySelectorAll('[data-nav-page]')) {
    if (link.dataset.navPage === page) link.setAttribute('aria-current', 'page');
    else link.removeAttribute('aria-current');
  }
  const preview = page === 'demo' || page === 'editor';
  if (changed && preview) document.getElementById(page + '-mount').append(document.querySelector('.lab-shell'));
  heroStage.setVisible(page === 'overview');
  if (page !== 'overview') trailer.pause();
  labStudio.setVisible(preview, page, id);
  if (changed || (page === 'overview' && !id)) window.scrollTo(0, 0);
  if (page === 'overview' && id === 'trailer') document.getElementById('overview/trailer').scrollIntoView();
  if (page === 'projects' && id === 'dotnet') document.getElementById('projects/dotnet').scrollIntoView();
}

//保留正在播放的动画和本轮对话，只替换界面文字。
function refreshAll() {
  applyStaticI18n();
  renderGallery();
  renderRuntimesPage();
  renderDownloadPage();
  renderFooter();
}

refreshAll();
const heroStage = initHeroStage(getLang);
const labStudio = initLabStudio(getPack, getLang);
bindCopy('engine-copy', 'engine-code', 'runtimes', 'copy', 'copied');
bindCopy('dl-cli-copy', 'dl-cli-code', 'download', 'cliCopy', 'cliCopied');
for (const button of document.querySelectorAll('.lang-btn')) {
  button.addEventListener('click', () => {
    currentLang = button.dataset.lang;
    localStorage.setItem('seric-lang', currentLang);
    refreshAll();
    heroStage.refreshLocale();
    labStudio.refreshLocale();
  });
}
document.querySelector('.skip-link').addEventListener('click', event => {
  event.preventDefault();
  document.getElementById('main-content').focus();
});
//仅在访客主动点播时加载视频。切换语言不会重置已经播放的进度。
const trailer = document.getElementById('trailer');
const chapters = [...document.querySelectorAll('.chapters button')];
document.getElementById('watch-trailer').addEventListener('click', event => {
  if (!event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) trailer.play();
});
for (const button of chapters) {
  button.addEventListener('click', () => {
    trailer.currentTime = Number(button.dataset.at);
    trailer.play();
    trailer.scrollIntoView({ block: 'nearest' });
  });
}
trailer.addEventListener('timeupdate', () => {
  const current = chapters.findLast(button => trailer.currentTime >= Number(button.dataset.at));
  for (const button of chapters) {
    if (button === current) button.setAttribute('aria-current', 'time');
    else button.removeAttribute('aria-current');
  }
});
window.addEventListener('hashchange', navigate);
navigate();

//发行服务不可用时，页面仍保留随站点发布的版本链接。
fetchLatestRelease().then(latest => {
  releaseState = latest;
  renderDownloadPage();
}).catch(error => console.warn('无法获取最新发行包', error));

window.addEventListener('pagehide', event => {
  if (event.persisted) return;
  heroStage.dispose();
  labStudio.dispose();
});
