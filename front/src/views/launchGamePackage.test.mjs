import test from 'node:test';
import assert from 'node:assert/strict';
import {
  getDirectoryFromExePath,
  togglePackageLanguage,
  buildPackageRequest,
  validatePackageRequest,
  isDiskSpaceInsufficient,
  createPackageProgressState,
  applyPackageProgress,
  getPackagePhaseStatus,
} from './launchGamePackage.js';

test('getDirectoryFromExePath strips executable filename across Windows and POSIX paths', () => {
  assert.equal(
    getDirectoryFromExePath('D:\\Games\\Genshin Impact\\Genshin Impact Game\\YuanShen.exe'),
    'D:\\Games\\Genshin Impact\\Genshin Impact Game',
  );
  assert.equal(
    getDirectoryFromExePath('/opt/genshin/GenshinImpact.exe'),
    '/opt/genshin',
  );
  assert.equal(getDirectoryFromExePath('C:\\YuanShen.exe'), 'C:\\');
  assert.equal(getDirectoryFromExePath('/YuanShen.exe'), '/');
  assert.equal(getDirectoryFromExePath(''), '');
  assert.equal(getDirectoryFromExePath(null), '');
});

test('togglePackageLanguage supports multi-select in canonical order and blocks removing last language', () => {
  const addedJa = togglePackageLanguage(['zh-cn'], 'ja-jp');
  assert.deepEqual(addedJa, { languages: ['zh-cn', 'ja-jp'], blocked: false });

  const addedEn = togglePackageLanguage(addedJa.languages, 'en-us');
  assert.deepEqual(addedEn, { languages: ['zh-cn', 'en-us', 'ja-jp'], blocked: false });

  const removedZh = togglePackageLanguage(addedEn.languages, 'zh-cn');
  assert.deepEqual(removedZh, { languages: ['en-us', 'ja-jp'], blocked: false });

  const removedEn = togglePackageLanguage(removedZh.languages, 'en-us');
  assert.deepEqual(removedEn, { languages: ['ja-jp'], blocked: false });

  const blockedLast = togglePackageLanguage(removedEn.languages, 'ja-jp');
  assert.deepEqual(blockedLast, { languages: ['ja-jp'], blocked: true });
});

test('buildPackageRequest and validatePackageRequest handle install vs update/predownload', () => {
  const installReq = buildPackageRequest({
    kind: 'install',
    installDirectory: '  E:\\Genshin  ',
    installChannel: 'oversea',
    installation: { path: 'D:\\Old\\YuanShen.exe', channel: 'official' },
    languages: ['ja-jp', 'zh-cn'],
  });
  assert.deepEqual(installReq, {
    kind: 'install',
    directory: 'E:\\Genshin',
    channel: 'oversea',
    languages: ['zh-cn', 'ja-jp'],
  });
  assert.equal(validatePackageRequest(installReq), null);

  const updateReq = buildPackageRequest({
    kind: 'update',
    installDirectory: 'E:\\Empty',
    installChannel: 'oversea',
    installation: { path: 'D:\\Games\\Genshin\\YuanShen.exe', channel: 'bilibili' },
    languages: ['zh-cn'],
  });
  assert.deepEqual(updateReq, {
    kind: 'update',
    directory: 'D:\\Games\\Genshin',
    channel: 'bilibili',
    languages: ['zh-cn'],
  });
  assert.equal(validatePackageRequest(updateReq), null);

  const predownloadReq = buildPackageRequest({
    kind: 'predownload',
    installDirectory: '',
    installChannel: 'official',
    installation: null,
    languages: ['zh-cn'],
  });
  assert.equal(
    validatePackageRequest(predownloadReq),
    '未检测到已安装的游戏路径，请先设置游戏路径',
  );

  assert.equal(
    validatePackageRequest({ ...installReq, directory: '' }),
    '请先选择空目录作为游戏安装目录',
  );
  assert.equal(
    validatePackageRequest({ ...installReq, languages: [] }),
    '请至少选择一种语音包',
  );
});

test('isDiskSpaceInsufficient checks unfinished plans and byte thresholds', () => {
  assert.equal(
    isDiskSpaceInsufficient({ finished: true, availableBytes: 100, requiredBytes: 5000 }),
    false,
  );
  assert.equal(
    isDiskSpaceInsufficient({ finished: false, availableBytes: 5000, requiredBytes: 5000 }),
    false,
  );
  assert.equal(
    isDiskSpaceInsufficient({ finished: false, availableBytes: 4999, requiredBytes: 5000 }),
    true,
  );
  assert.equal(isDiskSpaceInsufficient(null), false);
});

test('applyPackageProgress tracks phases, byte percentage, indeterminate state, and speed', () => {
  const state = createPackageProgressState();
  assert.equal(getPackagePhaseStatus(state, 'metadata', 'idle'), 'pending');

  applyPackageProgress(
    state,
    { phase: 'metadata', completed: 0, total: 0, file: 'pkg_version' },
    1000,
  );
  assert.equal(state.percent, null);
  assert.equal(getPackagePhaseStatus(state, 'metadata', 'running'), 'active');
  assert.equal(getPackagePhaseStatus(state, 'download', 'running'), 'pending');

  applyPackageProgress(
    state,
    { phase: 'download', completed: 0, total: 2000, file: 'game_5.4.zip.001' },
    2000,
  );
  assert.equal(state.percent, 0);
  assert.equal(state.speedBytesPerSec, 0);
  assert.equal(getPackagePhaseStatus(state, 'metadata', 'running'), 'completed');
  assert.equal(getPackagePhaseStatus(state, 'download', 'running'), 'active');

  applyPackageProgress(
    state,
    { phase: 'download', completed: 1000, total: 2000, file: 'game_5.4.zip.001' },
    2500,
  );
  assert.equal(state.percent, 50);
  assert.equal(state.speedBytesPerSec, 2000);

  applyPackageProgress(
    state,
    { phase: 'install', completed: 5000, total: 2000, file: 'YuanShen_Data/data.pck' },
    3000,
  );
  assert.equal(state.percent, 100);
  assert.equal(state.speedBytesPerSec, 0);

  applyPackageProgress(state, { phase: 'finish', completed: 0, total: 0, file: '' }, 3500);
  assert.equal(state.percent, 100);
  assert.equal(getPackagePhaseStatus(state, 'finish', 'success'), 'completed');
  assert.equal(getPackagePhaseStatus(state, 'download', 'success'), 'completed');
});
