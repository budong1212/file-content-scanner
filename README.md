# 📂 文件内容扫描器

一个用 **Rust + egui** 编写的跨平台桌面工具，可扫描文件夹内所有子文件夹中指定格式的文件，找出包含特定文本的文件，并将其复制到指定输出目录。

## 支持的文件格式

| 格式 | 扩展名 |
|------|--------|
| 网页 | `.html` `.htm` |
| 文本 | `.txt` `.csv` |
| Word | `.docx` `.doc`（旧格式降级处理）|
| Excel | `.xlsx` `.xls` |
| PowerPoint | `.pptx` `.ppt`（旧格式降级处理）|
| PDF | `.pdf` |

## 功能特性

- 🔍 **递归扫描**：自动遍历所有子文件夹
- ⚡ **多线程并行**：使用 Rayon 并行处理，充分利用多核 CPU
- 📊 **实时进度**：进度条 + 当前速度（文件/秒）+ 当前正在处理的文件
- 📁 **保留目录结构**：匹配文件复制到输出文件夹时保留原始相对路径
- 🔤 **大小写选项**：可选区分/不区分大小写
- ✅ **取消功能**：扫描过程中可随时取消
- 🇨🇳 **中文编码支持**：自动检测 UTF-8 / GBK / GB18030 编码

## 编译运行

### 前置条件

- [Rust 工具链](https://rustup.rs/)（推荐 stable 最新版）
- Windows / macOS / Linux 均支持

### 编译

```bash
git clone https://github.com/budong1212/file-content-scanner.git
cd file-content-scanner
cargo build --release
```

编译完成后，可执行文件位于：
```
target/release/file-content-scanner.exe   # Windows
target/release/file-content-scanner       # macOS / Linux
```

### 直接运行（开发模式）

```bash
cargo run
```

## 界面说明

| 控件 | 说明 |
|------|------|
| 输入文件夹 | 填入要扫描的根目录路径 |
| 输出文件夹 | 匹配文件将复制到此目录（自动创建）|
| 搜索内容 | 要查找的文本，例如 `123456` |
| 区分大小写 | 勾选后严格区分大小写 |
| 开始扫描 | 启动扫描 |
| 取消 | 中断正在进行的扫描 |
| 进度条 | 显示百分比进度 |
| 速度 | 实时显示每秒处理文件数 |

## 依赖库

| 库 | 用途 |
|----|------|
| `eframe` / `egui` | 跨平台 GUI |
| `walkdir` | 递归目录遍历 |
| `rayon` | 多线程并行处理 |
| `calamine` | Excel 文件解析 |
| `zip` | DOCX / PPTX 解包（ZIP格式）|
| `pdf-extract` | PDF 文本提取 |
| `encoding_rs` | 中文编码检测 |
| `crossbeam-channel` | 线程间消息传递 |

## License

MIT
