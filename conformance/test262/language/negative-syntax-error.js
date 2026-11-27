// Copyright (C) 2015 the V8 project authors. All rights reserved.
// This code is governed by the BSD license found in the LICENSE file.
/*---
esid: sec-identifiers
description: Invalid unexpected token syntax error
negative:
  phase: parse
  type: SyntaxError
---*/

let 123invalid_ident = 42;
