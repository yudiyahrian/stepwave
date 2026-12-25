// Checks that the engine for the browser plays exactly the same samples as the one for a computer:
//
//   cargo build --release --package stepwave-engine --target wasm32-unknown-unknown --target-dir target
//   cargo run --example fingerprint | node web/fingerprint.mjs

import { readFileSync } from "node:fs";

const file = new URL("../target/wasm32-unknown-unknown/release/stepwave_engine.wasm", import.meta.url);
const module = new WebAssembly.Module(readFileSync(file));
let wrong = 0;

for (const line of readFileSync(0, "utf8").trim().split("\n")) {
  const [rate, expected, commands, ...name] = line.split(" ");
  const engine = new WebAssembly.Instance(module).exports;
  const memory = (at, length) => new Uint8Array(engine.memory.buffer, at, length);
  engine.start(Number(rate));
  for (const command of commands.split(",")) {
    const bytes = Buffer.from(command, "hex");
    memory(engine.inbox(), bytes.length).set(bytes);
    engine.receive(bytes.length);
  }
  let print = 0x811c9dc5;
  for (let n = 0; n < Math.floor((5 * rate) / 128); n++) {
    engine.render(128);
    for (const channel of [engine.left(), engine.right()]) {
      for (const byte of memory(channel, 512)) print = Math.imul(print ^ byte, 0x01000193);
    }
  }
  const same = (print >>> 0).toString(16).padStart(8, "0") === expected;
  if (!same) wrong++;
  console.log(`${same ? "same samples" : "DIFFERENT   "}  ${name.join(" ")} at ${rate} Hz`);
}
process.exitCode = wrong > 0 ? 1 : 0;
