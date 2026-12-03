import assert from "node:assert/strict";
import * as generated from "./school.zod.js";
import * as handwritten from "./server/core/model.ts";

interface Schema {
  safeParse(value: unknown): { success: boolean };
}

const validNote = {
  noteId: "01234567-89ab-cdef-0123-456789abcdef",
  choice: { course: "c", lesson: "l1", blockId: "q1" },
  encounterId: null,
  rule: "due-review/wrong-first-try",
  reason: "  Because.  ",
  evidence: [3, 1],
};

const noteCases = [
  ["valid decision note", {}, true, true],
  ["nonempty evidence", { evidence: [] }, false, true],
  ["unique evidence", { evidence: [1, 1] }, false, true],
  ["positive sequence", { evidence: [0] }, false, true],
  ["integer sequence", { evidence: [1.5] }, false, false],
  ["rule requires slash", { rule: "due-review" }, false, true],
  ["rule uses lower case", { rule: "Due/Review" }, false, true],
  ["rule rejects spaces", { rule: "due review/x" }, false, true],
  ["nonblank reason after trim", { reason: "   " }, false, true],
  ["block requires lesson", { choice: { course: "c", lesson: null, blockId: "q1" } }, false, true],
  ["nonempty course", { choice: { course: "", lesson: null, blockId: null } }, false, true],
] as const;

const rows: { case: string; handwritten: boolean; generated: boolean }[] = [];
function compare(
  name: string,
  original: Schema,
  emitted: Schema,
  value: unknown,
  expectedOriginal: boolean,
  expectedEmitted: boolean,
): void {
  const before = original.safeParse(value).success;
  const after = emitted.safeParse(value).success;
  assert.deepEqual([before, after], [expectedOriginal, expectedEmitted], name);
  rows.push({ case: name, handwritten: before, generated: after });
}

// All inputs in School's decision-note edge test, with a fixed UUID for reproducibility.
for (const [name, changes, original, emitted] of noteCases) {
  compare(name, handwritten.DecisionNoteInput, generated.DecisionNoteInput, { ...validNote, ...changes }, original, emitted);
}

const validGrade = { submissionId: validNote.noteId };
compare("valid UUID", handwritten.GradeRequest, generated.GradeRequest, validGrade, true, true);
compare("malformed UUID omitted from SDL", handwritten.GradeRequest, generated.GradeRequest, { submissionId: "bad" }, false, true);
compare(
  "known discriminator",
  handwritten.SubmitResult, generated.SubmitResult,
  { status: "stored", correct: true, firstTry: false }, true, true,
);
compare("unknown discriminator", handwritten.SubmitResult, generated.SubmitResult, { status: "surprise" }, false, false);

const parsedReason = {
  handwritten: handwritten.DecisionNoteInput.parse(validNote).reason,
  generated: generated.DecisionNoteInput.parse(validNote).reason,
};
assert.deepEqual(parsedReason, { handwritten: "Because.", generated: "  Because.  " });

console.log(JSON.stringify({
  cases: rows.length,
  agreements: rows.filter((row) => row.handwritten === row.generated).length,
  divergences: rows.filter((row) => row.handwritten !== row.generated),
  parsedReason,
}, null, 2));
