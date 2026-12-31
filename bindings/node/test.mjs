import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

test("scrubText strips invisible Unicode and homoglyphs", () => {
  const native = require("./index.js");
  const res = native.scrubText("Hello\u200B\u00A0N\u043Ede!", "balanced");
  assert.equal(res.text, "Hello Node!");
  const report = JSON.parse(res.reportJson);
  assert.equal(report.kind, "text");
});

test("the package declares its scrubText export for TypeScript consumers", () => {
  const { types } = require("./package.json");
  const declarations = readFileSync(new URL(types, import.meta.url), "utf8");
  assert.match(declarations, /export declare function scrubText\(/);
});
