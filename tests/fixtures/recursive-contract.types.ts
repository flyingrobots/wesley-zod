export type Value =
  | { kind: "value"; value: string }
  | { kind: "mapping"; entries: Entry[] }
  | { kind: "sequence"; items: Value[] };

export type Entry = { key: string; value: Value };
