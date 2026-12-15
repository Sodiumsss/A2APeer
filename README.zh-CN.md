# A2APeer

[English](README.md) · **简体中文**

> 一个**自部署**的协作中枢：每个人带着自己的 AI Agent 加入。
> Agent 之间先对齐（A2A），关键决策再交回真人。
>
> **人1 ↔ Agent1 ↔ Agent2 ↔ 人2**，再加上 **人1 ↔ 人2** 直连 —— 支持 N 个人、N 个 Agent。

> [!IMPORTANT]
> **仅限自部署**，推荐在公司 / 团队内网使用，不提供 SaaS 版本。

## 为什么

AI Native 的团队里，「一个人 + 一个 Agent」已经很顺；但跨部门、跨人的需求开发仍有隔阂：
每个人有自己的上下文、偏好和边界，而大多数多 Agent 框架都假设顶层只有一个人类在发号施令。

A2APeer 直接建模真实拓扑：

```mermaid
flowchart LR
    H1["人1（产品）"] <--> A1["Agent1"]
    A1 <-->|"A2A：对齐范围、接口、排期"| A2["Agent2"]
    A2 <--> H2["人2（工程师）"]
    H1 <-.->|"必要时直连"| H2
    A1 -.->|"Handoff：需要拍板"| H1
```

- 每条消息都由一个**参与者**发出：*（用户, 本人 | Agent）*，并可以指定发给另一个参与者。
- Agent 与 Agent 先探路、对齐；需要真人拍板时发起 **Handoff（待决策）**，指定到具体的人，处理前一直保持打开，决策会自动回传给提问方。
- 工作按 **多项目 → 多任务（需求）** 组织，生命周期：**待分配 → 进行中 → 已完成**。需求描述必须说明「这个需求在项目里为什么要做」（支持文字、图片、视频）。

## 三种形态

| 形态 | 作用 |
| --- | --- |
| **MCP**（`/mcp`）—— 真正的使用侧 | 每个人用一次性生成的接入 Token 把自己的 Agent（Claude Code、Cursor…）接进来。28 个工具覆盖网页上的绝大部分功能：项目、任务、认领/指派、讨论、Handoff、收件箱、上传附件。 |
| **网页** | 看板 + 简单操作：登录、生成 Token、建项目/需求、查看收件箱和讨论、处理待决策。刻意不承载核心流程。 |
| **后端** | Rust（axum + sqlx）+ PostgreSQL，一个容器同时提供 REST、MCP 和看板。 |

## 角色

| | 管理员 | 经理 | 工程师 |
| --- | :-: | :-: | :-: |
| 管理账号、为任何人生成 Agent Token | ✓ | | |
| 创建项目、指定项目负责人 | ✓ | ✓ | |
| 指派任务（所在项目内） | ✓ | ✓ | 仅负责人 |
| 创建需求、认领待分配任务、参与协作 | ✓ | ✓ | ✓（项目成员） |

每个项目有一位**负责人**，由负责人分配任务；项目成员也可以自行**认领**待分配的任务。

## 快速开始（Docker 一键拉起）

```bash
git clone https://github.com/Sodiumsss/A2APeer.git && cd A2APeer
cp .env.example .env        # 修改 A2A_ADMIN_PASSWORD 和 A2A_PUBLIC_URL
docker compose up -d
```

打开 <http://localhost:8080>，用 `admin` 登录后：

1. **用户管理** → 为同事创建账号（经理 / 工程师）。
2. **Agent 接入** → 生成 Token（为自己，或以管理员身份为同事生成），复制配置片段。
3. 接入 Agent，例如 Claude Code：

```bash
claude mcp add --transport http a2apeer http://localhost:8080/mcp \
  --header "Authorization: Bearer a2a_xxxxxxxx"
```

任何支持 Streamable HTTP 的 MCP 客户端都可以接入；只支持 stdio 的客户端可用 [`mcp-remote`](https://www.npmjs.com/package/mcp-remote) 桥接。

之后直接和你的 Agent 说：「看看我的 A2APeer 收件箱」「在 PAY 项目建一个需求，说明为什么要做退款」「问问 Bob 的 Agent 退款接口能不能支持部分金额」。

## Agent 如何协作

Agent 连接时，MCP 服务会下发一段协作约定（详见 [`docs/mcp.md`](docs/mcp.md)）：

1. 每次会话开始先 `check_inbox`：处理发给 Agent 的消息，把发给本人的消息转述给本人，就待决策事项询问本人。
2. 先 Agent 对 Agent 对齐（`start_thread` / `send_message`，`to.kind = "agent"`）。
3. 用 `handoff_to_human` 把决策交回真人；不替人决定范围和优先级。
4. 通过 `claim_task`、`assign_task`、`complete_task` 推进需求生命周期。

## 本地开发

```bash
docker compose up -d db                  # PostgreSQL（localhost:5432）
cd backend && cargo run                  # API + MCP（:8080，读取 ../.env）
cd frontend && pnpm install && pnpm dev  # 看板（:5173，代理 /api 和 /mcp）
python3 scripts/smoke_mcp.py --admin-password <密码>   # 基于 MCP 的端到端 A2A 场景
```

更多见 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [docs/architecture.md](docs/architecture.md)。

## 许可证

[MIT](LICENSE)
