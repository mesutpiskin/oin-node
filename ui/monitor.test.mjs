import test from "node:test";
import assert from "node:assert/strict";
import { energyMeter, describeMetrics } from "./monitor.mjs";
test("battery integration excludes missing data and sleep gaps", () => {
  const add = energyMeter();
  assert.equal(add(10, 0), 0);
  assert.equal(add(14, 3000), 0.01);
  assert.equal(add(10, 20000), 0.01);
  assert.equal(add(null, 20500), null);
  assert.equal(add(20, 21500), 0.01);
});
test("zero GPU activity differs from missing data, RAM uses GiB", () => {
  const text = describeMetrics(
    {
      gpuPercent: 0,
      availableBytes: 2 ** 30,
      physicalBytes: 8 * 2 ** 30,
      thermal: "Fair",
    },
    null,
  );
  assert.match(text, /Mac GPU 0%/);
  assert.match(text, /1.0 \/ 8.0 GiB/);
  assert.match(text, /Battery draw —/);
  assert.match(describeMetrics({}, null), /Mac GPU —/);
});
