# ARTEX Rust 桌面版重构

[한국어](README.md) · [English](README.en.md) · **简体中文**

开发和验证工作遵循[技术栈与工作规范](AGENTS.md)。

版本命名规则：从 v0.2.0 开始去掉 `preview` 后缀，使用常规版本号。已发布的 `v0.2.0-preview.7` 及更早标签和文件保持不变。下方下载链接指向当前已公开的版本。

Windows 图形兼容性：从 v0.2.0 开始使用 DX12 GPU，并提供 Windows 内置 WARP CPU 回退。可用 `--renderer software` 明确选择 CPU 渲染。已发布的 preview.7 尚不包含此修改。参阅[兼容性说明](docs/windows-graphics-compatibility.md)，目前以韩语提供。

同一应用配置下的所有项目共享 LLM 连接、默认模型、常规设置、智能体、工具/MCP 和技能。Bypass 及分析和对话记录按项目保存。旧版设置导入和新项目格式的兼容边界请参阅[更新说明](docs/download-and-run.md)和[共享设置指南](docs/shared-application-settings.md)，目前以韩语提供。

当前版本为 **v0.2.5**，无需先创建项目即可打开并保存共享设置（模型、智能体、工具、MCP、技能和应用设置），使项目概览的两张卡片宽度相同、间距一致，并将添加分析目标的按钮移入分析目标卡片。请参阅[更新与验证范围](docs/release-0.2.5.md)。此前 **339/339** 的结果属于[preview.6固定验收记录](docs/release-preview6.md)，不代表整个新结构已获得稳定版认证。

在**分析目标 → 选择目标 → 报告**中查看和导出检查记录、发现项、修复优先级和未验证项目。对话在项目内独立管理。请参阅[新结构说明](docs/project-target-design-20261204.md)，目前以韩语提供。

GitHub：[froiibn/ARTEX-Desktop](https://github.com/froiibn/ARTEX-Desktop)。项目目前处于**公开 Windows 构建分发阶段**。Windows `v0.2.5` 版本及其对应源代码已通过 Releases 提供，无需登录即可下载。根据[处理方针](docs/license-policy.md)，不将原版 README 的单独使用限制采纳为本派生项目的附加许可证条件。仓库已于 2026-10-15 转为公开。保存旧开发历史及 `preview.1` 的 GitHub 仓库已删除；GitHub 提供整理后的源码及已验证的 Windows 构建。请参阅[仓库历史说明](docs/repository-history.md)。原版 ARTEX 的作者是 **Autumn-27**。请参阅[原作者、来源与修改说明](ARTEX_NOTICE.zh-CN.md)。

当前开发目标是在单个 Rust 进程中运行的原生桌面应用。原生 UI、对象模型与 SQLite 存储、LLM 服务及工具执行服务都在同一应用内运行。基本界面的运行不需要 Go、Node/npm、WebView 或 PostgreSQL 服务器。Python、Nmap 等外部工具在使用相应功能时仍需单独准备。

本项目旨在通过本地工作空间管理 LLM 辅助安全测试中的任务、智能体、81 个已注册工具、资产、证据和报告。请参阅[项目目的](docs/project-purpose.zh-CN.md)。

## 以防御性安全为目的公开

本项目希望帮助没有安全专业背景的用户，通过模拟渗透测试分析自己开发或运营的服务中的漏洞，理解发现的问题，并通过修复和安全加固采取应对措施。通过降低漏洞发现、修复及修复后复测的门槛，让普通用户也能更安全地管理自己的服务。

本项目公开发布，以支持对用户拥有或已获得明确测试授权的服务进行安全检查，提高其防御能力。目前提供 Windows 预览版。

## 为什么重构为桌面应用

安装 Docker、配置容器、搭建 Web 服务器和 PostgreSQL 等准备工作，给非开发者和普通用户带来了使用门槛。重构的核心目的是减少这些准备工作，让**没有开发知识的用户也能像使用普通桌面程序一样使用 ARTEX**。

用户下载并解压可执行程序包，启动应用，配置工作空间和 LLM 模型后即可开始使用。保留原版智能体工作流程，同时将对话、工具执行、审批、停止执行及结果查看整合到一个应用中。

- **简化启动准备：** 基本应用运行不需要另行安装或管理 Docker、Web 服务器和 PostgreSQL。
- **本地工作管理：** 使用内置 SQLite 保存对话、任务、资产关系和执行记录，大型证据以文件保存，并在同一工作空间中关联智能体共享的信息。
- **整合执行控制：** 在桌面界面中管理用户电脑上的工具执行、审批、进度、停止执行和结果查看。
- **统一开发与分发结构：** UI 与应用服务在同一 Rust 进程内运行，以共用代码支持 Windows、macOS 和 Arch Linux。目前完成预览分发和实际 GUI 验证的平台是 Windows x64。

工作空间数据保存在本地。使用 LLM、远程 MCP 或 Web 请求时，会与配置的服务或目标通信。背景与架构对比请参阅[项目目的](docs/project-purpose.zh-CN.md)。

## 提示词的英文转换

不同 LLM 模型对指令的理解和工具调用方式存在差异，因此即使使用相同的提示词，也无法保证与原系统完全相同的行为。考虑到这些差异，内置提示词已转换为英文，同时保留原版的角色、上下文、工作规则和工具契约。实际行为需结合所选模型和配置进行确认。对话和报告默认使用韩语，用户希望时可使用英语。

## 目录

- `desktop/native`：当前 Rust UI，以及原生验证和打包脚本
- `desktop/native-core`：应用服务
- `desktop/crates`：存储、领域逻辑、运行时、宿主服务、工具和数据迁移等共用 Rust 库
- `desktop/contracts`：构建中包含的固定契约
- `docs`：设计、原版兼容契约、81 个工具的映射和平台检查
- `scripts`：用于比较原版 Go/Web 数据结构和行为的开发工具
- `desktop/dist`：分发产物
- `.github/workflows/native-rust.yml`：当前 Rust 实现的各操作系统手动验证工作流
- `desktop/scripts`、`desktop/tests`、`scripts`：工具、提示词及原版契约的比较验证和契约维护工具

此前的 Tauri/React 应用和独立引擎客户端已从当前工作树中移除。[未使用代码清理记录](docs/unused-code-cleanup.md)（韩语）记录了移除范围和恢复基准。原版 Go/Web 仓库单独保留。

## 下载构建版本

在 [Windows x64 v0.2.5](https://github.com/froiibn/ARTEX-Desktop/releases/tag/v0.2.5) 的 Assets 中下载 `ARTEX-Desktop-v0.2.5-windows-x64.zip`。完整解压后运行 `ARTEX-Windows-x64/ARTEX.exe`。基本应用运行不需要源码构建工具。同一发布版本还提供对应的源码 ZIP 和 `SHA256SUMS.txt`。

该版本为未签名的 Windows 版本，不包含安装程序或自动更新。目前尚未提供 macOS 和 Linux 可执行文件。请参阅[首次运行指南](docs/download-and-run.md)（韩语）。

## 简单使用方法

项目集中管理分析目标、对话和检查结果，存储位置由应用管理。以下按钮名称与韩语界面一致。

1. **启动：** 完整解压 ZIP，运行 `ARTEX.exe`。
2. **创建项目：** 输入名称，点击 **프로젝트 만들기**（创建项目）。以后从左侧 **내 프로젝트**（我的项目）列表选择。使用 **새 프로젝트**（新建项目）创建其他项目。
3. **连接 AI：** 在 **환경 설정 → LLM 모델**（设置 → LLM 模型）填写服务的 API 格式、地址、模型和 API 密钥。勾选 **기본 모델로 사용**（设为默认模型），点击 **저장하고 연결 확인**（保存并检查连接）。**분석 기능 확인** 可检查工具调用响应。同一应用配置下的所有项目共享这些设置。
4. **登记目标：** 在 **분석 대상**（分析目标）添加自己的域名或 IP，确认授权范围。点击 **이 대상으로 대화 만들기**（为此目标创建对话）。也可在 **대화**（对话）单独创建对话。没有选择目标的对话不会创建分析请求。
5. **检查网站：** 将以下地址替换为自己拥有或已获测试授权的目标。

   > https://example.com 是我运营的网站。请轻量检查公开页面的 HTTPS 和安全响应头。不要进行批量请求、登录攻击或数据修改。先说明检查计划。

6. **查看结果：** 在 **실행 승인**（执行审批）审阅请求，在 **대화** 查看回复和工具结果，在目标详情查看进度、证据和问题。在目标的 **보고서**（报告）页点击 **현재 저장 결과로 보고서 발행**（根据当前已保存结果发布报告），查看和导出检查记录、发现项、修复优先级和未验证项。首次使用可保持 **Bypass** 关闭，亲自审批执行。
7. **停止并稍后继续：** 点击 **대화의 분석 중지·정리**（停止并清理此对话的分析）或 **대상 실행 중지·정리**（停止并清理目标执行），确认清理结果。以后从列表重新打开项目即可查看记录。仅打开项目不会启动分析。

提示无默认模型时，确认第 3 步已保存并选定默认模型。缺少 Nmap、Python 等外部工具时，需要另行安装。参阅[项目指南](docs/project-library.md)和[更新说明](docs/download-and-run.md)，目前以韩语提供。

## 从源码构建并运行

准备 Rust stable、Python 3.11 或更新版本和操作系统对应的原生构建工具。在 Windows 上，从克隆的仓库目录运行：

```powershell
python desktop/native/scripts/build.py
& .\desktop\dist\ARTEX-Windows\ARTEX.exe
```

Windows 构建始终生成并替换 `desktop/dist/ARTEX-Windows/ARTEX.exe`。macOS/Linux 使用同一构建命令，分别生成 `desktop/dist/ARTEX-macOS/artex-native` 和 `desktop/dist/ARTEX-Linux/artex-native`。Cargo 中间文件统一保存在 `desktop/target`。这些本地构建不纳入 Git，也不代替正式发行包验证。请参阅[配置与运行](desktop/native/README.md)、[验证状态](desktop/native/STATUS.md)和[平台限制](docs/desktop-platform-audit.md)（韩语）。macOS 和 Arch Linux 的实机构建及 GUI 验证仍需另行完成。

在仓库目录运行完整原生验证：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File desktop/native/scripts/verify.ps1 -FullRegression
```

## 原版源码与 Git

本目录是独立的 Git 仓库，源码基准上传至公开 GitHub 仓库 `froiibn/ARTEX-Desktop`。原版 Go/Web 仓库及本地化修改历史在此开发工作目录之外的独立 checkout 中管理，不包含在本仓库中。请参阅韩语[仓库分离管理说明](docs/repository-separation.md)。可执行文件、真实或测试工作空间、API 密钥、生成的日志和测试报告不上传至 Git。仅在本地保存的 `desktop/dist` 可执行文件不包含在克隆结果中；新克隆请按上述标准构建命令构建。

常规 Cargo 构建不读取原版仓库。只有 `scripts/validate-desktop-contracts.mjs` 等比较和生成工具默认使用 `../original`。如需指定其他原版源码目录，可设置 `ARTEX_ORIGINAL_ROOT` 环境变量。契约生成工具会重写输出文件，因此只读验证时不要运行生成器。原版 Web 开发依赖仅用于基于 Node 的原版比较工具。

此前验证结果中的绝对路径作为历史证据保留。`.resume` 临时脚本也可能使用当时的路径；当前工作请使用 `desktop/native/scripts`。用户数据和 API 密钥与本源码目录分开管理。

本地对象关系、对话、任务和执行记录使用应用内置的 SQLite；大型证据及工具工作文件仍以文件保存，无需安装独立数据库服务器。迁移、原始数据保留和验证范围见 [SQLite 存储设计](docs/sqlite-storage.md)。

SQLite 迁移适用于当前开发源码；现有 GitHub 发布的可执行文件不会自动更新。
