# Survey

[한국어](README.ko.md)

Muni's intuition layer turns words such as "slight hesitation" into numbers. Those numbers began as guesses. This survey replaces them with what people feel.

**[Answer it](https://muniworld.org/survey/)**, in English or Korean. There are two parts, and one of them is plenty:

| Part | Question | Time | Answers needed |
| :--- | :--- | :--- | :--- |
| How words feel | How pleasant, tense or threatening is a word? | about 7 minutes | 30 people or more |
| How a robot should act | Should it go on or pause here, and why? | about 5 minutes | 20 people or more, better 40 |

## What happens to your answers

- They stay on your device until you send them. The page loads nothing from other sites, and it does not count visits.
- Sending with GitHub opens an issue, which is public and shows your user name. Without an account, send the code to whoever told you about the survey.
- Answers that were sent are public data under [CC0](https://creativecommons.org/publicdomain/zero/1.0/): anyone may use them, in research or in products.
- To take your answers back, edit your issue and remove the code. Copies that others made before that stay with them.

## Use the answers

```bash
node survey/answers.mjs collect > answers.jsonl
```

This reads every issue with the label `survey` and writes one person's answers per line, without user names. It keeps the first answer that an account gave to each part. For codes that arrived in another way:

```bash
node survey/answers.mjs read < codes.txt
```

## Change the page

| File | Contents |
| :--- | :--- |
| `items.json` | Words, phrases, situations and choices. Codes refer to their place in the list, so add new ones only at the end |
| `page.html` | The page |
| `build.sh` | Puts both into one file, `target/playground/survey/index.html` |
| `answers.mjs` | Reads the codes |
| `test.mjs` | Checks that answers come back as they were given |
