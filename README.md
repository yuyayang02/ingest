# ingest

把 B 站视频的 AI 中文字幕（`ai-zh`）整理成一篇 Logseq 笔记。

```sh
ingest 'https://www.bilibili.com/video/BV1X9sA6FEjZ'
```

只支持完整的 BV 视频链接，不支持短链、AV 号或带 `p` 参数的分 P 链接。没有可用字幕时退出，不调用模型。

## 安装与配置

安装 Rust、`yt-dlp` 和 `pi`，配置好 `pi` 的模型凭据后，在仓库根目录执行：

```sh
cargo install --path . --locked
dir="${INGEST_HOME:-$HOME/.ingest}"
mkdir -p "$dir"
cp -n config.example.toml "$dir/config.toml"
```

编辑数据目录（默认 `~/.ingest/`，可用 `INGEST_HOME` 指定）下的 `config.toml`：

- `pi.model`：模型名称。`pi.thinking` 可选。
- `logseq.pages_dir`：已有的 Logseq 页面目录的绝对路径，如 `/data/graph/pages`，不展开 `~`。

B 站字幕通常需要登录。将导出的 `cookies.txt` 与 `config.toml` 放在同一目录。

## 写入与去重

笔记写入 `<pages_dir>/<课题>.md`，包含标签、日期和来源链接。**同名报错，不覆盖已有页面。**

数据目录下的软链接 `links/<BV号>` 指向笔记。链接有效时跳过生成，删除链接或移动笔记后可重新生成。去重不区分图谱。

## 开发

`cargo run` 默认使用仓库内的 `.ingest/`，可用 `INGEST_HOME` 覆盖。

- `cargo test --locked`：离线测试，无需凭据。
- `cargo test --locked --lib -- --ignored`：用本机 `yt-dlp` 离线验证字幕协议。
- `cargo test --locked --test pipeline -- --ignored`：联网测试，需要 `tests/fixtures/cookies.txt`，**会产生模型调用费用**。
