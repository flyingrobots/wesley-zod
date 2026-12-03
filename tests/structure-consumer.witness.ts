import { globalThis as globalSchema } from "./structure.zod.js";

// The local implementation binding can differ from the public export.
globalSchema.parse({ a: 1 });
