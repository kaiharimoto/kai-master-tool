# A damaged backup gives back the rest (entry 113)

**Now.** One entry of a backup that does not read refuses the whole file, in both apps: "The backup could not be restored: the file is damaged."
So does a file cut short, as by a download that stopped. Nothing is lost by it here, and whoever has only that file left gets nothing.

**What will happen**, in the Rust app alone. The file is read again for what is still good in it, and the person is asked:

> **This backup is damaged**
> One of its decks is damaged ("Lanterns"). 41 of its 42 decks can be put back, with what else is in it. That takes the place of what you have here
> of the same decks and files. What cannot be read is left out, and what you have here of it stays. How things are now is backed up first.
> *Cancel* · *Put back the rest*

- Nothing is changed before the yes, and then as in any restore: a backup of how things are first, then the rest.
- **A deck's name** went with it, so it is called what the deck of its id here is called, and where there is none it is only counted. Settings, webs and
  Prep are named by their kind, other files by their own names, three at most.
- **A file cut short** has lost its list and what it says of itself, which stand at its end. Everything before the cut is offered, and the words say
  that nobody can say what else was in it. The decks are written first, so they are the likeliest to be there.
- **Refused as before**: contents out of all proportion; a file in which nothing reads; a zip that nothing shows to be a backup.
- **Two things are safe only as a whole**, and are left out whole where any of their files does not read, or where the file was cut in them: a Heavy Swarm
  campaign, which without its log would run again and spend, and a course study, whose `course.json` counts chapters as noted whose notes are files of
  their own. The words say which. (Critic A found that the campaign was let through where the file was cut between its record and its log, and the
  course altogether.)

**Touches.** `neue-store/src/backup.rs` (`read_rest`, beside `read`, which stays as strict as it was), `neue-pages/src/backups.rs` (the question).

**Proof.** `a_course_that_lost_a_note_is_left_out_whole`; `what_reads_of_a_damaged_backup_is_all_but_what_does_not` (a byte of an entry, of its head, of a campaign's log and of the label changed; cut in an entry,
between two, and on either side of a campaign's log); `what_still_reads_of_a_damaged_backup_is_offered_and_put_back`, from the window; and `hurt.rs`, which spoils backups at random, now
puts the rest of each back too, and nothing is written elsewhere.
**Not tried:** a real backup on a real disk that failed, nor the question on a phone.

**Lanes that move.** None. **What it does not do.** Without the list, what stands after a damaged entry is not looked for, though some of it may be good.
