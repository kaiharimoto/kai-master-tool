# A damaged backup gives back the rest (entry 113)

**Now.** One entry of a backup that does not read refuses the whole file, in both apps: "The backup could not be restored: the file is damaged."
So does a file cut short, as by a download that stopped. Nothing is lost by it here, and whoever has only that file left gets nothing.

**What will happen**, in the Rust app alone. The file is read again for what is still good in it, and the person is asked:

> **This backup is damaged**
> One of its decks is damaged ("Lanterns"). The 41 decks that read, and what else is in it, can be put back. What is damaged is left out, and what
> you have here of it stays. How things are now is backed up first.
> *Cancel* · *Put back the rest*

- Nothing is changed before the yes, and then as in any restore: a backup of how things are first, then the rest.
- **A deck's name** went with it, so it is called what the deck of its id here is called, and where there is none it is only counted. Settings, webs and
  Prep are named by their kind, other files by their own names, three at most.
- **A file cut short** has lost its list and what it says of itself, which stand at its end. Everything before the cut is offered, and the words say
  that nobody knows what stood after it. The decks are written first, so they are the likeliest to be there.
- **Refused as before**: contents out of all proportion; a file in which nothing reads; a zip that nothing shows to be a backup.
- **A Heavy Swarm campaign whose log is damaged** is left out whole: without its log it would run again, and spend.

**Touches.** `neue-store/src/backup.rs` (`read_rest`, beside `read`, which stays as strict as it was), `neue-pages/src/backups.rs` (the question).

**Proof.** `what_reads_of_a_damaged_backup_is_all_but_what_does_not` (a byte of an entry, of its head, of a campaign's log and of the label changed; cut in an entry and
between two); `what_still_reads_of_a_damaged_backup_is_offered_and_put_back`, from the window; and `hurt.rs`, which spoils backups at random, now
puts the rest of each back too, and nothing is written elsewhere.
**Not tried:** a real backup on a real disk that failed, nor the question on a phone.

**Lanes that move.** None. **What it does not do.** Without the list, what stands after a damaged entry is not looked for, though some of it may be good.
