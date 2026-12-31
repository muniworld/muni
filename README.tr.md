<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="300">
</picture>

### Sezgi önerir. Kanıt karar verir.

**Muni, gerçek dünyada, insanların yakınında hareket eden yapay zekâ için küçük bir programlama dilidir.**

**Rust belleği nasıl koruyorsa, Muni de yapay zekânın yaptıklarını öyle korur.** İkisi de hatayı, daha hiçbir şey çalışmadan bulur. Muni'nin kanıtı, dünya [bildirdiğin gibi](spec/guarantees.md) davrandığı sürece geçerlidir.

[![CI](https://github.com/muniworld/muni/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Status: experimental](https://img.shields.io/badge/status-experimental-e4442b)](spec/guarantees.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/muniworld/muni/good%20first%20issue?label=good%20first%20issues&color=00794a)](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [ไทย](README.th.md) · **Türkçe**

</div>

![İnsanlardan 0,8 m uzakta kalması gereken bir robotun bu kurala uyduğu kanıtlanıyor. Tek bir sayı değişince Muni robotu reddediyor ve insanlara fazla yaklaşacağı durumu gösteriyor.](assets/demo.gif)

Bir yapay zekânın, karşısındakinin tereddüt ettiğini fark edip ona göre davranmasını istersin. Ama kimsenin güvenliğini, onun doğru tahmin edip etmediğine bağlamak istemezsin.

Muni'de bir ajanın neyi algıladığını, ne yapabileceğini ve neyin asla olmaması gerektiğini yazarsın.

- **Sezgi katmanı** "hafif bir tereddüt" gibi ipuçlarını okur ve ne yapılacağını önerir. Küçük bir tablo da olabilir, büyük bir model de. **Yanılmasında sakınca yoktur.**
- **Kanıt çekirdeği**, koyduğun kuralları hiçbir önerinin çiğneyemeyeceğini program daha çalışmadan gösterir. Bu yalnızca birkaç milisaniye sürer.

Bir önerinin o anda güvenli olduğu kanıtlanamıyorsa ajan, güvenli olduğu kanıtlanmış bir şey yapar.

## Arkasındaki hikâye

Köprüsü olmayan, yalnızca kırk iki atlama taşı olan bir köy. Sori adlı bir çocuk insanların ne hissettiğini duyar, ama bazen yanılır. Muni adlı yaşlı bir adam neredeyse hiç konuşmaz ve biri üstüne basmadan önce her taşa tek tek vurup yoklar.

| Hikâyede | Muni'de |
| :--- | :--- |
| İnsanları okuyan ve yanılabilen Sori | Sezgi katmanı |
| İlk adımdan önce her taşa vurmak | Kanıt |
| Söğüdün yanındaki, her gün bir kez çekilen halat | Güvenli yedek davranış |
| Şüphe eden herkese uzatılan değnek | Herkesin yeniden denetleyebildiği çekirdek |

[Hikâyeyi oku](docs/story.md) (İngilizce, yaklaşık beş dakika).

## Dene

**[Deneme alanını aç](https://muniworld.github.io/muni/)** ve bir programı doğrudan tarayıcında değiştir. Kurulacak bir şey yok, yazdıkların da hiçbir yere gönderilmez.

Muni'yi kendi bilgisayarında kullanmak için Linux veya macOS'ta şunu çalıştır:

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

Windows için ya da Rust ile derlemek için [muni-cli](https://github.com/muniworld/muni-cli#install) sayfasına bak (İngilizce).

```bash
muni new greeter.muni
```

```bash
muni run greeter.muni --world worst
```

Dosyadaki `1.3m` değerini `1.2m` yap ve yeniden çalıştır. Muni, programı reddeder ve işin hangi durumda ters gideceğini gösterir.

## Daha fazlası

- [Örnekler](examples/): robotlar, bir oda, bir ev bataryası, araç şarj cihazları, bir yağmur suyu deposu
- [Dilin anlatımı](spec/language.md) ve [neyin garanti edilip neyin edilmediği](spec/guarantees.md) (İngilizce)

Muni bir araştırma prototipidir. İnsanların güvenliğini ona emanet etme. Bu sayfa kısa bir tanıtımdır; güncel içerik [İngilizce sayfadadır](README.md).

## Katıl

En kolayı, sözcüklerin sende ne hissettirdiğini soran beş dakikalık [anket](https://muniworld.github.io/muni/survey/) (İngilizce ve Korece). Kanıtlar hakkında bir şey bilmen gerekmez. Muni'yi bozmayı denemek, bildiğin bir sistemi örnek olarak anlatmak ya da bu çeviriyi düzeltmek de işe yarar. [CONTRIBUTING](CONTRIBUTING.md) sayfasına (İngilizce) ve başlangıç için uygun [good first issue](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) listesine göz at.
