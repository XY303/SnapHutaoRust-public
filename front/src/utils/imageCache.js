import { api } from '../api/index.js';

const inTauri = typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
const memCache = new Map();
const pendingCache = new Map();

export function resolveCachedImage(url) {
  const trimmed = typeof url === 'string' ? url.trim() : '';
  if (!trimmed) return Promise.resolve('');
  if (!inTauri || !/^https?:\/\//i.test(trimmed)) {
    return Promise.resolve(trimmed);
  }
  if (memCache.has(trimmed)) {
    return Promise.resolve(memCache.get(trimmed));
  }
  if (pendingCache.has(trimmed)) {
    return pendingCache.get(trimmed);
  }

  const req = api.app
    .getCachedImage(trimmed)
    .then((dataUrl) => {
      if (dataUrl) {
        if (memCache.size >= 256) {
          memCache.clear();
        }
        memCache.set(trimmed, dataUrl);
        return dataUrl;
      }
      return trimmed;
    })
    .catch(() => trimmed)
    .finally(() => {
      pendingCache.delete(trimmed);
    });

  pendingCache.set(trimmed, req);
  return req;
}

export function clearFrontendImageCache() {
  memCache.clear();
}
