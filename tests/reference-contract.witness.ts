import { formatCheckCalls } from "./contract-formats.js";
import { OpenContract } from "./open-reference.zod.js";
import { SharedContract } from "./shared-reference.zod.js";

const original = JSON.parse('{"__proto__":{"label":"data"},"extra":"kept"}');
const projected = OpenContract.parse(original);
if (JSON.stringify(projected) !== JSON.stringify(original)) {
  throw new Error("A named open root lost accepted own data");
}

for (const uri of ["https://example.test/one", "https://example.test/two"]) {
  const count = formatCheckCalls;
  if (SharedContract.parse(uri) !== uri) throw new Error("Conjunction changed the input");
  const calls = formatCheckCalls - count;
  if (calls !== 1) throw new Error(`One shared named validator ran ${calls} times in a single conjunction`);
}
