import { Ajv2020 } from "ajv/dist/2020.js";
import formatPlugin from "ajv-formats";

export function checkedAjv() {
  const ajv = new Ajv2020({ strict: false, unicodeRegExp: true });
  formatPlugin.default(ajv);
  return ajv;
}

const ajv = checkedAjv();
const checks = {
  uri: ajv.compile({ type: "string", format: "uri" }),
  "date-time": ajv.compile({ type: "string", format: "date-time" }),
};

export let formatCheckCalls = 0;

export function checkFormat(format: keyof typeof checks, value: string): boolean {
  formatCheckCalls += 1;
  return checks[format](value);
}
