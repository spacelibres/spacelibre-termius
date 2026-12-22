---
name: spacelibre-gateway
description: Manage accounts, invited registration, web and mobile SSH, cluster permissions, collaboration, vaults and integrations at termius.spacelibre.cn.
---

# spacelibre-gateway

[简体中文](SKILL.zh-CN.md)

Use [the gateway guide](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/web.md) and [exact CLI reference](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/reference.md) for options. Open https://termius.spacelibre.cn over verified HTTPS. Sign-in tokens, invitation codes, OTPs, private keys and vault secrets belong in private input or secure storage. Never echo them in reports.

- Generate the one-time password under Device sync on the desktop and paste it into the signed-in website within five minutes. Compare OS and IP and approve only your own device. Never request or log passwords in chat. Pairing resumes for up to eight hours. Share only approved SSH profiles and request times. The gateway can read them. Keep web grants separate. Stop sync when finished and clear shared copies only when requested.
- For registration have an operator issue a 15-minute invitation for a lowercase account. Register once, store the returned token privately and log in. New users have no host grants. For administration inspect the user directory, choose the exact recipient, host ID or team, confirm the change and reconnect to check the effective grants. Never confer operator rights by default.
- In User management create an approved host or a new team before assigning users. Finish work first because catalog changes end the operator session. Inspect each member's existing host IDs and roles, then revoke delegated copies before deleting a host.
- Provision initial operator, TOTP, SAML, domain policy and managed keys with the documented local commands. Distinguish web grants from remote shell permissions. Check pinned identity and disable bindings before changing keys. Verify disabled sessions actually disconnect.
- Test shared terminals with a separate viewer before granting input. Rejoin after a disconnect. For vault synchronization preserve both revisions on conflict. Scope audit exports by actor and verify archival counts. Use mobile HTTPS settings for the same origin.
- For provider hosts preview the cloud plan before applying, including removals. Validate inventory before Ansible changes. Check organization permissions for Vanta evidence, AI processing, support tickets, agent queues and billing. Obtain explicit authorization before submitting data, charging or contacting others.

Report user IDs, scope, observed access and outstanding tests without secrets.
