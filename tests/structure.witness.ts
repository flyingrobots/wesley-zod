import assert from "node:assert/strict";
import { $eval, Box, Chain, Search, Unkeyed } from "./structure.zod.js";

const chain = { id: "head", rest: { tag: "unknown", next: { id: "tail", rest: null } } };
assert.deepEqual(Chain.parse(chain), chain);
assert.equal(Chain.safeParse({ id: "head", rest: { next: { id: 1, rest: null } } }).success, false);
assert.equal(Unkeyed.safeParse(chain).success, true);
assert.equal(Unkeyed.safeParse({}).success, false);
assert.equal($eval.safeParse({ key: 42 }).success, true);
assert.equal(Box.safeParse({ label: "ok", payload: {}, matrix: [[1, null], [3]] }).success, true);
assert.equal(Box.safeParse({ label: "ok", payload: {}, matrix: [null] }).success, false);
assert.equal(Search.safeParse({ filters: null }).success, true);
assert.equal(Search.safeParse({ filters: [[null]] }).success, false);
