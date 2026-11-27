// Copyright (C) 2014 the V8 project authors. All rights reserved.
// This code is governed by the BSD license found in the LICENSE file.
/*---
esid: sec-array.prototype.map
description: Array.prototype.map basic transformation
---*/

const input = [1, 2, 3];
const output = input.map(x => x * 10);
if (output[0] !== 10 || output[1] !== 20 || output[2] !== 30) {
    throw new Error("Array map transformation mismatch");
}
