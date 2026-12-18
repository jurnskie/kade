// @ts-nocheck -- run by `node --test` with type stripping; svelte-check has no node types and rejects the .ts import.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compare, counts, pending, toleranceFor, type Row } from "./compare.ts";
import type { Entry } from "./api";

const entry = (name: string, o: Partial<Entry> = {}): Entry => ({
  name,
  path: `/x/${name}`,
  is_dir: false,
  is_symlink: false,
  size: 100,
  modified: 1_000_000,
  permissions: null,
  ...o,
});
const dir = (name: string) => entry(name, { is_dir: true, size: 0 });
const opts = { toleranceSec: 2, showHidden: true };
const statusOf = (rows: Row[], name: string) => rows.find((r) => r.name === name)?.status;

test("names on one side only are only-local / only-remote with the matching move", () => {
  const rows = compare([entry("a")], [entry("b")], opts);
  assert.equal(statusOf(rows, "a"), "only-local");
  assert.equal(rows.find((r) => r.name === "a")?.move, "upload");
  assert.equal(statusOf(rows, "b"), "only-remote");
  assert.equal(rows.find((r) => r.name === "b")?.move, "download");
});

test("equal size within the tolerance is same, and no move is suggested", () => {
  const rows = compare([entry("f", { modified: 1000 })], [entry("f", { modified: 1002 })], opts);
  assert.equal(rows[0].status, "same");
  assert.equal(rows[0].move, null);
});

test("just past the tolerance the newer side wins", () => {
  const up = compare([entry("f", { modified: 1003 })], [entry("f", { modified: 1000 })], opts);
  assert.equal(up[0].status, "local-newer");
  assert.equal(up[0].move, "upload");
  const down = compare([entry("f", { modified: 1000 })], [entry("f", { modified: 1003 })], opts);
  assert.equal(down[0].status, "remote-newer");
  assert.equal(down[0].move, "download");
});

test("FTP's wider tolerance keeps a 30 s drift the same", () => {
  const l = [entry("f", { modified: 1030 })];
  const r = [entry("f", { modified: 1000 })];
  assert.equal(compare(l, r, { ...opts, toleranceSec: toleranceFor("sftp") })[0].status, "local-newer");
  assert.equal(compare(l, r, { ...opts, toleranceSec: toleranceFor("ftps") })[0].status, "same");
  assert.equal(toleranceFor("ftp"), 60);
});

test("same time but different size differs, with no suggested move", () => {
  const rows = compare([entry("f", { size: 1 })], [entry("f", { size: 2 })], opts);
  assert.equal(rows[0].status, "differs");
  assert.equal(rows[0].move, null);
});

test("a newer copy wins even when the sizes match", () => {
  const rows = compare([entry("f", { modified: 5000 })], [entry("f", { modified: 1000 })], opts);
  assert.equal(rows[0].status, "local-newer");
});

test("an unknown mtime falls back to the size", () => {
  assert.equal(compare([entry("f", { modified: null })], [entry("f")], opts)[0].status, "same");
  assert.equal(compare([entry("f", { modified: null, size: 1 })], [entry("f")], opts)[0].status, "differs");
});

test("folders only report presence, whatever their mtimes", () => {
  const rows = compare([dir("both"), dir("here")], [dir("both"), dir("there")], opts);
  assert.equal(statusOf(rows, "both"), "both");
  assert.equal(rows.find((r) => r.name === "both")?.move, null);
  assert.equal(statusOf(rows, "here"), "only-local");
  assert.equal(statusOf(rows, "there"), "only-remote");
});

test("a folder and a file with the same name stay two rows", () => {
  const rows = compare([dir("x")], [entry("x")], opts);
  assert.equal(rows.length, 2);
  assert.deepEqual(rows.map((r) => [r.kind, r.status]), [["dir", "only-local"], ["file", "only-remote"]]);
});

test("hidden names drop out unless asked for", () => {
  const rows = compare([entry(".env"), entry("a")], [entry(".env")], { ...opts, showHidden: false });
  assert.deepEqual(rows.map((r) => r.name), ["a"]);
});

test("folders sort first, then by name", () => {
  const rows = compare([entry("b"), dir("z"), entry("a")], [], opts);
  assert.deepEqual(rows.map((r) => r.name), ["z", "a", "b"]);
});

test("counts and pending paths follow the statuses", () => {
  const rows = compare(
    [entry("new", { modified: 5000 }), entry("only"), entry("same"), dir("d")],
    [entry("new", { modified: 1000 }), entry("same"), entry("remote-only"), dir("d")],
    opts,
  );
  const c = counts(rows);
  assert.deepEqual(c, { all: 5, differences: 1, "only-local": 1, "only-remote": 1, same: 2 });
  assert.deepEqual(pending(rows), { upload: ["/x/new", "/x/only"], download: ["/x/remote-only"] });
});
