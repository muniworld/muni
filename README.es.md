<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="300">
</picture>

### La intuición sugiere. La demostración decide.

**Muni es un pequeño lenguaje de programación para una IA que actúa en el mundo real, cerca de las personas.**

**Así como Rust protege la memoria, Muni protege lo que hace una IA.** Ambos encuentran el error antes de ejecutar nada. La demostración de Muni vale mientras el mundo se comporte como lo [declaraste](spec/guarantees.md).

[![CI](https://github.com/muniworld/muni/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Status: experimental](https://img.shields.io/badge/status-experimental-e4442b)](spec/guarantees.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/muniworld/muni/good%20first%20issue?label=good%20first%20issues&color=00794a)](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · **Español** · [ไทย](README.th.md) · [Türkçe](README.tr.md)

</div>

![Se demuestra que un robot se mantiene a 0,8 m de las personas. Al cambiar un número, Muni lo rechaza y muestra en qué situación se acercaría demasiado.](assets/demo.gif)

Nos gustaría que una IA notara cuando alguien duda y actuara en consecuencia. No nos gustaría que la seguridad de nadie dependiera de si acertó.

En Muni escribes qué percibe un agente, qué puede hacer y qué no debe ocurrir nunca.

- Una **capa de intuición** lee señales como «una ligera duda» y sugiere qué hacer. Puede ser una tabla sencilla o un modelo grande, y **puede equivocarse**.
- Un **núcleo de demostración** prueba en unos milisegundos, antes de ejecutar el programa, que ninguna sugerencia puede romper tus reglas.

Si en ese momento no se puede demostrar que una sugerencia es segura, el agente hace algo que sí lo es.

## Nace de un cuento

Una aldea no tiene puente, solo cuarenta y dos piedras para cruzar el río. Sori puede oír lo que siente la gente, y a veces se equivoca. Un anciano llamado Muni casi nunca habla, y golpea cada piedra antes de que nadie pise una.

| En el cuento | En Muni |
| :--- | :--- |
| Sori, que lee a las personas y puede equivocarse | La capa de intuición |
| Golpear todas las piedras antes del primer paso | La prueba |
| La cuerda del sauce, tirada una vez cada día | La acción de respaldo |
| El bastón, tendido a quien duda | El núcleo, que cualquiera puede volver a comprobar |

[Lee el cuento](docs/story.es.md) (unos 5 minutos).

## Pruébalo

**[Abre el playground](https://muniworld.github.io/muni/)** y cambia un programa en tu navegador. No hay nada que instalar, y lo que escribes no se envía a ninguna parte.

Para usarlo en tu ordenador, instala `muni` en Linux o macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

Para Windows, o para compilarlo con Rust, mira [muni-cli](https://github.com/muniworld/muni-cli#install) (en inglés).

```bash
muni new greeter.muni
```

```bash
muni run greeter.muni --world worst
```

Cambia `1.3m` por `1.2m` en el archivo y ejecútalo otra vez: Muni se niega y te muestra cuándo saldría mal.

## Más información

- [Ejemplos](examples/): un robot, una habitación, una batería, cargadores, un depósito de agua
- [El lenguaje](spec/language.md) y [sus garantías y límites](spec/guarantees.md) (en inglés)

Muni es un prototipo de investigación. No confíes en él para proteger a las personas. Esta página es una introducción breve; la versión al día está en [inglés](README.md).

## Participa

Lo más fácil es responder a una [encuesta](https://muniworld.github.io/muni/survey/) de cinco minutos sobre cómo se sienten las palabras (en inglés o coreano). No hace falta saber de demostraciones. Ayuda mucho intentar romperlo, proponer un sistema que conozcas como ejemplo o mejorar esta traducción. Consulta [CONTRIBUTING](CONTRIBUTING.md) y los [good first issues](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22), tareas pequeñas y bien descritas para empezar. Puedes abrir issues en español.
