<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="300">
</picture>

### 직관이 제안하고, 증명이 결정합니다.

**Muni(무니)는 현실에서, 사람 곁에서 움직이는 AI를 위한 작은 프로그래밍 언어입니다.**

**Rust가 메모리를 지키듯, Muni는 AI의 행동을 지킵니다.** 둘 다 실행하기 전에 잘못을 찾아냅니다. Muni의 증명은 세계가 [선언한 대로](spec/guarantees.md) 움직이는 동안 성립합니다.

[![CI](https://github.com/muniworld/muni/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Status: experimental](https://img.shields.io/badge/status-experimental-e4442b)](spec/guarantees.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/muniworld/muni/good%20first%20issue?label=good%20first%20issues&color=00794a)](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[English](README.md) · **한국어** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [ไทย](README.th.md) · [Türkçe](README.tr.md)

[**muniworld.org**](https://muniworld.org/ko/) · [플레이그라운드](https://muniworld.org/playground/) · [시작하기](#시작하기) · [예제](#무엇을-만들-수-있나요) · [언어](spec/language.md) · [참여하기](CONTRIBUTING.md) · [이야기](docs/story.ko.md)

</div>

![사람과 0.8m 거리를 지켜야 하는 로봇이 증명됩니다. 숫자 하나를 바꾸면 Muni가 거절하고, 어떤 상황에서 너무 가까워지는지 보여 줍니다.](assets/demo.gif)

AI가 사람의 망설임을 알아채고 그에 맞게 움직이면 좋겠습니다. 하지만 그 짐작이 맞았는지에 누군가의 안전을 걸고 싶지는 않습니다.

Muni에서는 그러지 않아도 됩니다. 에이전트가 무엇을 느끼고, 무엇을 할 수 있고, 무엇이 절대 일어나면 안 되는지를 적습니다. 그러면 두 계층이 함께 일합니다.

- **직관 계층**은 "살짝 망설이는 느낌" 같은 단서를 읽고 행동을 제안합니다. 간단한 표일 수도, 큰 모델일 수도 있으며, **틀려도 괜찮습니다**.
- **증명 코어**는 프로그램이 실행되기 전에, 어떤 제안도 규칙을 깰 수 없다는 것을 몇 밀리초 안에 증명합니다.

제안이 그 순간 안전하다고 증명되지 않으면, 에이전트는 증명된 안전한 행동을 대신 합니다.

## 이야기에서 시작했어요

다리 없이 징검돌 마흔두 개만 있는 마을이 있습니다. 소리라는 아이는 사람들의 마음을 들을 수 있지만, 가끔 틀립니다. 무니라는 노인은 거의 말이 없고, 누구든 건너기 전에 돌을 하나하나 두드립니다.

| 이야기에서 | Muni에서 |
| :--- | :--- |
| 사람을 읽고, 틀릴 수도 있는 소리 | 직관 계층 |
| 첫걸음 전에 돌을 모두 두드리는 일 | 증명 |
| 매일 한 번씩 당겨 두는 버드나무의 줄 | 안전 행동 |
| 의심하는 사람에게 내미는 지팡이 | 누구나 다시 확인할 수 있는 커널 |

[이야기 읽기](docs/story.ko.md). 5분이면 읽을 수 있고, English, 日本語, 简体中文, Español으로도 있습니다.

## 시작하기

**[플레이그라운드를 열어](https://muniworld.org/playground/)** 브라우저에서 프로그램을 바꿔 보세요. 설치할 것이 없고, 쓴 내용은 어디로도 보내지 않습니다.

내 컴퓨터에서 쓰려면 Linux나 macOS에서 `muni` 명령을 설치하세요.

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

Windows에서 쓰거나 Rust로 직접 빌드하려면 [muni-cli](https://github.com/muniworld/muni-cli/blob/main/README.ko.md#설치)를 보세요.

```bash
muni new greeter.muni
```

```bash
muni run greeter.muni --world worst
```

예제는 [`examples/observer.muni`](examples/observer.muni)에서, 문법은 [언어 설명서](spec/language.md)에서 볼 수 있습니다.

`--world worst`는 사람이 언제나 가장 곤란한 쪽으로 움직이는 세계입니다. 파일에서 `1.3m`를 `1.2m`로 바꾸고 다시 실행해 보세요. Muni가 실행을 거절하고, 언제 잘못되는지 보여 줍니다.

AI에게 프로그램을 맡긴다면 [코딩 AI용 안내서](spec/writing-muni.md)(영어)를 함께 주세요. 한 쪽 분량이고, 자주 하는 실수가 정리돼 있습니다.

## 무엇을 만들 수 있나요

Muni는 로봇만을 위한 언어가 아닙니다. 아래는 모두 바로 실행하고 고쳐 볼 수 있는 프로그램입니다.

| 예제 | AI가 무엇을 제안하든 증명되는 것 |
| :--- | :--- |
| [사람 곁의 로봇](examples/observer.muni) | 0.8m보다 가까이 가지 않습니다 |
| [함께 걷는 로봇](examples/follower.muni) | 0.5m보다 가까이 가지 않으면서, 그 안에서 허락되는 만큼 빨리 걷습니다 |
| [기우는 발판 위의 로봇](examples/balance.muni) | 센서가 모두 조금씩 틀려도 실제로 7도보다 더 기울지 않습니다 |
| [계산하는 칩](examples/chip.muni) | 온도계가 몇 초씩 늦어도 실제로 85°C를 넘지 않습니다 |
| [그리퍼](examples/gripper.muni) | 약한 물건은 5N 이하로 잡습니다 |
| [함께 쓰는 방](examples/room.muni) | 18~25°C를 지키고, 그 안에서는 사람들의 느낌을 따릅니다 |
| [히트펌프](examples/heat_pump.muni) | 압축기를 꼭 쉬게 하면서도 방은 18~26°C를 지킵니다 |
| [주전자](examples/kettle.muni) | 조금씩 다르게 읽는 두 온도계 중 어느 쪽으로 재도 끓어 넘치지 않습니다 |
| [한 침대의 선풍기 두 대](examples/fans.muni) | 두 진동이 서로 지울 때만 세게 돌아서, 침대를 4N보다 세게 흔들지 않습니다 |
| [가정용 배터리](examples/battery.muni) | 정전에 대비한 몫은 팔지 않습니다 |
| [퓨즈 하나를 나눠 쓰는 충전기 두 대](examples/garage.muni) | 둘이 합쳐 24A를 넘지 않습니다 |
| [빗물 탱크](examples/tank.muni) | 넘치지 않고, 펌프가 헛돌지 않습니다 |
| [실제 물리로 움직이는 수레](examples/cart.muni) | 같은 증명을 MuJoCo 물리 엔진에서 시험합니다 |

여기에 어울리는 시스템을 아신다면 [알려 주세요](https://github.com/muniworld/muni/issues/new?template=example.yml). 코드를 쓰지 않아도 되고, 한국어로 쓰셔도 됩니다.

## 핵심 개념

**의도가 타입입니다.** 모든 상태는 네 영역 중 하나에 속하고, 컴파일러가 규칙을 지키게 합니다.

| 영역 | 뜻 | 규칙 |
| :--- | :--- | :--- |
| `risk` | 무언가 잘못되고 있음 | 보고할 수는 있지만 의도로 삼을 수 없습니다. 보고되는 동안에는 반사 행동만 실행됩니다 |
| `aligned` | 건설적이고 목표가 있는 행동 | `action`과 에이전트의 의도는 이 영역만 가능합니다 |
| `observed` | 지각한 것 | 에이전트의 상태를 나타내며, 행동이 될 수 없습니다 |
| `reflex` | 정해진 반응 | 매개변수가 없어 직관이 고를 것이 없습니다 |

**뉘앙스는 안전을 바꾸지 않습니다.** `gently`, `calmly`, `firmly`는 행동 범위의 아래, 가운데, 위 3분의 1을 고릅니다. 범위 전체가 이미 증명되어 있으므로, 느낌은 달라져도 안전은 그대로입니다.

**증명은 단순한 산수입니다.** 증명기는 가정들을 몇 배씩 더했을 때 모순이 되는 숫자를 찾습니다. 약 100줄짜리 [커널](compiler/src/proof/kernel.rs)이 정확한 분수로 그 곱셈과 덧셈을 다시 해 봅니다. 무엇이 증명되었는지는 커널만 결정합니다.

**자주 쓰는 행동은 준비되어 있습니다.** `use std.space.keep_distance(other = human)` 한 줄이면 거리를 지키는 증명된 행동이 들어옵니다. [표준 라이브러리](spec/standard-library.md)(영어)는 에이전트 안에 그대로 복사되어 함께 증명되므로, 따로 믿을 필요가 없습니다.

**여럿이 규칙 하나를 함께 지킵니다.** 충전기 두 대가 각자 얌전해도, 동시에 전류를 올리면 차단기가 내려갈 수 있습니다. [`team`](spec/language.md#teams)(영어)은 구성원 모두가 같은 순간에 무엇을 고르더라도 지켜지는 것을 증명합니다.

**가정을 시험할 수 있습니다.** 어떤 언어로 만든 시뮬레이터든 [에이전트의 세계](spec/world-protocol.md)(영어)가 됩니다. 실제 물리가 선언과 다르면, 어떤 가정이 깨졌는지 알려 줍니다. 무엇을 했고 그 뒤에 어떻게 되었는지 [기록](spec/experience.md)(영어)으로 쌓을 수도 있습니다.

**어휘가 자랍니다.** `symbol`은 충분히 잘 통한 패턴을 평범한 규칙으로 적어 둔 것입니다. 다른 코드와 똑같이 검사받으므로, 학습이 증명을 약하게 만들 수 없습니다.

## 보장하는 것과 보장하지 않는 것

`muni check`를 통과한 프로그램의 불변식은 **세상이 선언한 대로 움직이는 한** 매 순간 지켜집니다. 센서 값은 선언한 범위와 `drift` 안에 있고, 행동은 적힌 효과를 낸다는 가정입니다. 런타임은 값을 읽을 때마다 이 가정을 확인합니다. 가정이 깨지면 그 사실을 알리고 안전 행동을 실행하지만, 그 순간은 증명의 범위 밖입니다.

Muni는 연구용 시제품입니다. 외부 감사를 받지 않았으므로 사람의 안전을 맡겨서는 안 됩니다. 무엇을 믿어야 하는지는 [보장과 한계](spec/guarantees.md)(영어)에 정리되어 있습니다.

## 로드맵

Muni는 로봇만이 아니라 현실에서 움직이는 모든 시스템을 위한 언어입니다. [버전 1](roadmap/v1.ko.md)에서 핵심을 완성합니다. 더 다양한 물리량, 물리 시뮬레이션, 여러 에이전트의 안전, 플레이그라운드, 바로 쓰는 설치 파일은 끝났습니다. 많은 사람의 응답에서 나온 값이 남았고, [5분짜리 설문](https://muniworld.org/survey/)으로 도와주실 수 있습니다.

## 함께해 주세요

아직 젊은 프로젝트라 한 사람이 방향을 바꿀 수 있습니다. 증명을 몰라도 됩니다.

- **단어의 느낌을 알려 주세요.** [설문](https://muniworld.org/survey/)은 5분이면 되고, 아무 지식도 필요 없습니다. 여러분의 첫 느낌이 직관 계층이 쓰는 숫자가 됩니다.
- **깨뜨려 보세요.** 증명됐는데도 규칙이 깨지는 프로그램을 찾아 주시면 가장 큰 도움이 됩니다.
- **잘 아는 시스템을 가져와 주세요.** 온실, 승강기, 수액 펌프 같은 것도 좋습니다.
- **연결해 주세요.** 모델, 시뮬레이터, 편집기 무엇이든 좋습니다.
- **번역해 주세요.** README를 다른 언어로 옮기거나, "살짝 망설이는 느낌" 같은 단서가 여러분의 언어로 어떻게 들리는지 알려 주세요. [번역 제안하기](https://github.com/muniworld/muni/issues/new?template=translation.yml).

[CONTRIBUTING](CONTRIBUTING.md)(영어)에 시작하는 방법이 있고, [처음 하기 좋은 이슈](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)에 작고 설명이 잘된 과제가 모여 있습니다. 이슈는 한국어로 쓰셔도 됩니다. 궁금한 점은 [SUPPORT](SUPPORT.md)(영어)에 묻는 곳이 정리돼 있습니다.

## 이름의 뜻

*무니*는 말없이 있는 현자를 뜻하는 옛 인도 말입니다. 로고에서는 **i**의 점이 자리를 옮겨 **m** 위에 조용히 앉아 있습니다. 언어와 이름은 위의 [이야기](docs/story.ko.md)에서 왔습니다.

[![새벽 강가. 징검돌이 강을 건너 이어지고, 노인과 아이가 나란히 앉아 있다.](assets/story.svg)](docs/story.ko.md)

## 라이선스

[MIT](LICENSE)
