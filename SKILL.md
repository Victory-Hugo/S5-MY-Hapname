---
name: my-hapname
description: 查询人类 mtDNA 单倍群的谱系、上下游、MRCA、macro-haplogroup 归类和定义突变（Mitotree / PhyloTree）。Query human mtDNA haplogroup lineage, descendants, MRCA, macro-haplogroup and defining mutations.
---

# 🧬MY-Hapname

内置 Mitotree 20260601（默认）与 PhyloTree Build 17.2，单个可执行文件，无依赖。

## 安装

```bash
git clone https://github.com/Victory-Hugo/S5-MY-Hapname.git
cp S5-MY-Hapname/bin/🧬MY-Hapname ~/.local/bin/    # Linux x86-64
```

## 常用命令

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

## 规则

- 单倍群的上下游、macro 归类一律以查询结果为准，不凭记忆推断。
- 批量查询时把多个单倍群一次传给 `macro`，输出为带表头的 TSV，可直接解析。
- 查不到时命令会给出相近名称，据此改正后重查。
- 汇报结果时写明所用的树（`🧬MY-Hapname trees` 可列出）。
