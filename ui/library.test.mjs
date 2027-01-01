import test from "node:test";
import assert from "node:assert/strict";
import { filterPins, sizeText } from "./library.mjs";
test("mixed local filters use digests and decimal download sizes", () => {
  const pins = [
    { name: "Alpha", quantization: "Q4", sha256: "a", size: 900000000 },
    { name: "Alpha", quantization: "Q8", sha256: "b", size: 1800000000 },
  ];
  const models = [{ id: "a" }];
  assert.deepEqual(filterPins(pins, models, "is:saved Alpha"), [pins[0]]);
  assert.deepEqual(filterPins(pins, models, "is:new Q8"), [pins[1]]);
  assert.deepEqual(filterPins(pins, models, "under:1"), [pins[0]]);
  assert.deepEqual(filterPins(pins, models, "under:0.9"), []);
  assert.deepEqual(filterPins(pins, models, "is:new is:saved"), []);
  assert.equal(sizeText(1800000000), "1.80 GB");
});
