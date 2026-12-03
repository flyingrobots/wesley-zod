import assert from "node:assert/strict";
import { Choice, Filter, Node } from "./model.zod.js";

const leaf = { name: "leaf", children: [] };
const parent = { name: "parent", children: [leaf] };

assert.deepEqual(Node.parse(parent), parent);
assert.equal(Node.safeParse({ name: "parent", children: [{ name: 1, children: [] }] }).success, false);
assert.deepEqual(Choice.parse({ kind: "a", value: parent }), { kind: "a", value: parent });
assert.equal(Choice.safeParse({ kind: "c", value: parent }).success, false);
assert.equal(Choice.safeParse({ kind: "b", value: 2147483648 }).success, false);
assert.equal(Choice.safeParse({ kind: "b", value: 2147483647 }).success, true);
assert.deepEqual(Filter.parse({}), {});
assert.deepEqual(Filter.parse({ search: null }), { search: null });
