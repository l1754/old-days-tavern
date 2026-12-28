# 旧日酒馆 · Old Days Tavern

旧日酒馆是一款 支持 Windows x64 和 Apple Silicon Mac 的单机卡牌游戏，按《炉石传说》的历史版本提供卡池和对战规则。默认使用本地 AI，无需联网或登录。

[下载 Windows x64 单文件版（452 MB）](https://github.com/l1754/old-days-tavern/releases/download/v0.60.27/Old-Days-Tavern-0.60.27-win-x64.exe) · [Windows ZIP、Mac M 系列版与校验值](https://github.com/l1754/old-days-tavern/releases/tag/v0.60.27) · [0.60.27 更新说明](docs/RELEASE_06027.md)

单文件版可直接运行，首次启动需要约 1 GB 缓存空间。程序未签名，Windows 可能显示安全提示。

[![地精大战侏儒第 6 回合，机械法对阵术士，右侧为对局记录](docs/screenshots/battle.png)](docs/screenshots/battle.png)

### 对局界面

| 起手换牌 | 对局进行中 |
| :---: | :---: |
| [![经典版动物园对猎人起手换牌](docs/screenshots/match-mulligan.png)](docs/screenshots/match-mulligan.png) | [![经典版动物园对猎人第 4 回合](docs/screenshots/match-start.png)](docs/screenshots/match-start.png) |

[![选择随从站位，右侧显示卡牌详情](docs/screenshots/match-placement.png)](docs/screenshots/match-placement.png)

## 版本与卡组

在首页切换版本。三个版本均支持九个职业，共有 63 套预设卡组。

| 版本 | 可收藏卡牌 | 预设卡组 |
| --- | ---: | ---: |
| 经典（4944） | 383 张 | 18 套 |
| 纳克萨玛斯（6284） | 413 张 | 18 套 |
| 地精大战侏儒（7234） | 535 张 | 27 套 |

## 功能

- **对战**　支持本地 AI、混合 AI、纯大模型对战和双模型对战。混合模式由本地 AI 筛选候选动作，再由模型选择。
- **组牌**　可编辑卡组、查看费用曲线、导入和导出牌表。接入模型后可通过对话组牌，支持图片输入的模型还可读取牌表截图。
- **存档与回放**　可暂停对局、保存进度、读档续玩，或在结算后逐步回放。
- **历史战绩**　可按卡组查看胜率、净胜场和近期走势，也可按对手职业查看交手记录。

大模型功能需要自行配置。相关对局信息、组牌文字或截图会发送给所选服务商，可能产生费用。

## 界面截图

| 首页与版本选择 | 卡组库与费用曲线 |
| :---: | :---: |
| [![选择地精大战侏儒和机械法卡组](docs/screenshots/home.png)](docs/screenshots/home.png) | [![卡组库中的零件法牌表与费用分布](docs/screenshots/library.png)](docs/screenshots/library.png) |
| **编辑卡组** | **历史战绩（示例数据）** |
| [![编辑机械法卡组，查看已选卡牌](docs/screenshots/builder.png)](docs/screenshots/builder.png) | [![按卡组查看场次、胜率和净胜场](docs/screenshots/records.png)](docs/screenshots/records.png) |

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
