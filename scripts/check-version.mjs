// The app takes its version from package.json (see tauri.conf.json). Cargo
// needs a number of its own, and both lock files repeat theirs: this fails if
// they differ.
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const version = JSON.parse(read("package.json")).version;
const lock = JSON.parse(read("package-lock.json"));

const others = {
  "package-lock.json": lock.version,
  'package-lock.json, packages[""]': lock.packages[""].version,
  "src-tauri/Cargo.toml": read("src-tauri/Cargo.toml").match(/^version = "(.+)"/m)?.[1],
  "src-tauri/Cargo.lock": read("src-tauri/Cargo.lock").match(/name = "magpie"\r?\nversion = "(.+)"/)?.[1],
};

const wrong = Object.entries(others).filter(([, found]) => found !== version);
for (const [file, found] of wrong) {
  console.error(`${file} has version ${found ?? "(none)"}, but package.json has ${version}.`);
}
if (wrong.length) process.exit(1);
console.log(`Version ${version} everywhere.`);
