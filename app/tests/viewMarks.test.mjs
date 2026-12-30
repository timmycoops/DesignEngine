// The scale bar's length: 1, 2 or 5 times a power of ten, the longest that fits 130 pixels.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { barLength } from '../src/viewport/viewMarks.ts';

test('the bar is the longest round length that fits', () => {
  // 130 px at 1 m a pixel is 130 m; at 2 m, 260 m; at 4 m, 520 m; at 7.7 m, 1,001 m; at 10 cm, 13 m.
  assert.deepEqual([1, 2, 4, 7.7, 0.1].map(barLength), [100, 200, 500, 1000, 10]);
});
