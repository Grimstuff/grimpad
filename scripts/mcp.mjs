#!/usr/bin/env node
// Grimpad MCP stdio server — powered by @grimdeck/kit/agent/mcp.

import { liveHealth, rpcLive } from "@grimdeck/kit/agent/client";
import { startMcpStdioServer } from "@grimdeck/kit/agent/mcp";

const CLIENT = { service: "grimpad", appDirName: "Grimpad" };

const tools = [
  {
    name: "grimpad_status",
    description: "List open tabs, active tab id, dirty flags, languages, and cursor position in Grimpad.",
    inputSchema: { type: "object", properties: {} },
  },
  {
    name: "grimpad_open",
    description: "Open a local file path in Grimpad.",
    inputSchema: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
  },
  {
    name: "grimpad_new_tab",
    description: "Create a new tab in Grimpad with optional title, content, and language.",
    inputSchema: {
      type: "object",
      properties: {
        title: { type: "string" },
        content: { type: "string" },
        language: { type: "string" },
      },
    },
  },
  {
    name: "grimpad_read_tab",
    description: "Read the text content and metadata of the active tab (or a specific tab id).",
    inputSchema: { type: "object", properties: { id: { type: "string" } } },
  },
  {
    name: "grimpad_write_tab",
    description: "Replace the text content of the active tab (or a specific tab id) and mark it dirty.",
    inputSchema: {
      type: "object",
      properties: { id: { type: "string" }, content: { type: "string" } },
      required: ["content"],
    },
  },
  {
    name: "grimpad_save",
    description: "Save the active tab (or specified tab id) to disk.",
    inputSchema: { type: "object", properties: { id: { type: "string" } } },
  },
  {
    name: "grimpad_activate",
    description: "Switch Grimpad to the specified tab id.",
    inputSchema: { type: "object", properties: { id: { type: "string" } }, required: ["id"] },
  },
  {
    name: "grimpad_close_tab",
    description: "Close the active tab (or specified tab id). Set force=true to skip dirty confirmation.",
    inputSchema: {
      type: "object",
      properties: { id: { type: "string" }, force: { type: "boolean" } },
    },
  },
];

const opByTool = {
  grimpad_status: "status",
  grimpad_open: "open",
  grimpad_new_tab: "new_tab",
  grimpad_read_tab: "read_tab",
  grimpad_write_tab: "write_tab",
  grimpad_save: "save",
  grimpad_activate: "activate",
  grimpad_close_tab: "close_tab",
};

startMcpStdioServer({
  name: "grimpad",
  version: "0.1.0",
  tools,
  async callTool(name, args) {
    const op = opByTool[name];
    if (!op) return { ok: false, error: `Unknown tool: ${name}` };
    if (!(await liveHealth(CLIENT))) {
      return { ok: false, error: "Grimpad is not running." };
    }
    return rpcLive(CLIENT, op, args);
  },
});
