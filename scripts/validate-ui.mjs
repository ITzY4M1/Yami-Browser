import { readFileSync } from "node:fs";
import vm from "node:vm";

const html = readFileSync(new URL("../ui/app.html", import.meta.url), "utf8");
const scripts = [...html.matchAll(/<script\b[^>]*>([\s\S]*?)<\/script>/gi)];

if (scripts.length === 0) {
  throw new Error("No inline browser scripts were found in ui/app.html");
}

for (let index = 0; index < scripts.length; index += 1) {
  new vm.Script(scripts[index][1], { filename: "ui/app.html#script-" + (index + 1) });
}

console.log("Validated " + scripts.length + " inline browser script(s).");
