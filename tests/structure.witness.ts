import assert from "node:assert/strict";
import { $eval, Box, Chain, OwnFields, Query, Search, Unkeyed } from "./structure.zod.js";

const chain = { id: "head", rest: { tag: "unknown", next: { id: "tail", rest: null } } };
assert.deepEqual(Chain.parse(chain), chain);
assert.equal(Chain.safeParse({ id: "head", rest: { next: { id: 1, rest: null } } }).success, false);
assert.equal(Unkeyed.safeParse(chain).success, true);
assert.equal(Unkeyed.safeParse({}).success, false);
assert.equal($eval.safeParse({ key: 42 }).success, true);
const validBox = { label: "ok", payload: {}, matrix: [[1, null], [3]], opaqueMatrix: [[1]], nullable: null };
assert.equal(Box.safeParse(validBox).success, true);
assert.equal(Box.safeParse({ ...validBox, matrix: [null] }).success, false);
assert.equal(Query.safeParse({ box: validBox }).success, true);
assert.equal(Box.safeParse({ ...validBox, payload: null }).success, false, "required custom scalar excludes null");
assert.equal(Box.safeParse({ ...validBox, opaqueMatrix: [[null]] }).success, false, "required custom scalar list item excludes null");
assert.equal(OwnFields.safeParse({ kind: "first" }).success, false, "missing own constructor is required");
assert.equal(OwnFields.safeParse({ kind: "first", constructor: 42 }).success, true);
assert.equal(OwnFields.safeParse({ kind: "second" }).success, true);
assert.equal(Search.safeParse({ filters: null }).success, true);
assert.equal(Search.safeParse({ filters: [[null]] }).success, false);
assert.deepEqual(Search.parse(globalThis.Object.create({ filters: [[null]] })), {});

const nonEnumerable = globalThis.Object.defineProperty({}, "box", { value: validBox });
assert.equal(Query.safeParse(nonEnumerable).success, true, "declared own fields need not be enumerable");
const unrelatedAccessor = globalThis.Object.defineProperty({ box: validBox }, "irrelevant", {
  get: () => { throw new Error("unread unrelated property"); },
  enumerable: true,
});
assert.equal(Query.safeParse(unrelatedAccessor).success, true, "unknown getters are not evaluated");

class RecordInput {
  #box = validBox;

  constructor() {
    globalThis.Object.defineProperty(this, "box", {
      enumerable: true,
      get: function (this: RecordInput) { return this.#box; },
    });
  }
}

assert.deepEqual(Query.parse(new RecordInput()), { box: validBox });

const updatingAccessor = globalThis.Object.defineProperty({}, "text", {
  configurable: true,
  get() {
    globalThis.Object.defineProperty(this, "text", { value: "next", configurable: false });
    return "first";
  },
});
assert.deepEqual(Search.parse(updatingAccessor), { text: "first" });
assert.equal(globalThis.Reflect.get(updatingAccessor, "text"), "next");
