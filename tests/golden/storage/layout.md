# 全局桶存储布局契约（~/.qualia/code）

> 来源：2026-12-06 实盘抓取（Java 版 0.2.0 运行数据）+ docs/tech/config-storage-paths.md。
> Rust 版读写的目标格式。**本目录 fixture 已脱敏**（apiKey/Authorization → MASKED，正文 → 占位符）。

## 目录布局

```text
~/.qualia/code/
├── config.json            # 模型/MCP/禁用清单（disabledSkills/disabledTools 空时字段缺省）
├── workspaces.json        # {recent:[{path, lastOpened}]} 上限 10 条，Windows 路径大小写不敏感去重
├── AGENT.md               # 全局系统提示词（可选）
├── memories.json          # 长期记忆 {version:1, memories:[…]}（损坏→.bak 备份+空库启动）
├── schedules.json         # 定时任务数组（首次创建才落盘）
├── serve.log / desktop.*  # 日志与桌面状态（Rust 版：tracing 落 logs/，desktop 由 Tauri 管）
├── skills/{name}/         # 全局技能（skill.md 小写 + references/ + script/）
├── materials/{kbId}/      # 资料库（kb.json + articles/**.md + originals/**）
├── sessions/{sessionId}/  # 会话域聚合目录（删会话即删目录）
│   ├── session.json       # 聊天记录
│   ├── memory.json        # 压缩摘要（空会话可能没有）
│   ├── title.txt          # 自定义标题（可选）
│   ├── binding.json       # {"workspace": "绝对路径"}；不存在 = 未绑定
│   └── files/{attachId}/  # 附件（meta.json + payload.bin|payload.md；旧名 attachments 惰性迁移）
└── workspaces/{sessionId}/  # 未绑定会话的派生沙箱（Agent 根目录，目录即沙箱）
```

## 序列化怪癖（Rust serde 必须兼容的观察结果）

| 怪癖 | 证据 | Rust 处理 |
|---|---|---|
| 缩进不统一：JsonMemory 系文件用 **tab**，memories.json 用 **2 空格** | session_min.json vs memories.json | 读无所谓；写对齐各自原风格（与 Java 手改 diff 干净） |
| assistant 消息**双字段**：`steps`（数组）+ `stepsJson`（字符串）| session_min.json | fastjson 序列化产物；读取两者都收、容忍缺失，写入带 steps 数组即可 |
| role 为**大写枚举**字符串 `"USER"` / `"ASSISTANT"` | session_min.json | serde rename_all = SCREAMING |
| `steps[].timestamp` 落盘恒为 `0`（未填充） | session_steps.json step0 | 字段保留、值不依赖 |
| OBSERVATION step **不落 toolName**（仅 ACTION 落） | session_steps.json | Option 字段 |
| 时间戳三制式：消息/记忆 = epoch 毫秒；workspaces.lastOpened = ISO-8601 UTC(Z+纳秒)；schedules = epoch 毫秒 | 各 fixture | serde 自定义反序列化 |
| 空缺省字段**直接缺省不写**：config 无 disabledSkills/disabledTools/derivedWorkspaceDir； schedules.json 整个文件不存在 | config.json | Option + skip_serializing_if |
| apiKey 支持 `${ENV_VAR}` 占位（本 fixture 已 MASKED） | config-storage 文档 + 源码 resolveEnvVars | 读取时展开 |
| memories.json 损坏 → 备份 `.bak` 后空库启动 | 目录中存在 .bak-clitest 实例 | 同语义 |

## 数据样本溯源

| fixture | 来源 |
|---|---|
| config.json / workspaces.json / binding.json / session_min.json / memories.json | 实盘文件脱敏 |
| session_steps.json | 实盘 13c92f12 会话裁剪（THOUGHT/ACTION/OBSERVATION 三步俱全） |
| schedules.derived.json | 源码派生（无实盘数据，M3 复核） |
| files/{attachId}/（meta.json+payload）| 源码派生（AttachmentService；本机暂无附件样本） |
