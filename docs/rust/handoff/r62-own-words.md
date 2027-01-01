# A person's own words in a guide that Ai updates

Two of four strangers would not press *Update* in a guide, for fear that it takes away what they had written themselves. What it does on
`rust-work/r62-book`, asked by `neue-pages/tests/guide_own_words.rs`: a chapter of Ai's, in which the person then changes one paragraph, goes on
writing in a second and renames the heading, each as the reader's own dialog saves it.

## What happens today

| | Changed, or gone on with | A heading renamed | The chapter |
| --- | --- | --- | --- |
| *Update* pressed, and *Update with Ai* in it | Stays: nothing is written | Stays | Stays |
| *Writing pass* (by reading) | The person picks each change | No heading is offered | Stays |
| An outline that forgets the chapter | Stays | Stays | Stays |
| A chapter written again without the paragraph | Refused, with its words | | |
| **A chapter written again, or reworded, with the same ids** | **Replaced, and nothing says so** | **Replaced** | Stays |
| **One block replaced** | **Replaced, and nothing says so** | Stays | Stays |
| A whole guide written again | As a chapter written again, one after another | The same | Stays |
| A chapter Ai takes out | Goes with it | Goes | Goes |
| A swarm's chapter, when the person's was changed since (`neue-ai`'s own test) | Held for the person | Held | Held |

- **Adding, moving and deleting a paragraph**: the reader has no way to do it by hand. More words go into a paragraph that is there. Moving and striking
  out are suggestions: Ai carries them out when asked, and until then nothing has changed.
- **What is replaced can be had again**: the last five versions of a chapter stand beside the guide on that device, and Ai puts one back when asked.
  The test has all three back after a rewrite. After a run the person also sees each chapter that changed, with Undo.
- **Why**: a paragraph has no mark of whose it is. Ai reads the chapter without being told, so it cannot spare what it does not know.
- **1.90.3**, by reading: the same, without the refusal and without the earlier versions.

## The mend proposed, not built

1. When the reader saves an edit, it notes the place and a print of the words as they were left, in the person's marks on that guide (a new field,
   `own`, at the root of that file). By reading, the Kotlin app and 1.90.3 both keep a root field they do not know. The guide itself gets no new field.
2. A paragraph is the person's while its words are still the ones noted. What they wrote before this version is not known, and is not guessed.
3. `read_chapter` tells Ai which paragraphs and headings are the person's. A write that changes or drops one is refused with its words, unless it
   names it in `theirs`, which is for when the person asked for that change. `remove_chapter` and `replace_block` ask the same.
4. What is changed with `theirs` is said in Ai's answer and in the review after the run.

A model could still name one unasked. It can then no longer happen without a word, and the earlier version is there.

## The words, in the Update dialog under *Writing*

- **True today**: "Nothing changes until you choose. Ai may reword paragraphs you changed yourself. You see every chapter it changed afterwards, and
  Undo puts one back."
- **Once the mend is in**: "Nothing changes until you choose. Ai leaves what you wrote yourself as it is, unless you ask for it to change."
  For a guide with words from before: "What you changed before this version is not marked as yours."

They belong beside the press that starts Ai, not in a question afterwards.

## The mark, a form and not built

- The word **Yours**, small and quiet, in the margin beside a paragraph or heading of the person's. On a phone it stands above the paragraph, since
  there is no margin. No colour, line or icon: the look allows none.
- Off at first, with one switch among the reader's tools: *Show what is yours*. It stays on this device.
- Never in the PDF, the slides, the page, or on the site: it is drawn by the reader alone, as the notes are.
- A screen reader hears "yours" after the paragraph, only while the switch is on.
