// Copyright (C) 2015 the V8 project authors. All rights reserved.
// This code is governed by the BSD license found in the LICENSE file.
/*---
esid: sec-arrow-function-definitions
description: Basic Arrow function execution and lexical scope
---*/

const square = x => x * x;
if (square(5) !== 25) {
    throw new Error("Arrow function computation failed");
}
