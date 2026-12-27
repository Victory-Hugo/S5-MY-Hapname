# 🧬MY-Hapname

[中文](README.md) | [English](README_EN.md)

人类 mtDNA 单倍群命名查询与标准化工具，内置 **Mitotree 20260601** 与 **PhyloTree Build 17.2** 两棵树。
用 Rust 编写，单个可执行文件，不需要 Python，也不需要任何外部数据。

## 安装

Linux x86-64 可直接使用仓库里编译好的二进制：

```bash
git clone https://github.com/Victory-Hugo/S5-MY-Hapname.git
mkdir -p ~/.local/bin && cp S5-MY-Hapname/bin/🧬MY-Hapname ~/.local/bin/
```

其他平台从源码编译（需要 Rust 工具链）：

```bash
cargo build --release      # 产物为 target/release/my-hapname
cp target/release/my-hapname bin/🧬MY-Hapname
```

## 使用

```bash
🧬MY-Hapname --help
```

```bash
🧬MY-Hapname trees                         # 列出内嵌的树
🧬MY-Hapname lineage H1a1                  # 从根到 H1a1 的上游路径
🧬MY-Hapname info H1a1                     # 层级、突变、macro 等汇总
🧬MY-Hapname children H1a                  # 直接下游
🧬MY-Hapname descendants H1a --depth 2     # 两层以内的全部下游
🧬MY-Hapname mrca H1a1 H2a                 # 最近共同祖先
🧬MY-Hapname find "H1a*"                   # 按名称搜索
🧬MY-Hapname mutation A235G                # 按定义突变搜索
🧬MY-Hapname macro M7b1a H1a1 D4a1         # macro-haplogroup 归类（v1 / v2）
🧬MY-Hapname by-macro D                    # 反查 macro D 下的单倍群
🧬MY-Hapname newick H1a > H1a.nwk          # 导出 Newick 子树
🧬MY-Hapname -t phylotree17 lineage H1a1   # 改用 PhyloTree Build 17
🧬MY-Hapname --json info H1a1              # JSON 输出
```

默认使用 Mitotree，`--tree` / `-t` 切换（可用唯一简写，如 `phylo`、`mito`）。
单倍群名不区分大小写，并套用 PhyloTree 的旧写法别名表（如 `A+152` → `A_T152C`）。
全局选项 `--tree`、`--json` 写在子命令之前。

全部子命令：`lineage` `ancestors` `parent` `children` `siblings` `info` `macro` `by-macro` `macro-groups`
`descendants` `leaves` `mrca` `path` `distance` `mutations` `is-descendant` `find` `mutation` `newick`
`table` `trees`。

## Rust 调用

```rust
let tree = my_hapname::tree("mitotree")?;
tree.lineage("H1a1")?;
tree.mrca(&["H1a1", "H2a"])?;
tree.get("M7b1a")?.macro_group(2);
```

在 `Cargo.toml` 中添加：

```toml
my-hapname = { git = "https://github.com/Victory-Hugo/S5-MY-Hapname.git" }
```

## 从 1.x（Python 版）迁移

- 命令名由 `my_hapname` 改为 `🧬MY-Hapname`，子命令、参数和结果不变；帮助和提示信息改为纯中文。
- Python 接口（`from my_hapname import ...`）不再提供，改用上面的 Rust 库或命令行的 `--json`。
- 无效的正则表达式现在给出错误提示，不再抛出异常堆栈。

## 许可

MIT
