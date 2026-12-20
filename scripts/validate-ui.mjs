import { readFileSync } from "node:fs";
import vm from "node:vm";

const html = readFileSync(new URL("../ui/app.html", import.meta.url), "utf8");
const scripts = [];
let cursor = 0;

while (true) {
  const start = html.indexOf("<script", cursor);
  if (start === -1) break;
  const openEnd = html.indexOf(">", start);
  const close = html.indexOf("</script>", openEnd + 1);
  if (openEnd === -1 || close === -1) {
    throw new Error("An inline script tag is incomplete.");
  }
  scripts.push(html.slice(openEnd + 1, close));
  cursor = close + "</script>".length;
}

if (scripts.length === 0) {
  throw new Error("No inline browser scripts were found in ui/app.html");
}

if (/\blocalStorage\b/.test(html)) {
  throw new Error("Browser chrome must not depend on localStorage; use native app-data IPC.");
}

for (const required of [
  "window.__YAMI_APP_DATA",
  "save-app-data",
  "window.yamiAppDataSaved",
  "exportBookmarks",
  "clear-browsing-data",
  "smart-sidebar",
  "tab_groups",
  "set-zoom",
  "set-site-permission",
  "window.yamiSitePermissionUpdated",
  "history_retention_days",
  "normalizeHistory",
  "Keep browsing history"
]) {
  if (!html.includes(required)) {
    throw new Error("Missing browser data feature: " + required);
  }
}

for (let index = 0; index < scripts.length; index += 1) {
  new vm.Script(scripts[index], { filename: "ui/app.html#script-" + (index + 1) });
}

console.log("Validated " + scripts.length + " inline browser script(s).");
