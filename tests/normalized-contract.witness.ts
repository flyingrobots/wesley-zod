import type { z } from "zod";
import { ExampleContract } from "./normalized-contract.zod.js";
import { ExampleContract as OpenContract } from "./normalized-open.zod.js";

interface ExpectedContract {
  description?: string | undefined;
  base: string | null;
  code: string;
}

type Equal<X, Y> = (<T>() => T extends X ? 1 : 2) extends
  (<T>() => T extends Y ? 1 : 2) ? true : false;
type Expect<T extends true> = T;
export type ContractCheck = Expect<Equal<z.infer<typeof ExampleContract>, ExpectedContract>>;

function check(condition: boolean, reason: string): void {
  if (!condition) throw new Error(reason);
}

const withoutDescription = { base: null, code: "ab/12" };
const absent = ExampleContract.parse(withoutDescription);
check(!Object.hasOwn(absent, "description"), "The optional property may be absent");
check(absent.base === null, "The required nullable property accepts explicit null");
check(absent.code === "ab/12", "The pattern preserves case-insensitive matching");
const present = ExampleContract.parse({ description: "ready", base: "main", code: "AB/42" });
check(present.description === "ready" && present.base === "main", "Explicit values survive");
check(!ExampleContract.safeParse({ description: null, ...withoutDescription }).success, "Optional excludes null");
check(!ExampleContract.safeParse({ code: "AB/12" }).success, "The nullable property is required");
check(!ExampleContract.safeParse({ extra: true, ...withoutDescription }).success, "The object is closed");
const preserved = OpenContract.parse({ extra: true, ...withoutDescription });
check(preserved.extra === true, "An open contract retains additional properties");
const hidden = Object.defineProperty({ ...withoutDescription }, "hidden", { value: true });
check(!ExampleContract.safeParse(hidden).success, "A closed contract checks non-enumerable own keys");
const inherited: unknown = Object.create({ base: null }, { code: { value: "AB/12" } });
check(!ExampleContract.safeParse(inherited).success, "Inherited properties do not satisfy the contract");
for (const code of ["AB/1", "ABX12", "0AB/12", "AB/12-extra"]) {
  check(!ExampleContract.safeParse({ ...withoutDescription, code }).success, `The pattern rejects ${code}`);
}
