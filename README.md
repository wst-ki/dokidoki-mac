<div align="center">
  <img src="assets/icon-256.png" width="112" height="112" alt="DokiDoki Icon" />
  <h1>DokiDoki</h1>
  <p>原生 macOS 菜单栏随机提示音与微休息专注工具（Swift + 零依赖 Rust 核心）</p>

  <p>
    <a href="https://github.com/wst-ki/dokidoki-mac/releases/latest">
      <img src="https://img.shields.io/github/v/release/wst-ki/dokidoki-mac?label=Release&style=flat-square&color=14b8a6" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/platform-macOS%2015%2B%20(Apple%20Silicon)-0f172a?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/stack-Swift%20%2B%20Rust-0d9488?style=flat-square" alt="Swift + Rust" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-3b82f6?style=flat-square" alt="MIT License" />
    </a>
  </p>
</div>

在长时间学习、阅读、写作或编码时，每隔几分钟随机响起一声柔和的提示音，听到后**闭眼静息 10 秒左右**再继续手头事务——轻量利用大脑清醒间隙的「神经重放（Neural Replay）」与「变比率强化」维持高专注与记忆巩固。

---

## 界面预览

<p align="center">
  <img src="assets/screenshots/focus.png" width="300" alt="DokiDoki 专注面板" />
  &nbsp;&nbsp;&nbsp;
  <img src="assets/screenshots/settings.png" width="300" alt="DokiDoki 设置面板" />
</p>

---

## 核心特性

- **零依赖 Rust 柔和音色合成**
  - 内置 **温润颂钵**、**空灵水滴**、**柔和木琴** 三种音色，全部由 Rust 在内存中实时合成 **48 kHz / 16-bit 立体声 PCM WAV**。
  - 波形头部预留 **65 ms 静音 pre-roll**、使用 **25–40 ms 余弦慢起音**、**`tanh` 软饱和限幅**与 **60 ms 归零淡出**，避免蓝牙耳机 / 外接 DAC 唤醒爆音（pop/click）。
  - 通过独立 `AVAudioPlayer(data:)`（附 `NSSound` 兜底）播放并随系统当前默认输出设备切换，**不走系统提示音通道**，不会被勿扰/专注模式或系统提示音音量静音。
- **极致省电与低 WindowServer 负载**
  - 闲置/暂停阶段定时器彻底停摆（实测 **`0.0%` CPU**）；弹窗关闭即释放 SwiftUI `NSHostingController` 视图树；菜单栏默认按**分钟**显示（每分钟仅刷新一次），也可在右键菜单或设置中按需切换显示秒数。
- **不抢焦点的微休息胶囊浮层**
  - 微休息到来时在当前鼠标所在屏幕顶部居中显示半透明胶囊倒计时，支持跨桌面与全屏空间（`hidesOnDeactivate = false`、`.statusBar` 层级、刘海安全区适配），**右上角支持点击 `×` 立即关闭本次浮层**，全程不抢当前工作窗口焦点；也可在设置中彻底关闭浮层，只保留声音提醒。
- **双随机算法与快捷预设**
  - 支持 **流节奏**（三角分布 + 首轮预热保护 + 连续短间隔防扎堆重抽）与 **真随机**（均匀分布）两种调度模式。
  - 内置 **90/20 标准**、**45/10 轻量**、**无限专注** 与 **快速体验（15–30s）** 四种预设。
- **纯本地、零权限、零遥测**
  - 不请求录屏、辅助功能、麦克风、通知或联网权限；配置与每日统计仅保存在本地 `~/Library/Application Support/dev.wstki.DokiDoki/`（`config.json` 与按日自动轮转的 `stats.json`）。

---

## 下载与安装（macOS 15+ Apple Silicon）

1. 前往 [**Releases 最新版本**](https://github.com/wst-ki/dokidoki-mac/releases/latest) 下载 `DokiDoki-0.1.1-arm64.dmg`（或 `.zip`）。
2. 将 `DokiDoki.app` 拖入 **`/Applications`（应用程序）** 文件夹并启动。

> [!IMPORTANT]
> **首次打开需要在「系统设置」中允许使用（Gatekeeper 放行说明）**
>
> 由于当前 `v0.1.1` 使用本地 ad-hoc 签名（未接入 Apple Developer ID 公证），从浏览器下载的 `.dmg`/`.zip` 会带有 macOS 隔离标记，**首次双击时系统会拦截并提示无法验证开发者**。只需按以下任一方式放行一次即可正常使用：
>
> - **方式一：系统设置放行（推荐）**
>   1. 首次双击弹出提示后点击 **「完成」**；
>   2. 打开 **系统设置 → 隐私与安全性 → 安全性**；
>   3. 找到被拦截的 `DokiDoki.app`，点击 **「仍要打开（Open Anyway）」** 并用密码或 Touch ID 确认。
> - **方式二：终端一行移除隔离标记**
>   ```bash
>   xattr -cr /Applications/DokiDoki.app
>   ```
>
> 除首次运行授权外，本应用不需要任何系统敏感权限（无需辅助功能、录屏、麦克风或通知权限）。

---

## 灵感来源与科学依据

DokiDoki 的核心工作流灵感来自 [**择恩（zeenzeen.com）**](https://www.zeenzeen.com/) 推广的 [**「随机提示音 / 微休息」**](https://randomreminder.zeenzeen.com/) 专注方法及其 [**「科学与研究」**](https://www.zeenzeen.com/research/) 专栏。

> **独立实现声明**：DokiDoki 是一个**非官方、从零独立实现的开源 macOS 原生工具**，与 ZeenZeen 无任何隶属或合作关系。本项目的所有 Swift/Rust 源代码、流节奏防扎堆调度算法、UI 交互及内存合成音色均为独立原创，未复用原网站的任何音频素材、图标、代码或文本。

该方法背后的经典认知神经科学文献包括：

- **清醒神经重放 / 间隙效应（Waking Neural Replay / Gap Effect）**：短时清醒静息间歇期间，海马体—新皮层会以高频压缩重放刚刚学习的神经序列，加速巩固。[Buch et al. (2021), *Consolidation of human skill linked to waking hippocampo-neocortical replay*, **Cell Reports**, 35(10), 109193](https://doi.org/10.1016/j.celrep.2021.109193)
- **变比率强化（Variable-Ratio Schedule）**：不可预测的间隔反馈比固定间隔更能维持稳定的期待与行为投入。Ferster, C. B., & Skinner, B. F. (1957). *Schedules of Reinforcement*.
- **蔡格尼克效应（Zeigarnik Effect）**：短暂打断产生的未完成张力有助于快速重新锚定当前任务。Zeigarnik, B. (1927). *Das Behalten erledigter und unerledigter Handlungen*. *Psychologische Forschung*, 9, 1–85.
- **90 分钟超昼夜节律（BRAC）**：契合人体约 90 分钟高专注搭配约 20 分钟深度恢复的自然周期。Kleitman, N. (1963, 1982). *Basic Rest-Activity Cycle (BRAC)*.

---

## 从源码构建

仅需 **macOS 15+（Apple Silicon）**、**Command Line Tools**（`xcode-select --install`，**无需安装完整 Xcode**）与 **Rust**（[rustup.rs](https://rustup.rs/)）：

```bash
# 1. 运行 Rust 核心单元测试（调度器、配置持久化、全部 9 组波形校验）
cargo test --manifest-path rust/dokidoki-core/Cargo.toml

# 2. 构建、安装到 /Applications 并立即启动
./scripts/bundle.sh release --install --run

# 3. 打包分发的 DMG 与 ZIP（同时生成 SHA256SUMS.txt）
./scripts/bundle.sh release --dmg --zip
```

---

## 架构概览

```text
├── rust/dokidoki-core/        # 零第三方依赖 Rust 静态库 (libdokidoki_core.a)
│   └── src/
│       ├── rng.rs             # Xoshiro256++ (macOS arc4random_buf 熵源)
│       ├── config.rs          # C ABI 配置结构体与原子 JSON 持久化
│       ├── scheduler.rs       # 专注/微休息/大休息状态机、流节奏算法、防休眠跳变
│       ├── synth.rs           # 48 kHz 立体声软饱和 WAV 内存合成器
│       └── lib.rs             # C ABI 导出与单元测试
├── swift/
│   ├── bridge/dokidoki_core.h # C ABI 桥接头文件
│   └── Sources/               # AppKit + SwiftUI + AVFoundation 菜单栏应用
└── scripts/
    ├── make-icon.swift        # 生成矢量渐变 AppIcon.icns
    └── bundle.sh              # cargo + swiftc 打包、签名、安装、DMG/ZIP 脚本
```

---

## License

本项目采用 [MIT License](LICENSE) 开源。
