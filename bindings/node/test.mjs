import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const native = require("./index.js");

test("scrubText strips invisible Unicode and homoglyphs", () => {
  const res = native.scrubText("Hello\u200B\u00A0N\u043Ede!", "balanced");
  assert.equal(res.text, "Hello Node!");
  const report = JSON.parse(res.reportJson);
  assert.equal(report.kind, "text");
});
