import { test } from "node:test";
import assert from "node:assert/strict";
import { affordable, earned, format, parse, people } from "./buildings.js";

test("layouts round trip", () => {
  const city = parse("1:2:house;-3:4:tower");
  assert.deepEqual(city, [{ x: 1, z: 2, building: 1 }, { x: -3, z: 4, building: 5 }]);
  assert.equal(format(city), "1:2:house;-3:4:tower");
  assert.deepEqual(parse(""), []);
});

test("bad layouts are refused", () => {
  assert.equal(parse("1:2:castle"), null, "unknown building");
  assert.equal(parse("1:2:house;1:2:tree"), null, "two on one tile");
  assert.equal(parse("1:house"), null, "missing field");
  assert.equal(parse("1:2:house:x"), null, "extra field");
  assert.equal(parse("9999:2:house"), null, "off the map");
  assert.equal(parse("1.5:2:house"), null, "not a whole tile");
});

test("spending is capped by stars earned", () => {
  assert.equal(earned("3,2,0,9"), 8);
  assert.ok(affordable("3,3", "0:1:tower"));
  assert.ok(!affordable("3,2", "0:1:tower"));
  assert.ok(!affordable("3,3", "0:1:castle"));
  assert.equal(people(parse("0:1:house;0:2:tower;0:3:tree")), 240);
});
