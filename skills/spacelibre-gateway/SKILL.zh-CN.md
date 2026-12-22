---
name: spacelibre-gateway
description: 管理 termius.spacelibre.cn 的账号、邀请注册、网页与移动 SSH、集群权限、协作、保险库和集成。
---

# spacelibre-gateway

[English](SKILL.md)

参考[网关指南](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/web.zh-CN.md)和[命令速查](https://github.com/spacelibres/spacelibre-termius/blob/main/docs/reference.zh-CN.md)。通过可信 HTTPS 打开 https://termius.spacelibre.cn 。登录令牌、邀请码、OTP、私钥和保险库密钥仅通过私密输入或安全存储使用，不在报告中回显。

- 打开「设备同步」，首次在 https://termius.spacelibre.cn/quick 粘贴一次性密码，5 分钟内有效。网站最长保持登录 30 天。仅在用户同意共享未来新增主机时启用「自动同步全部 SSH 主机」，否则「同步所选主机」。换机或停止同步前私下保存 PC 个人空间的「换机恢复码」，可在快捷登录页或新桌面端粘贴，核对后「添加主机」。不得在对话中索要恢复码。使用 Web SSH 时网关授权必须匹配。区分退出登录、停止同步和删除空间，在共享设备上分别退出两种网页登录。
- 管理员为小写账号签发 15 分钟邀请。单次注册后妥善保存令牌并登录。新账号无主机权限。管理时先看用户目录，选定账号、主机 ID 或团队并确认变更，重连验证。不要默认授予管理员权限。
- 在用户管理中建立获准主机或新团队后再分配用户。目录变更会结束管理员会话，先完成当前任务。查看成员当前主机 ID 与角色，删除主机前先撤销已分配的副本。
- 使用文档中的本机命令初始化管理员、TOTP、SAML、域策略和受管密钥。区分网页授权与远端系统权限。核验主机密钥，轮换前停用绑定。确认撤权后会话断开。
- 共享终端先测试旁观，再按需授权输入，断线后重新参与。保险库冲突保留两版。按操作人导出审计并核对归档数量。移动端选择相同 HTTPS 来源。
- 云主机先预览同步及移除清单，Ansible 变更前核对清单。确认 Vanta、AI、工单、客服队列和计费权限。提交资料、扣费或联系他人前需明确授权。

报告账号标识、范围、有效权限与待测项，不含秘密。
