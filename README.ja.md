<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="300">
</picture>

### 直感が提案し、証明が決める。

**Muni は、現実の世界で、人のそばで動く AI のための小さなプログラミング言語です。**

**Rust がメモリを守るように、Muni は AI の行動を守ります。** どちらも、実行する前に誤りを見つけます。Muni の証明は、世界が[宣言したとおり](spec/guarantees.md)に動くかぎり成り立ちます。

[![CI](https://github.com/muniworld/muni/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Status: experimental](https://img.shields.io/badge/status-experimental-e4442b)](spec/guarantees.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/muniworld/muni/good%20first%20issue?label=good%20first%20issues&color=00794a)](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[English](README.md) · [한국어](README.ko.md) · **日本語** · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [ไทย](README.th.md) · [Türkçe](README.tr.md)

</div>

![人から 0.8 m 離れるロボットが証明され、数字を一つ変えると、近づきすぎる状況を示して拒否される。](assets/demo.gif)

AI には、人のためらいに気づいて動いてほしい。けれども、その推測が当たるかどうかに誰かの安全を賭けたくはありません。

Muni では、エージェントが何を感じ、何をしてよく、何が決して起きてはならないかを書きます。

- **直感の層**は「かすかなためらい」のような手がかりを読み、行動を提案します。小さな表でも大きなモデルでもよく、**間違えてもかまいません**。
- **証明コア**は、どんな提案もルールを破れないことを、プログラムが動く前に数ミリ秒で証明します。

その瞬間に安全だと証明できない提案なら、エージェントは証明済みの安全な行動をとります。

## 物語から

橋がなく、四十二の飛び石だけがある村。ソリという子どもは人の気持ちが聞こえますが、ときどき間違えます。ムニという老人はほとんど話さず、誰かが渡る前に石をひとつずつ叩きます。

| 物語では | Muni では |
| :--- | :--- |
| 人を読み、間違えることもあるソリ | 直感の層 |
| 最初の一歩の前に、すべての石を叩くこと | 証明 |
| 毎日一度引いておく柳の綱 | フォールバック |
| 疑う人に差し出す杖 | 誰でも確かめ直せるカーネル |

[物語を読む](docs/story.ja.md)（5 分ほど）

## 試す

**[プレイグラウンドを開く](https://muniworld.github.io/muni/)**と、ブラウザでそのまま試せます。インストールは不要で、書いた内容はどこにも送信されません。

自分のコンピューターで使うには、Linux または macOS で次を実行してください。

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

Windows で使う場合や Rust でビルドする場合は [muni-cli](https://github.com/muniworld/muni-cli#install)（英語）をご覧ください。

```bash
muni new greeter.muni
```

```bash
muni run greeter.muni --world worst
```

ファイルの `1.3m` を `1.2m` に変えて、もう一度実行してください。Muni は実行を拒否し、どんなときに失敗するかを示します。

## もっと知る

- [例](examples/)：ロボット、部屋、蓄電池、充電器、雨水タンク
- [言語の説明](spec/language.md)、[保証と限界](spec/guarantees.md)（英語）

Muni は研究用の試作品です。人の安全を任せないでください。このページは短い紹介で、最新の内容は[英語版](README.md)にあります。

## 参加する

いちばん手軽なのは、言葉の感じ方を答える5分の[アンケート](https://muniworld.github.io/muni/survey/)（英語・韓国語）です。証明の知識は要りません。壊してみる、身近なシステムを例として教える、この翻訳を直すなど、どれも助けになります。[CONTRIBUTING](CONTRIBUTING.md) と、最初に取り組みやすい [good first issue](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) をご覧ください。Issue は日本語でもかまいません。
