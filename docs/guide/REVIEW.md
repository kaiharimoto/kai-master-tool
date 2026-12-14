# Review Center

Open a saved deck, then **Guide → More → Review Center**. The same controls run on desktop and Android. The center reads the current guide and the deck that the reader is showing. The publish dialog checks the saved deck instead. Save deck edits before reviewing a release.

Update every device that edits this guide before starting. A previous version can discard unfamiliar fields when it saves a reader mark. Sync is private to the connected devices and the configured backup provider. The feature does not send out requests to judges or publish anything automatically.

## One working session

1. Choose **Scope and tools**. Enter the region, format, effective list and date. A different scope reopens existing reviews. Use a new date when an external ruling or source changes.
2. Import an optional findings JSON made for the exact book. **Findings** keeps imported questions, open decisions and blockers together. **Author** highlights personal accounts, results and questions for the pilot. Ordinary first-person examples stay in **Open**. **External** also includes author claims that need a second reviewer. **All** is the reading order. Search by wording, card, section, source, finding or ID. Flags come from English wording and the block type. An unflagged passage can still be wrong.
3. Open a passage. Check the full context, links and images in the reader. **Edit passage** uses the existing conflict-checked editor where the block supports it. Other block kinds can be revised with the guide tools. A changed passage requires a new decision.
4. Save an open question as **Author decision**, **External review**, **Still testing** or **Remove**. Remove flags a proposed cut and leaves the text intact. **Verified** and **Corrected** both require a reviewer, reason and evidence. Technical findings also require a different reviewer and a tested counterexample. Correct the underlying passage before recording a correction. Record dissent in the reason. A name in a field cannot authenticate the reviewer.
5. Filter by **Release**. Work through the eight checks against the exact version. Before release, ensure that every material statement within a passage has an evidence record. One passage may need several IDs. Keep the evidence and signed approvals separately. The private CSV contains the current decision per passage. Save a dated copy before changes if historical decisions are needed.
6. Under **Scope and tools → Methodology**, write the short public disclosure, if desired. Put a complete HTTPS URL on its own line to make it clickable. Describe what the pilot supplied, what AI contributed, what was checked, known limits, the region and the correction channel. The text is public in HTML and shared book JSON. Removing it removes the link. This change also reopens release checks. Reader marks and private review records stay separate.
7. Inspect the actual page and deck download. The publish confirmation reports open or changed checks for a reviewed guide. This is advisory. Reopen after a sync, a correction or a deck change. The existing publication confirmation remains the only publishing action.

## What merits a decision?

| Claim | Evidence to retain | Try to break it |
| --- | --- | --- |
| Rule | Applicable card text, source ID, region, language, date and reasoning | Change the zone, response speed, earlier restriction or timing. Separate an explicit regional answer from an analogy. |
| Number | Dated list, event, sample space, code, exclusions and second calculation | Count a miss, overlap and exhausted target. Distinguish access, legal timing, resolution and winning. |
| First-person account | The pilot's attestation, dated notes, replay or event record | Verify the build and actual outcome. Mark illustrative hands as constructed. |
| Matchup or ratio | Named threat, competing slot, tradeoff, representative cases and limits | Ask the opponent for the strongest reply. Include losses, play/draw, patch and actual denominator. Treat a pilot read as a judgment. |
| Side plan | Before and after lists for play and draw | Account for each physical copy. Distinguish a menu of options from a complete swap. |
| Teaching | A choice, mechanism, exception and unseen transfer problem | Hide the paragraph. If the reader loses nothing, shorten it or move it to lookup. |
| Media or attribution | Source, permission, credit, transformations, distribution scope | Inspect the shared page and metadata for private information and implied endorsements. |

For a blind pass, give the position without the proposed answer to an independent checker. Record the first answer and any missing facts. Next, ask a new player to apply the lesson to a changed position, locate an exception and return to their place. Retain wrong, assisted and abandoned attempts along with time to an accurate answer. A demonstration of one decision cannot establish a matchup win rate. Set criteria before the trial. Publish scope and limitations alongside any results.

When a material error is reported, record the exact revision, claim, strongest counterexample, source and affected passages. Pause promotion of that advice, correct at the point of use and record a regression case. Keep public errata with a stable link. Obtain permission before crediting anyone. Never share the private CSV in place of an edited public record.

## Working with an agent

The existing connector and Ai can read a paginated queue on the active deck.

```json
{"action":"review_queue","from":0}
```

Pass this to `reader_guide`. Optionally include `id` for a chapter. Use `next_from` until absent. The response gives open entries with the excerpt, location, machine signals, review key and available chapter and block addresses. The review key is **not** an edit address. Read the original chapter and use the existing edit tools, with their normal conflict checks. A quote from the queue is never proof. Human reviewer identities, evidence, private questions, scope and decisions are excluded. The action cannot sign off, set Methodology, or publish. An agent may prepare findings and propose a disclosure for the author.

### Import contract

Use the SHA-256 of the **exact UTF-8 saved book JSON**, including whitespace. Use the private source rather than the reader JSON, which may omit private preferences or drafts. Use the queue’s review keys. A report is a set of questions, not a list of approvals.

```json
{
  "book_sha256": "<64 lowercase hex characters>",
  "notes": {
    "front": ["Clarify", "Does the headline count access or successful resolution?"],
    "chapter/section/1": ["Check timing", "Would a different response close the window?"]
  }
}
```

The example IDs must exist in the selected guide. A wrong hash, unknown ID, release check, malformed pair or oversized report fails before any write. Existing decisions and unreadable rows are skipped. The size limits are 500,000 characters per file and 6,000 per question including title and separator. Imported questions remain open. Treat reports and spreadsheets as untrusted data. Use the native private CSV for review or archival, never as an approval import.

### Versioning and boundaries

- `GuideReview.scan` inventories cover, optional elements, public methodology, aliases, archetype descriptions, kept chapter headings, blocks and release checks. The digest covers scope, ordered Main, Extra and Side, saved stamps, teaching context, roles, home and identity mappings. It includes the material under review, its heading and location. Release checks additionally cover the guide as a whole. Editing private writing preferences or timestamp alone leaves the review intact.
- Externally changed sources, card database updates, asset contents, deployment bytes and rendering conditions require separate manual checks. A hash of text cannot verify a rule, a person's identity or a live page. For a public release record, keep the actual artifact hashes separately.
- `BookNotes` saves per-key private decisions beside existing notes. A save rereads the files under the deck lock. An older draft cannot approve a changed passage. Different decisions merge independently. Competing edits to one record reopen it and preserve both originals through sync recovery. **Review copies** is available when sync has retained copies.
- The optional methodology is a separate author-edited field on `GuideBook`. Neither a method link nor a completed row claims official or independent endorsement. Human approval and verification remain distinct from automated triage.
