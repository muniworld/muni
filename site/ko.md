# Muni란 무엇인가요?

**Muni(무니)는 현실에서 움직이는 AI를 위한 프로그래밍 언어입니다.** 언어 모델 같은 AI는 무엇을 할지 제안합니다. 그 어떤 제안도 프로그램에 적힌 규칙을 깰 수 없다는 것은 프로그램을 실행하기 전에 증명됩니다. MIT 라이선스로 공개된 무료 오픈 소스입니다.

한마디로 "직관이 제안하고, 증명이 결정합니다." AI는 틀려도 됩니다. 제안이 그 순간 안전하다고 증명되지 않으면, 증명된 다른 행동을 합니다.

[브라우저에서 해 보기](https://muniworld.github.io/muni/) · [언어 설명서(영어)](../spec/language.md) · [예제(영어)](../examples/) · [English](about.md)

## 예제

사람에게 다가갈 수는 있지만 1m보다 가까이는 절대 가지 않는 로봇입니다.

```muni
agent Greeter {
  state: observed.seeing
  intent: aligned.gentle

  // 사람은 한 틱에 스스로 10cm까지 움직일 수 있습니다.
  sense distance(self, human): length in 0m..5m drift 10cm
  start when distance(self, human) >= 1m

  reflex step_back { distance(self, human) += 15cm }

  action come_closer(step: length in 0cm..20cm)
    requires distance(self, human) >= 1.3m
  {
    distance(self, human) -= step
  }

  fallback step_back

  perceive space {
    when distance(self, human) is sensed with "널찍함" {
      intend gently.come_closer()
    }
  }

  invariant personal_space {
    assert distance(self, human) >= 1m
  }
}
```

`muni check`는 약 1밀리초 만에 이것을 증명합니다. `1.3m`를 `1.2m`로 바꾸면 거절하고, 로봇이 너무 가까이 가게 되는 상황을 보여 줍니다.

## 어떻게 작동하나요

1. 무엇을 재는지, 각 값이 스스로 얼마나 빨리 변하는지, 각 행동이 무엇을 바꾸는지 적습니다.
2. 절대 일어나면 안 되는 일을 `invariant`로 적습니다.
3. 컴파일러는 AI가 무엇을 고르든 모든 규칙이 지켜지고, 안전한 행동이 언제나 하나는 남아 있음을 증명합니다. 약 100줄짜리 커널이 정확한 분수로 그 증명을 다시 확인합니다.
4. 실행하는 동안 AI는 "살짝 망설이는 느낌" 같은 단서를 읽고 행동을 제안합니다. 조건이 맞는 제안만 실행되고, 아니면 안전 행동이 실행됩니다.

## 어디에 쓰나요

로봇만을 위한 언어가 아닙니다. 약한 물건을 5N 이하로 잡는 그리퍼, 방을 18~26°C로 지키는 히트펌프, 정전에 대비한 몫은 팔지 않는 가정용 배터리, 둘이 합쳐 24A를 넘지 않는 자동차 충전기 두 대, 넘치지 않는 빗물 탱크가 [예제](../examples/)에 있습니다.

## 다른 방법과 무엇이 다른가요

| 방법 | 얻는 것 | 남는 문제 |
| :--- | :--- | :--- |
| 프롬프트로 조심하라고 말하기 | 대체로 좋은 행동 | 단 한 번의 나쁜 답을 막지 못합니다 |
| 시험이나 시뮬레이션 | 해 본 경우에 대한 근거 | 해 보지 않은 경우 |
| 행동 전에 거치는 손으로 쓴 검사 | 나쁜 행동을 막음 | 검사 자체가 맞는지, 막은 뒤에 안전한 행동이 남는지 |
| Muni | 모든 제안과 안전 행동에 대한 증명 | 세상이 선언한 대로 움직이는지 |

## 약속하지 않는 것

증명은 세상이 선언한 대로 움직이는 동안만 성립합니다. 런타임은 값을 읽을 때마다 이것을 확인하고 어긋나면 알려 주지만, 그 순간은 증명의 범위 밖입니다.

**Muni는 연구용 시제품입니다. 외부 감사를 받지 않았으므로 사람의 안전을 맡겨서는 안 됩니다.** 무엇을 믿어야 하는지는 [보장과 한계(영어)](../spec/guarantees.md)에 있습니다.

## 시작하기

Linux나 macOS에서는 다음 명령으로 설치합니다. Windows는 [muni-cli](https://github.com/muniworld/muni-cli/blob/main/README.ko.md#설치)를 보세요.

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

AI에게 프로그램을 맡기려면 [코딩 AI용 안내서(영어)](../spec/writing-muni.md)를 함께 주세요. 이름은 말없이 있는 현자를 뜻하는 옛 인도 말에서 왔습니다.
