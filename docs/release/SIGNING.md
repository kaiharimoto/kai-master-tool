# Signing: the choices and what they cost

For kai to decide. Nothing was bought and no account was opened. Prices were looked up on 23 December 2026.

| System | Choice | Price | What a stranger then sees |
| --- | --- | --- | --- |
| Mac | None, as now | 0 | The four steps in [INSTALLERS](INSTALLERS.md) |
| Mac | Apple Developer Program, one person | [99 USD a year](https://developer.apple.com/support/enrollment/) | One question: "downloaded from the internet, open?" |
| Windows | None, as now | 0 | SmartScreen's window |
| Windows | [SignPath Foundation](https://signpath.org/terms), for open source | 0 | The publisher reads "SignPath Foundation". SmartScreen may still ask until enough people have it |
| Windows | Microsoft's Artifact Signing, Basic | [9.99 USD a month](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/), billed from the day the account is made | kai's own name as publisher. SmartScreen as above |
| Android | A registered developer, full | [25 USD, once](https://support.google.com/android-developer-console/answer/16561738) | Installs as now |
| Android | A registered developer, limited | 0, for up to [20](https://developer.android.com/developer-verification/guides/limited-distribution) or [50](https://support.google.com/android-developer-console/answer/17131204) devices: Google's pages disagree | Not enough for a public release, and it takes only names never seen before |

## Recommended

1. **The Mac: pay.** Without it a stranger has to find a page in System Settings. With it, the microphone and the camera are
   also asked for once, and not again after every version. The workflow has the switch already: five secrets, and
   `release-neue.yml` signs and notarises.
2. **Windows: apply to SignPath first.** It is free. Its terms ask that the whole program be open source and built from this
   repository by CI, and each release approved by hand. They decide, so apply early. Microsoft's is the second choice.
3. **Android: register before the public release.** Google asks that apps on certified devices come from a registered
   developer. By [its timeline](https://developer.android.com/developer-verification) that began on 30 September 2026 in
   Brazil, Indonesia, Singapore and Thailand and spreads to every country in 2027. **Read what the
   security checklist says of the key first** (`docs/release/checklist-security.md`, on its way from the security session).

## What was not settled

- The 9.99 USD is from a product page quoted by the search. The pricing page's own figures did not show. Whether one person
  in kai's country may use it was not found either.
- With one person's membership, Apple and Microsoft show that person's legal name to everybody. kai should know that first.
- SignPath's rule on "no proprietary component" has to be put beside what the app carries: ONNX Runtime and FFmpeg are
  open source, but the question is theirs to answer.
