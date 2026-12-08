#!/usr/bin/env node
// Grimpad agent CLI — talks to the running Grimpad instance via grimdeck-core RPC.

import { readFileSync } from "node:fs";
import { liveHealth, rpcLive } from "@grimdeck/kit/agent/client";

const CLIENT = { service: "grimpad", appDirName: "Grimpad" };

function usage() {
  console.log(`grimpad — agent CLI (requires Grimpad running)

  grimpad status
  grimpad open <path>
  grimpad new [title] [--content <text>] [--language <id>]
  grimpad read [tabId]
  grimpad write <text> [tabId]
  grimpad save [tabId]
  grimpad activate <tabId>
  grimpad close [tabId] [--force]
`);
}

async function main() {
  const args = process.argv.slice(2);
  const cmd = args[0];
  if (!cmd || cmd === "-h" || cmd === "--help") {
    usage();
    return;
  }
  const health = await liveHealth(CLIENT);
  if (!health) {
    console.error("Grimpad is not running.");
    process.exit(1);
  }
  let res;
  switch (cmd) {
    case "status":
      res = await rpcLive(CLIENT, "status");
      break;
    case "open":
      res = await rpcLive(CLIENT, "open", { path: args[1] });
      break;
    case "new": {
      let title;
      let content = "";
      let language;
      for (let i = 1; i < args.length; i++) {
        if (args[i] === "--content" && args[i + 1] != null) content = args[++i];
        else if (args[i] === "--file" && args[i + 1] != null) content = readFileSync(args[++i], "utf8");
        else if (args[i] === "--language" && args[i + 1] != null) language = args[++i];
        else if (!title) title = args[i];
      }
      res = await rpcLive(CLIENT, "new_tab", { title, content, language });
      break;
    }
    case "read":
      res = await rpcLive(CLIENT, "read_tab", args[1] ? { id: args[1] } : {});
      break;
    case "write":
      res = await rpcLive(CLIENT, "write_tab", { content: args[1] ?? "", ...(args[2] ? { id: args[2] } : {}) });
      break;
    case "save":
      res = await rpcLive(CLIENT, "save", args[1] ? { id: args[1] } : {});
      break;
    case "activate":
      res = await rpcLive(CLIENT, "activate", { id: args[1] });
      break;
    case "close": {
      const force = args.includes("--force");
      const id = args.slice(1).find((a) => a !== "--force");
      res = await rpcLive(CLIENT, "close_tab", { ...(id ? { id } : {}), force });
      break;
    }
    default:
      usage();
      process.exit(1);
  }
  console.log(JSON.stringify(res, null, 2));
  if (!res.ok) process.exit(1);
}

main().catch((e) => {
  console.error(String(e));
  process.exit(1);
});
