import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
const exe = resolve(
  "web/target/release/spacelibre-gateway" +
    (process.platform === "win32" ? ".exe" : ""),
);
const dir = mkdtempSync(resolve(tmpdir(), "spacelibre-mcp-"));
function execute(args, input = "{}\n", ok = true) {
  const p = spawnSync(exe, args, {
    encoding: "utf8",
    input,
    timeout: 40000,
    env: {
      ...process.env,
      SPACELIBRE_DISABLE_UPDATES: "1",
      SPACELIBRE_API_TOKEN: "not-for-tools",
    },
  });
  assert(!p.error, p.error?.message);
  assert.equal(p.status === 0, ok, p.stderr);
  return p.stdout.trim();
}
const read = (...args) => JSON.parse(execute(args));
try {
  const server = [exe, "mcp-server"];
  assert.deepEqual(
    read("mcp-list", ...server).tools.map((t) => t.name),
    ["app_info", "ssh_engine"],
  );
  const call = (tool, ...args) =>
    read("mcp-call", tool, ...server, ...args).structuredContent;
  assert.equal(call("app_info").application.version, execute(["--version"]));
  assert.deepEqual(call("ssh_engine"), read("--ssh-info"));
  execute(["mcp-call", "host_inventory", ...server], "{}", false);
  execute(["mcp-call", "app_info", ...server], '{"account":"bob"}', false);
  execute(["mcp-list", "relative.exe"], "", false);
  execute(["add-user", dir, "demo"]);
  execute(["grant", dir, "demo", "alpha", "Alpha", "localhost", "22", "test"]);
  const data = call("host_inventory", dir, "demo");
  assert.deepEqual(Object.keys(data), ["hosts"]);
  assert.equal(data.hosts[0].id, "alpha");
  assert(!JSON.stringify(data).includes("token"));
  execute(["disable", dir, "demo"]);
  execute(["mcp-list", ...server, dir, "demo"], "", false);
  const rpc = (id, method, params) =>
    JSON.stringify({ jsonrpc: "2.0", id, method, params });
  const msgs = [
    "{",
    rpc(0, "tools/list", {}),
    rpc(1, "server/discover", {
      _meta: {
        "io.modelcontextprotocol/protocolVersion": "unknown",
        "io.modelcontextprotocol/clientCapabilities": {},
      },
    }),
    rpc(2, "initialize", {
      protocolVersion: "2025-11-25",
      clientInfo: { name: "fixture", version: "1" },
      capabilities: {},
    }),
    rpc(undefined, "notifications/initialized", {}),
    rpc(3, "tools/list", {}),
    rpc(4, "tools/call", { name: "app_info" }),
  ];
  const rows = execute(["mcp-server"], msgs.join("\n") + "\n")
    .split("\n")
    .map((s) => JSON.parse(s));
  assert.equal(rows.length, 6);
  assert.deepEqual(
    rows.slice(0, 3).map((r) => r.error.code),
    [-32700, -32602, -32022],
  );
  assert.equal(rows[3].result.protocolVersion, "2025-11-25");
  assert.equal(rows[4].result.tools.length, 2);
  assert.equal(rows[5].result.isError, false);
  const fixture = resolve(dir, "peer.cjs");
  writeFileSync(
    fixture,
    `
 const lines=require("node:readline").createInterface({input:process.stdin});
 let ready=false;
 if(process.env.SPACELIBRE_API_TOKEN) process.exit(2);
 lines.on("line",line=>{
   const {method,id,params}=JSON.parse(line);
   if(method==="notifications/initialized"){ready=true;return;}
   const response={jsonrpc:"2.0",id};
   if(method==="server/discover")response.error={code:-32601,message:"Unsupported"};
   if(method==="initialize")response.result={protocolVersion:"2025-06-18",capabilities:{tools:{}},serverInfo:{name:"fixture",version:"1"}};
   if(method==="tools/list"&&ready)response.result={tools:[{name:params.cursor||"one",inputSchema:{type:"object"}}],nextCursor:params.cursor?undefined:"two"};
   if(method==="tools/call"&&ready)response.result={content:[{type:"text",text:params.arguments.input}]};
   if(process.argv[2]==="bad-id")response.id=99;
   console.log(JSON.stringify(response));
 });
 `,
  );
  assert.deepEqual(
    read("mcp-list", process.execPath, fixture).tools.map((t) => t.name),
    ["one", "two"],
  );
  assert.equal(
    JSON.parse(
      execute(
        ["mcp-call", "echo", process.execPath, fixture],
        '{"input":"你好"}',
      ),
    ).content[0].text,
    "你好",
  );
  execute(["mcp-list", process.execPath, fixture, "bad-id"], "", false);
  console.log(
    "MCP stdio discovery, legacy negotiation, paging, scoped grants, diagnostics, failures and environment filtering passed.",
  );
} finally {
  rmSync(dir, { recursive: true, force: true });
}
