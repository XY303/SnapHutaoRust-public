import test from 'node:test';
import assert from 'node:assert/strict';
import {
  createConversionState,
  applyConversionProgress,
  getPhaseCounts,
  getVisiblePhases,
  formatProgressDetail,
  getItemPercent,
} from './launchGameConversion.js';

test('incremental item updates replace by id and preserve existing rows', () => {
  const state = createConversionState();

  applyConversionProgress(state, {
    phase: 'resources',
    completed: 0,
    total: 2,
    items: [
      {
        id: 'prepareFile:a.dll',
        operation: 'prepareFile',
        path: 'a.dll',
        status: 'pending',
        progress: null,
      },
      {
        id: 'prepareFile:b.dll',
        operation: 'prepareFile',
        path: 'b.dll',
        status: 'pending',
        progress: null,
      },
    ],
  });

  applyConversionProgress(state, {
    phase: 'resources',
    completed: 0,
    total: 2,
    items: [
      {
        id: 'prepareFile:a.dll',
        operation: 'prepareFile',
        path: 'a.dll',
        status: 'running',
        progress: { completed: 512, total: 1024, unit: 'bytes' },
      },
    ],
  });

  // Summary-only event with empty items preserves existing items.
  applyConversionProgress(state, {
    phase: 'resources',
    completed: 1,
    total: 2,
    items: [],
  });

  const items = state.phases.resources.items;
  assert.equal(items.length, 2);
  assert.equal(items[0].id, 'prepareFile:a.dll');
  assert.equal(items[0].status, 'running');
  assert.equal(items[0].progress.completed, 512);
  assert.equal(items[1].id, 'prepareFile:b.dll');
  assert.equal(items[1].status, 'pending');
  assert.deepEqual(getPhaseCounts(state, 'resources'), { completed: 1, total: 2 });
});

test('metadata and channel phases summarize counts from item statuses when top-level is 0/0', () => {
  const state = createConversionState();

  applyConversionProgress(state, {
    phase: 'metadata',
    completed: 0,
    total: 0,
    items: [
      {
        id: 'fetchChannelMetadata',
        operation: 'fetchChannelMetadata',
        path: null,
        status: 'completed',
        progress: null,
      },
      {
        id: 'fetchSourceManifest',
        operation: 'fetchSourceManifest',
        path: null,
        status: 'running',
        progress: null,
      },
    ],
  });

  assert.deepEqual(getPhaseCounts(state, 'metadata'), { completed: 1, total: 2 });
  assert.deepEqual(getVisiblePhases(state), ['metadata']);
});

test('status takes precedence over 100% byte progress and handles indeterminate running state', () => {
  const verifyingItem = {
    id: 'prepareFile:YuanShen.exe',
    operation: 'prepareFile',
    path: 'YuanShen.exe',
    status: 'running',
    progress: { completed: 2048, total: 2048, unit: 'bytes' },
  };
  assert.equal(getItemPercent(verifyingItem), 100);
  assert.equal(formatProgressDetail(verifyingItem), '2.0 KB / 2.0 KB');

  const indeterminateItem = {
    id: 'writeConfig',
    operation: 'writeConfig',
    path: null,
    status: 'running',
    progress: null,
  };
  assert.equal(getItemPercent(indeterminateItem), null);
  assert.equal(formatProgressDetail(indeterminateItem), '处理中...');

  const entriesItem = {
    id: 'extractSdk',
    operation: 'extractSdk',
    path: null,
    status: 'running',
    progress: { completed: 3, total: 10, unit: 'entries' },
  };
  assert.equal(getItemPercent(entriesItem), 30);
  assert.equal(formatProgressDetail(entriesItem), '3 / 10 项');
});
