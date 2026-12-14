# ingest

> 本项目为个人自用工具，围绕我的工作流和本地环境设计，不以通用性和开箱即用为目标。

把 B 站视频的 AI 中文字幕（`ai-zh`）整理成一篇 Logseq 笔记。没有可用字幕时直接退出，不转录音频，也不调用模型。

```sh
ingest 'https://www.bilibili.com/video/BV1X9sA6FEjZ'
```

只接受完整的 BV 视频链接，不支持短链、AV 号或带 `p` 参数的分 P 链接。

## 安装与配置

先安装 Rust、`yt-dlp`、`ffmpeg` 和 `pi`，配好 pi 的模型凭据。在仓库根目录执行：

```sh
cargo install --path . --locked
dir="${INGEST_HOME:-$HOME/.ingest}"
mkdir -p "$dir"
cp -n config.example.toml "$dir/config.toml"
```

数据目录默认为 `~/.ingest/`，可用 `INGEST_HOME` 覆盖。编辑其中的 `config.toml`：

- `pi.model`：可用的模型名称。`pi.thinking` 可选。
- `logseq.graph_dir`：已有 `pages/` 的图谱绝对路径，不展开 `~`。

B 站字幕通常需要登录。将导出的 `cookies.txt` 放在 `config.toml` 旁。旧版配置需删除 `[whisper]` 段。

## 写入与去重

笔记写入 `pages/<课题>.md`，包含标签、生成日期和来源链接。**同名报错，不覆盖已有页面。**

写入后，数据目录下的 `links/<BV号>` 软链接指向该页面。链接有效就跳过，失效或删除后再运行会重新生成。去重按数据目录生效，不区分图谱。

## 开发

`cargo run` 默认使用仓库内的 `.ingest/`，显式设置的 `INGEST_HOME` 优先。手动调试时按上面的配置说明准备独立的测试图谱。

- `cargo test --locked`：离线测试，无需凭据。
- `cargo test --locked -- --ignored`：联网测试，需准备 `tests/fixtures/` 下的 `cookies.txt` 和 `transcript.txt`，**会产生模型调用费用**。
