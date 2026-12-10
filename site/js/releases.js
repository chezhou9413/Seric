//从 GitHub 读取最新发行包，查询失败时使用随官网发布的版本号。
import { REPO_URL, RELEASES_URL } from './i18n-data.js';

const FALLBACK_TAG = 'v0.0.4';
const RELEASE_API = 'https://api.github.com/repos/chezhou9413/Seric/releases/latest';

export function buildReleaseState(tag = FALLBACK_TAG, assetsMap = null, htmlUrl = RELEASES_URL) {
  const baseDownload = `${REPO_URL}/releases/download/${tag}`;
  return {
    tag,
    htmlUrl,
    resolveAsset(defaultName) {
      const ver = tag.replace(/^v/, '');
      const candidate = defaultName.replace('{version}', ver);
      const url = assetsMap?.get(candidate) || `${baseDownload}/${candidate}`;
      const shaName = `${candidate}.sha256`;
      const shaUrl = assetsMap?.get(shaName) || `${baseDownload}/${shaName}`;
      return { name: candidate, url, shaUrl };
    },
  };
}

export async function fetchLatestRelease() {
  const res = await fetch(RELEASE_API, {
    headers: { Accept: 'application/vnd.github+json' },
  });
  if (!res.ok) throw new Error(`GitHub API ${res.status}`);
  const data = await res.json();
  const map = new Map();
  for (const asset of data.assets || []) {
    map.set(asset.name, asset.browser_download_url);
  }
  return buildReleaseState(data.tag_name || FALLBACK_TAG, map, data.html_url || RELEASES_URL);
}
