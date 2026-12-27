# 旧日酒馆 · Old Days Tavern

Windows 单机卡牌对战项目。可以在经典、纳克萨玛斯、地精大战侏儒三个历史版本之间切换，使用预设卡组或自行组牌，与本地 AI 对战。

当前源码快照为 **0.60.26**。详见 [本版更新](docs/RELEASE_06026.md)。

## 功能

- 独立版本卡池、卡组管理、费用曲线和历史战绩
- 传统 AI、混合 AI、纯 LLM 对战和模型内战
- 对局保存与读取、回放、动作记录和回合计时

传统 AI 可以离线使用。启用模型功能后，客户端会将相关对局信息或组牌输入发送给所选服务商，可能产生费用。请在客户端配置自己的账号，切勿把密钥提交到仓库。

## 在 Windows 上开发

安装 Git、Node.js 和 npm、Rust 工具链（版本见 [rust-toolchain.toml](rust-toolchain.toml)）、Windows C++ 构建工具和 WebView2 Runtime。在仓库根目录打开 PowerShell。

```powershell
Set-Location apps/desktop
npm.cmd ci
npm.cmd run tauri -- dev
```

在仓库根目录运行测试。

```powershell
cargo test --locked --workspace
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib
npm.cmd --prefix apps/desktop run typecheck
npm.cmd --prefix apps/desktop test
```

## 源码结构

| 路径 | 内容 |
| --- | --- |
| [apps/desktop](apps/desktop) | React、TypeScript 和 Tauri 2 客户端 |
| [apps/simulator](apps/simulator) | 无界面对战和批量验证 |
| [crates](crates) | Rust 规则、卡牌定义、AI、会话及存储 |
| [content](content) | 历史数据、牌组和批次清单 |
| [scripts](scripts) | 开发、测试和打包工具 |

这是独立源码快照，未包含个人存档、模型凭据、外部美术和音频资源、历史发行包或内部验收目录。部分发布审计脚本依赖本地历史产物，常规构建请使用上面的开发命令。

本项目为非官方个人学习项目，与暴雪娱乐无隶属关系。游戏名称、商标及原始卡牌资料的权利归各自权利人所有。
