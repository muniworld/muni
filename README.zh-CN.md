<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="300">
</picture>

### 直觉提议，证明决定。

**Muni 是一门小巧的编程语言，为在现实世界中、在人身边行动的 AI 而设计。**

**Rust 守护内存，Muni 守护 AI 的行为。** 两者都在运行之前发现错误。只要世界按照[声明](spec/guarantees.md)的方式运转，Muni 的证明就成立。

[![CI](https://github.com/muniworld/muni/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Status: experimental](https://img.shields.io/badge/status-experimental-e4442b)](spec/guarantees.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/muniworld/muni/good%20first%20issue?label=good%20first%20issues&color=00794a)](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **简体中文** · [Español](README.es.md) · [ไทย](README.th.md) · [Türkçe](README.tr.md)

</div>

![一个必须与人保持 0.8 米距离的机器人通过了证明；改动一个数字后，Muni 拒绝了它，并给出会靠得太近的情形。](assets/demo.gif)

我们希望 AI 能察觉人的犹豫并作出回应，却不希望把任何人的安全押在它是否猜对上。

在 Muni 中，你写下智能体能感知什么、可以做什么，以及什么绝对不能发生。

- **直觉层**读取“轻微的犹豫”这样的线索并提出行动。它可以是一张简单的表，也可以是大模型，而且**允许出错**。
- **证明核心**在程序运行之前，用几毫秒证明任何提议都无法打破你的规则。

如果某个提议在那一刻不能被证明是安全的，智能体就改做已被证明安全的动作。

## 来自一个故事

一个村子没有桥，只有四十二块踏脚石。孩子索里能听见人们的心情，但有时会猜错。老人穆尼几乎不说话，在任何人踏上石头之前，他都会一块一块地敲过去。

| 故事里 | Muni 里 |
| :--- | :--- |
| 能读懂人、也可能出错的索里 | 直觉层 |
| 在迈出第一步之前敲遍每一块石头 | 证明 |
| 柳树上每天拉一次的绳子 | 后备动作 |
| 递给每个怀疑者的手杖 | 任何人都能再次检查的内核 |

[阅读这个故事](docs/story.zh-CN.md)（约 5 分钟）

## 试一试

**[打开在线演练场](https://muniworld.github.io/muni/)**，直接在浏览器中试用。无需安装，你写的内容不会发送到任何地方。

要在自己的电脑上使用，请在 Linux 或 macOS 上运行：

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

在 Windows 上使用，或用 Rust 自行构建，请看 [muni-cli](https://github.com/muniworld/muni-cli#install)（英文）。

```bash
muni new greeter.muni
```

```bash
muni run greeter.muni --world worst
```

把文件中的 `1.3m` 改成 `1.2m` 再运行一次：Muni 会拒绝运行，并告诉你什么情况下会出错。

## 了解更多

- [示例](examples/)：机器人、房间、电池、充电桩、雨水箱
- [语言说明](spec/language.md)、[保证与局限](spec/guarantees.md)（英文）

Muni 是研究原型，请勿用它保障人身安全。本页只是简短介绍，最新内容以[英文版](README.md)为准。

## 参与进来

最简单的方式是花五分钟填写关于词语感受的[问卷](https://muniworld.github.io/muni/survey/)（英文、韩文）。不需要懂形式化证明。试着弄坏它、把你熟悉的系统写成示例、改进这份翻译，都很有帮助。请看 [CONTRIBUTING](CONTRIBUTING.md)，以及适合新手的 [good first issue](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)。可以用中文提交 issue。
