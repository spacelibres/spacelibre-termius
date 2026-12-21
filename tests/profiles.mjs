// Test the actual import logic with inert text. No ssh_config directives are executed.
import { readFileSync } from "node:fs";
import { strict as assert } from "node:assert";
import { stripTypeScriptTypes } from "node:module";
const raw = readFileSync("ui/model.ts", "utf8");
const js = stripTypeScriptTypes(
  "const tr=s=>s;" + raw.slice(raw.indexOf("export const id =")),
);
const { parseConfig, quick } = await import(
  "data:text/javascript;base64," + Buffer.from(js).toString("base64")
);
const entries = parseConfig(`Host project-alias
  HostName review.invalid
  Port 2222
  Port 2200
  User demo
  IdentityFile "~/.ssh/key one"
  IdentityFile ~/.ssh/demo-two
  HostKeyAlias project-example
  StrictHostKeyChecking yes
  ProxyCommand ignored
Host project-alias
  User other
Host *
  User wildcard
Match all
  Port 9999
`);
assert.equal(entries.length, 1);
const [x] = entries;
assert.equal(x.port, 2222);
assert.equal(x.user, "demo");
assert.equal(x.key, "~/.ssh/key one");
assert.deepEqual(x.extraKeys, ["~/.ssh/demo-two"]);
assert.equal(x.configAlias, "project-alias");
assert.equal(x.hostKeyAlias, "project-example");
assert.equal(x.strictHostKey, true);
assert(x.skipped.includes("proxycommand"));
assert.equal(quick("project-alias").useConfigPort, true);
assert(!quick("project-alias:22").useConfigPort);
assert(!quick("telnet://server").useConfigPort);
console.log(
  "SSH profile import, repeated options, identity order and implicit port verified.",
);
