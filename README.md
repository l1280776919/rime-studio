<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="Rime Studio" width="96" height="96" />
</p>

<h1 align="center">Rime Studio</h1>

<p align="center">
  <strong>小狼毫输入法配置工作台</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Tauri-2.0-FFC131?logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Vue-3.5-4FC08D?logo=vue.js&logoColor=white" alt="Vue 3" />
  <img src="https://img.shields.io/badge/Rust-1.90+-000000?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/platform-Windows-0078D6?logo=windows&logoColor=white" alt="Windows" />
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="License" />
</p>

---

Rime Studio 是 [小狼毫 (Weasel)](https://rime.im/) 输入法的桌面配置工具，提供图形化界面来管理 Rime 的外观主题、自定义短语、词库和配置备份，替代手动编辑 YAML 配置文件。

## ✨ 功能

| 模块                 | 说明                                                                                  |
| -------------------- | ------------------------------------------------------------------------------------- |
| **概览与快速设置**   | 环境扫描、工具链检查、小狼毫/Git 安装引导，以及方案、按键、候选窗和雾凇组件的常用设置 |
| **方案管理**         | 查看、启用、复制和定位本机输入方案，维护 Rime 方案菜单                                |
| **配置中心与编辑器** | 集中查看用户目录中的 YAML / TXT / Lua（含子目录）；保存前校验 YAML、自动备份并保护未保存修改 |
| **主题配置**         | 6 套基础配色和 17 套 Happy Hues 配色，可选紧凑、标准、宽松尺寸，支持预览对比和 JSON 导入导出 |
| **短语**             | 自定义短语编辑器，表格增删改查、分页、列排序、搜索过滤、剪贴板批量导入导出            |
| **词库**             | 本地与在线词库导入、预览、导出和健康分析，支持 URL、搜狗细胞词库与 LMDG 资源          |
| **快照与备份**       | 按备注、名称、日期和类型查找备份，逐个文件对比差异，恢复前自动备份当前配置 |
| **用户词与同步**     | 从概览查看本机用户词库、搜索上次同步的快照、设置设备标识和同步目录 |
| **本地模型**         | 连接本地模型，提取短语与拼音编码，获取拼音习惯建议，辅助诊断部署报错 |
| **应用更新**         | 从 GitHub Releases 检查新版本并下载安装包                                             |
| **工作台主题**       | 默认使用 Happy Hues 03，支持明暗切换并记住选择。该主题只改变应用界面 |

## 📖 使用教程

### 首次使用

1. 启动 Rime Studio，在「概览与状态」确认当前输入方案和配置目录。
2. 未安装小狼毫时，点击「下载安装小狼毫」或「官网手动下载」。如果已安装但未被识别，点「已安装，指定路径」，填写 `WeaselDeployer.exe` 的完整路径。
3. 完成安装后按 `F5` 重新扫描。首次修改前，可点「创建备份」并填写备注。
4. 在概览调整候选词数、排列方向等选项会自动写入配置。进入「快速设置」可以搜索设置名称或字段名，用「只看修改」逐项检查。点击已改项目旁的撤销图标可单独还原该项。

### 保存与部署

- **保存**会写入文件。状态栏出现「已保存，待部署」时，点击顶栏的「部署更改」让小狼毫重新加载已保存的配置。
- **保存并部署**先保存当前页的修改，再部署。顶栏的部署按钮只处理已写入磁盘的配置。
- 侧栏圆点和底部的未保存页数帮助你找回草稿。切换页面时，快速设置、主题、短语等页面会在本次运行中保留修改。离开「配置中心」前会要求确认是否放弃未保存的文件。
- 点击窗口关闭按钮会隐藏到系统托盘。从托盘退出时，如果还有未保存的草稿，可以选择「继续编辑」。

### 配置外观

1. 只想缩小候选框时，打开「主题配置」或从概览点击「尺寸与配色」，选择「紧凑」。这一步保留已保存的配色、字体名称、排列方向、拼音位置和每页词数。可点「对比已保存」查看差异。
2. 在「配色方案」选择内置主题。勾选「预设使用紧凑尺寸」后，选用内置配色时会一并缩小候选窗。检测到自定义尺寸或手动调过尺寸后，默认保留该布局。同名旧主题可点「使用新版配色」单独更新颜色。
3. 用拼音、翻页和「注释」检查词长、序号和注释。狭窄区域会按比例缩放，点击右下角的放大图标可按原始大小查看。预览使用内置样例，实际词条、字形和大小还受输入方案、系统字体与显示缩放影响。
4. 在「字体与布局」微调字号、留白、间距和圆角。将序号或注释字号设为 0 可以隐藏对应内容。要修改内置配色，在「颜色微调」点击「复制并编辑」。保存前可用「预览变更」检查 `weasel.custom.yaml` 的差异。
5. 点击「保存并部署」，等待小狼毫部署完成，再用「输入验证」检查实际效果。

| 尺寸 | 候选字号 | 序号与注释字号 | 左右 / 上下留白 | 候选间距 | 高亮左右 / 上下留白 |
| --- | --- | --- | --- | --- | --- |
| 紧凑 | 11 pt | 9 pt | 6 / 4 | 10 | 4 / 2 |
| 标准 | 12 pt | 10 pt | 8 / 6 | 14 | 5 / 3 |
| 宽松 | 14 pt | 11 pt | 10 / 8 | 18 | 6 / 4 |

间距和留白按小狼毫配置值列出。布局读取 `weasel.yaml` 和 `weasel.custom.yaml`，只把修改的尺寸写入 `style/layout` 和相应字号字段。`candidate_spacing` 控制候选间距，`spacing` 控制拼音区与候选区的间距。小狼毫会根据高亮留白限制最小间距。

「导入 / 导出」支持带透明度的配色和尺寸。新版 JSON 用 `layout_version: 2` 区分两种间距，导入旧文件时优先使用原横向间距。重名时会创建副本。

### 迁移到新电脑

1. 在「快照与备份」页打开「配置迁移助手」，选择配置、方案、词库、短语和 Lua 类别，生成 ZIP 迁移包。
2. 打开导出文件夹，将迁移包复制到新电脑；包内可能有私人短语，请仅交给可信设备。
3. 新电脑打开助手的「导入迁移包」，选择 ZIP 并勾选要导入的文件。同名但内容不同的文件默认不勾选，保留本机配置。
4. 点击「检查依赖并预览所选变更」，处理缺失方案、词库或 YAML 错误后再导入。改变选择或磁盘文件后需要重新预览。
5. 导入前自动创建不会被自动清理的手动安全备份；写入失败时尝试回滚已写文件，保留外部程序随后写入的内容并报告冲突。
6. 导入完成后点击部署，再用实际输入确认效果。

迁移只包含用户目录的文本文件，排除 `build/`、`sync/`、`*.userdb`、`*.userdb.txt`、设备标识 `installation.yaml` 和二进制模型。用户词需要先通过 Rime 同步，再单独转移同步目录；助手显示的历史快照不代表最新输入已经同步。

支持 Rime Studio 生成的 ZIP，压缩包最大 64 MiB、单文件最大 64 MiB、展开内容最大 256 MiB、最多 1000 个文件。依赖检查覆盖静态 YAML 引用，不能验证动态 Lua、插件或二进制模型；共享方案和这些额外资源需要在新电脑另行安装。

### 管理短语

1. 在「自定义短语」页点击「添加短语」，输入短语、编码和权重。可按列排序，或搜索短语和编码。
2. 点击「批量导入」，粘贴每行一条的文本。用 Tab、逗号或空格分隔三列，权重可省略，默认值为 1。
3. 按 `Ctrl+Enter` 预览。点击报错行可定位原文。要跳过错误行，需明确勾选只导入有效短语。
4. 选择「追加导入」或「合并去重并导入」。合并会为相同短语和编码保留最高权重。
5. 按 `Ctrl+S` 保存到 `custom_phrase.txt`，部署后可实际输入测试。

### 管理词库

1. 切换到「词库管理」页，查看所有 `.dict.yaml` 文件
2. 点击词库行展开健康分析（条目数、重复行、低权重项）
3. 可删除不需要的词库文件

### 备份恢复

1. 在「概览与状态」或「快照与备份」点击「创建备份」。配置快照包含 YAML、YML、TXT 和 Lua 文件，排除 `build/`、`sync/`、`*.userdb` 和链接目录。
2. 在「快照与备份」按备注、日期、名称或类型查找，点击「对比差异」选择文件，长差异可翻页。
3. 点击「恢复」并确认。应用会先为当前配置创建安全备份。恢复完成后，部署并检查效果。

### 查看用户词库

在「概览与状态」点击「用户词库」，可查看本机数据库和上次同步的快照。点击「查看词条」可按编码或词条搜索。尚未同步的输入不会出现在快照中。若有自定义同步目录，可在「同步设置」中修改，留空恢复默认的 `sync/` 目录。

### 编辑 YAML 配置

1. 在「配置中心」选择核心配置，或在「全部文件」按名称、路径搜索文件。
2. 按 `Ctrl+F` 查找，修改后按 `Ctrl+S` 保存。YAML 校验失败时会显示错误位置并保留草稿。
3. 切换文件、重新读取或离开编辑器时，应用会提示确认是否丢弃修改。按 `F5` 扫描环境不会重载整个窗口。

### 保存冲突与真实输入验证

- 配置编辑器、短语表和 Lua 编辑器会在保存前比较磁盘版本。
- 文件被外部编辑器、同步软件或其他页面改动时，会显示读取时的内容、磁盘最新内容和草稿。
- 关闭冲突窗口会保留草稿；选择「丢弃草稿并重新加载」会读取外部版本；选择「用草稿覆盖」会再次核对版本并在写入前备份。
- 点击顶栏的「输入验证」，切换到系统小狼毫，实际输入短语并检查方案和 Lua。应用只在内存中保存测试文本，关闭即清空。
- 「模拟预览」使用内置词条，可在部署前查看候选窗样式。

### 环境诊断与反馈

1. 在概览页或部署失败提示中点击「环境诊断」。
2. 查看部署器的识别来源、候选路径和失败原因；识别优先级为手动指定、注册表、安装目录、开始菜单。
3. 配置检查覆盖启用方案的源文件、依赖方案和词库 YAML 头，同时读取小狼毫共享目录中的默认资源。用户配置语法错误可定位到编辑器行号。
4. 检查不会执行 Lua，也不替代实际部署；依赖遍历限制为 128 个文件，单个 YAML 头限制为 2 MiB，超过限制会明确提示。
5. 点击「复制脱敏报告」，将版本、识别统计和错误类别粘贴到 issue。报告不包含路径、文件名、配置正文、词条和原始日志。

### 快捷键

快速设置中的翻页键和候选选择键会补充到方案原有快捷键中，保留雾凇默认的 Tab / Shift+Tab 音节移动等功能。旧版保存造成的按键覆盖会在下一次保存快速设置或方案列表时自动迁移；已有的自定义 Tab 行为会保留。

如果升级前 Tab 已失效，可在快速设置中修改一项设置后点击「保存并部署」，或保存方案列表后部署。迁移可在保存前预览，写入前会自动备份。手工编写的独立按键覆盖列表仍按原有配置生效。

按键追加列表中的 `__include`、`__patch` 和嵌套 `__append` 会保留，由 Rime 在部署时解析。旧覆盖列表如果还被索引补丁（如 `key_binder/bindings/@0`）或动态引用依赖，会保留原列表结构；这类配置不会自动恢复默认继承，需在编辑器中核对引用和索引后手动调整。

| 操作              | 说明                               |
| ----------------- | ---------------------------------- |
| `Ctrl+K` | 打开或关闭快捷命令，可搜索页面、设置、操作和配色 |
| `↑` / `↓`、`Enter`、`Esc` | 在快捷命令中选择、执行、关闭 |
| `F5` / `Ctrl+R` | 重新扫描环境，保留当前窗口中的草稿 |
| `Ctrl+S` | 保存当前页设置、方案菜单、主题、模型配置、短语或正在编辑的配置文件、Lua 脚本 |
| `Ctrl+F` | 在配置编辑器中查找文本 |
| `Ctrl+Enter` | 在短语导入窗口预览解析结果 |

## 🛠️ 技术栈

| 层级     | 技术                                           |
| -------- | ---------------------------------------------- |
| 桌面框架 | [Tauri 2](https://tauri.app/)                  |
| 前端     | Vue 3 + TypeScript + Vite 6                    |
| 组件库   | [Element Plus](https://element-plus.org/) 2.14 |
| 后端     | Rust                                           |
| 图标     | Element Plus 图标                              |

## 📋 前置要求

- **Windows 10/11**
- [Node.js](https://nodejs.org/) 22.18 以上的 22.x 或 24 及以上版本，使用 npm 安装锁定依赖
- [Rust](https://www.rust-lang.org/tools/install) ≥ 1.90，使用 MSVC 工具链
- [Tauri Windows 开发环境](https://v2.tauri.app/start/prerequisites/) 所需的 Microsoft C++ Build Tools 和 WebView2
- [Git](https://git-scm.com/)（用于 rime-ice 安装功能）
- [小狼毫输入法](https://rime.im/download/)（可选，未安装时应用会引导下载）

## 🚀 快速开始

```bash
git clone https://github.com/l1280776919/rime-studio.git
cd rime-studio
npm ci
npm run version:check   # 校验应用版本和 Tauri 前后端依赖
npm run tauri dev       # 开发模式
npm run tauri build     # 生产构建
```

构建产物在 `src-tauri/target/release/bundle/` 目录下。

## 📁 项目结构

```
rime-studio/
├── src/                          # Vue 前端
│   ├── pages/
│   │   ├── OverviewPage.vue      # 概览页
│   │   ├── QuickSettingsPage.vue # 快速设置
│   │   ├── SchemasPage.vue       # 方案管理
│   │   ├── ConfigEditorPage.vue  # 配置中心
│   │   ├── AppearancePage.vue    # 外观配置
│   │   ├── PhrasesPage.vue       # 短语管理
│   │   ├── DictionariesPage.vue  # 词库管理
│   │   ├── AiAssistantPage.vue   # 本地模型
│   │   ├── BackupsPage.vue       # 备份管理
│   │   └── AboutPage.vue         # 关于页
│   ├── composables/
│   │   ├── useTheme.ts           # 主题管理（亮/暗模式）
│   │   ├── useQuickSettings.ts   # 设置读取、合并与按组保存
│   │   ├── usePageDraft.ts       # 未保存页面登记
│   │   ├── useErrorHandler.ts    # 统一错误处理
│   │   └── useDictionaries.ts    # 词库操作封装
│   ├── router.ts                 # Hash 路由
│   ├── stores/studio.ts          # 环境、部署、备份状态
│   ├── components/
│   │   ├── dictionaries/         # 在线词库、URL 导入和 LMDG 面板
│   │   └── layout/
│   │       ├── AppSidebar.vue    # 侧边栏导航
│   │       ├── AppTopbar.vue     # 顶部工具栏
│   │       └── AppStatusbar.vue  # 底部状态栏
│   ├── utils.ts                  # 公共工具函数
│   ├── App.vue                   # 应用入口 + 布局协调
│   ├── styles.css                # 全局样式 + 暗色模式
│   ├── types.ts                  # TypeScript 类型定义
│   └── main.ts                   # 入口
├── src-tauri/                    # Rust 后端
│   ├── src/
│   │   ├── lib.rs                # 模块声明 + run()
│   │   ├── main.rs               # 入口
│   │   ├── types.rs              # 类型定义（RimeError）
│   │   ├── commands/             # Tauri 命令模块
│   │   │   ├── mod.rs            # 命令注册 + run_blocking
│   │   │   ├── system.rs         # 系统命令
│   │   │   ├── settings.rs       # 快速设置命令
│   │   │   ├── appearance.rs     # 外观配置命令
│   │   │   ├── phrases.rs        # 短语管理命令
│   │   │   ├── dictionaries.rs   # 词库管理命令
│   │   │   ├── backup.rs         # 备份管理命令
│   │   │   ├── schemas.rs        # 方案管理命令
│   │   │   └── app_update.rs     # 应用更新命令
│   │   └── backend/              # 业务逻辑层
│   │       ├── mod.rs
│   │       ├── system.rs
│   │       ├── appearance.rs
│   │       ├── settings.rs
│   │       ├── phrases.rs
│   │       ├── dictionaries.rs
│   │       ├── dictionary_parse.rs
│   │       ├── dictionary_online.rs
│   │       ├── backup.rs
│   │       ├── schemas.rs
│   │       ├── config_editor.rs
│   │       ├── core.rs
│   │       ├── http.rs
│   │       ├── proxy.rs
│   │       ├── downloads.rs
│   │       └── yaml_patch.rs
│   ├── Cargo.toml
│   └── tauri.conf.json           # Tauri 配置
├── .github/workflows/ci.yml      # CI 流水线
└── package.json
```

## 🔧 Tauri 命令

| 命令                                                                                | 说明                           |
| ----------------------------------------------------------------------------------- | ------------------------------ |
| `scan_rime_environment`                                                             | 扫描 Rime 环境信息             |
| `deploy_rime`                                                                       | 调用 WeaselDeployer 重新部署   |
| `install_rime_ice`                                                                  | 通过 plum 安装 rime-ice 方案   |
| `download_rime_installer`                                                           | 从 GitHub 下载最新小狼毫安装包 |
| `launch_rime_installer`                                                             | 启动已下载的安装程序           |
| `get_appearance_config`                                                             | 读取外观配置                   |
| `save_appearance_config`                                                            | 保存外观配置                   |
| `get_custom_phrases` / `save_custom_phrases`                                        | 自定义短语读写                 |
| `list_dictionaries` / `get_dict_health` / `delete_dictionary`                       | 本地词库管理                   |
| `get_dictionary_overview` | 一次读取本地词库列表与当前方案的词库配置 |
| `get_sync_config` / `list_userdb_entries` | 查询设备同步设置、分页搜索用户词快照 |
| `preview_*_import` / `import_*` / `export_dictionary`                               | 词库预览、导入和导出           |
| `list_backups` / `create_backup` / `restore_backup` / `delete_backup`               | 备份管理                       |
| `list_schemas` / `copy_schema` / `set_active_schema`                                | 输入方案与方案菜单管理         |
| `list_yaml_config_files` / `read_config_file_content` / `write_config_file_content` | 经过路径校验的 YAML/TXT/Lua 编辑（含子目录） |
| `preview_backup` / `cancel_deploy` / `open_sync_dir` | 备份 diff、取消部署、打开同步目录 |
| `preview_appearance_config` / `preview_rime_ice_settings`                           | 保存前 diff 预览               |
| `list_system_fonts`                                                                 | 列出本机字体                   |
| `scan_dictionary_health`                                                            | 后台加载搜狗词库健康           |
| `open_app_log_dir`                                                                  | 打开应用日志目录               |
| `open_*_dir`                                                                        | 在资源管理器中打开目录         |

## 🤝 持续集成

- 向 `master` 推送或创建 Pull Request 时运行版本检查、前端构建、Rust fmt、Clippy、check 和测试
- Rust 检查使用 `Cargo.lock` 的 `--locked` 模式，防止 CI 静默更新依赖
- 推送 `v*` 标签时，在所有检查通过后构建 MSI/NSIS，再创建 GitHub Release

## 🐛 反馈

请使用 [Issue 模板](https://github.com/l1280776919/rime-studio/issues/new/choose) 报告问题或提出建议。
问题报告中不要粘贴私人短语、词库内容、用户名或完整本机路径。

## 📄 开源许可

[MIT](LICENSE) © [l1280776919](https://github.com/l1280776919)
