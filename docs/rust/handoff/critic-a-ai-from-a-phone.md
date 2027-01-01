# Ai on another computer, set up from a phone

1 January 2027, critic A, on `usability/practice` at `7f820cd7dd` (it has the message to send, `c46383e7a2`, which the round `350009e45b` has not). The preview laid out as a phone and told that it is one, 360 × 800, on
a network of its own at 192.168.1.30; on the other end, at 192.168.1.20, a stand-in that answers as Ollama and then one as LM Studio. No real model, no real phone, no real firewall.

**December's worst is gone.** From *Meet Ai* to a first answer: nine presses, one of them the pasting of their answer (19 in December, by a guess). *Ask for its address*, *Copy the message*, *Paste their answer here*: a whole
sentence with the address in it was read, and nobody on the phone meets a word of a terminal. LM Studio's the same.

**What is not good yet is when it fails.** Three of the four failures say one sentence, and it holds an English slip:

> Could not connect to 192.168.1.20: the network did not answer. Check the connection and try again. — is the server listening on the network, and is this device on the same Wi-Fi?

| What was wrong | After | What it says | Could somebody go on? |
| --- | ---: | --- | --- |
| The computer asleep, or another address today | 3 s | the sentence above | By the lines under it ("Is the computer on…"), yes |
| A firewall that swallows the call | 30 s | the same. Until then "Looking" | No: nothing says firewall any more |
| Ollama open to its own computer alone, the usual mistake | at once | the same, **and it is not true**: the computer answered, and refused | No. It is the one case the app can tell for certain |
| Ollama with no model | at once | "Found the server, with no models loaded." and under it "If it is not found…" | No: no next step |
| LM Studio with none loaded, met at *Try tool use* | at once | "qwen/qwen3-8b answered, and did not use the tool this time. You can go on and talk to it." **It answered with an error**, and nobody can talk to it | No |
| The same, met in the chat | at once | "HTTP 404: No models loaded. Please load a model in the developer page or use the 'lms load' command." | Hardly |
| Ollama's model taken away since | at once | "HTTP 404: model "qwen3:8b" not found, try pulling it first" | No |
| The computer asleep the next evening, in the chat | about 45 s | "Could not connect to 192.168.1.20: the network did not answer. Check the connection and try again." | Half: the phone's connection is fine, and it is the computer that sleeps |

## Musts

1. ***Try tool use* takes every failure for an answer.** `neue-ai/src/offers.rs`, `calls_tools`, gives a yes or no and throws the error away, so a server that refuses, sleeps or has no model "answered, and did not use the
   tool". It wants a third outcome, said as the failure is.
2. **Each failure says what it is.** `unreachable::say` has *refused*, *no route* and *timed out* in one list. Words, {it} being Ollama or LM Studio:
   - Refused: "That computer is there, but {it} is not open to other devices yet. Ask them to do the message's steps once more: most often {it} was not closed and opened again."
   - No route: "Nothing answers at 192.168.1.20. Is the computer awake, and is that still its address? It can change from one day to the next."
   - No answer at all: "192.168.1.20 gives no answer. If the computer is awake, its firewall may be holding Neue off: on Windows, allow {it} on private networks. A guest Wi-Fi keeps devices apart too."
   - No model: "{It} is there, and has no model yet. Ask for the line that begins *No model yet?* in the message, then press Find it." With *If it is not found* away while it is found. LM Studio's message has no such line; its first step is the one to name.
   - In the chat, for a model of one's own: "{It} has no model loaded. Load qwen3-8b on that computer, then Ask again." and never "HTTP 404".
3. **A new address needs a press.** A computer's address at home changes by itself. Today: *More…*, *Model settings*, to the very end, "Change them with New connection", and every step again, with a second connection left beside the first.
   *Change the address…* beside *Ask again* when the computer does not answer, which opens *Ask for its address* with the old one in it.

## Shoulds

- Ten seconds for an address at home, not thirty; and "Looking, up to ten seconds".
- While one types, "Plain http only on this machine or your own network; anything further needs https." stands there from the first digit, and *Find it* moves down. Only once it is pressed, or the box is left: "That is no address on your own Wi-Fi. It looks like 192.168.1.20."
- A space typed in that box is taken out as it is typed: "here you go: 192.168.1.20" becomes "hereyougo:192.168.1.20" and is refused. Pasted it is read. Keep the space.
- The tip on gestures lies over *I already run a model of my own* for the twelve seconds in which one would press it.
- The message's lines for a Mac do not say that they are forgotten when the Mac is started again (asked for already).
- The first question is some 42 to 47 thousand tokens by the app's own count, and the window it takes for such a model is 32 thousand. So from the second question on it "summarises the start of this conversation" each time, which on a small computer is most of the wait. That is number 24's, and hunt/ai has it.
