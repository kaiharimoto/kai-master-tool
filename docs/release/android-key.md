# The new Android key

Every Android copy of Neue so far is signed with a key that is in this repository, password and all. Android takes an
update only from the key it already knows, so anyone can sign one it would take. This page replaces that key with one only
you have. Decks and settings stay where they are, and nobody has to uninstall anything.

**Do not start before you are told to.** All of this was tried first with a throwaway key; what each Android did is at the
end of this page.

Three rules, all the way through:

- The key and its password never go in a chat, an e-mail, a Claude session or the repository.
- Only the certificate's **print** (its SHA-256) may be shown to anyone. It is public.
- Without the key and its password, a phone that has taken the new key can never be updated again. Keep the copy of step 4.

## 1. Find `keytool`

`keytool` makes the key. It comes with Java, and Neue does not bring it. Open **PowerShell** (Start, type *PowerShell*,
Enter) and try:

```powershell
keytool -help
```

If it prints a list of commands, go to step 2. If it says the name is not recognised, install Java:

```powershell
winget install --id EclipseAdoptium.Temurin.21.JDK
```

Close PowerShell, open it again, and try `keytool -help` once more.

If it is still not recognised, this finds it and gives it its name until you close the window:

```powershell
Set-Alias keytool (Get-ChildItem "$env:ProgramFiles\Eclipse Adoptium\*\bin\keytool.exe" | Select-Object -Last 1).FullName
```

## 2. Make the key

First choose a password: thirty letters and digits or more, made by a password manager and kept in it. Use letters and
digits alone, since other signs are easily read differently by another program.

Then paste this, all on one line, in PowerShell. It makes a folder of its own in your user folder, outside Documents and
Desktop, which OneDrive may copy to the web:

```powershell
mkdir "$HOME\neue-android-key"; keytool -genkeypair -keystore "$HOME\neue-android-key\neue-android.p12" -storetype PKCS12 -alias neue-android -keyalg RSA -keysize 4096 -validity 18250 -dname "CN=Neue Master Tool"
```

It asks for the password twice, and shows nothing while you type. The password is not in the command, so it is not kept in
PowerShell's history.

## 3. Write down its print

```powershell
keytool -list -v -keystore "$HOME\neue-android-key\neue-android.p12" -alias neue-android | Select-String "SHA256:"
```

The line that begins `SHA256:` is the print. It is safe to show: send it to the session that prepares the release.

## 4. Keep a copy offline

Do this before anything is signed with it.

1. Copy `neue-android.p12` to two USB sticks, and keep them in two places.
2. Write the password on paper, and keep it apart from the sticks.
3. Try one stick: plug it in and run step 3 with the file's path on the stick (such as `E:\neue-android.p12`). The print
   must be the same.

If you lose the file or its password, phones that took the new key can never be updated again. Their owners would have to
uninstall Neue, which deletes the decks on that phone, and install it afresh. If someone else gets both, they can sign as
you, so say so at once.

## 5. Make the protected place on GitHub

1. Open <https://github.com/kaiharimoto/kai-master-tool/settings/environments>.
2. Press **New environment**, name it `android-signing`, and press **Configure environment**.
3. Tick **Required reviewers**, add yourself, and press **Save protection rules**. Leave **Prevent self-review** off, or you
   could not approve a run you started.
4. Under **Deployment branches and tags**, choose **Selected branches and tags**, press **Add deployment branch or tag
   rule**, type `main` and add it.

From then on nothing can use the key unless it runs from `main` **and** you press Approve. Each Android release will wait
until you press it, at night too: that is the price of it, and you may choose otherwise by leaving **Required reviewers**
off. It is what keeps the key yours: anyone, or any session, that can change the repository could otherwise
write a step that reads it.

Approve says that you want this release out. It does not vouch for what is in the app: the APK is built by the repository's
code and the libraries it fetches, and whatever they made is what gets signed. So approve only a release you were told of.

## 6. Put the key there

This copies the file, written as text, to the clipboard:

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("$HOME\neue-android-key\neue-android.p12")) | Set-Clipboard
```

On the environment's page, under **Environment secrets** (not *repository* secrets), press **Add environment secret** twice:

| Name | Value |
|---|---|
| `ANDROID_NEW_KEYSTORE` | paste what was copied |
| `ANDROID_NEW_KEY_PASSWORD` | the password |

Then empty the clipboard:

```powershell
Set-Clipboard -Value " "
```

If you use Windows' clipboard history, press the Windows key and V, then **Clear all**.

## 7. See that it is right

1. Open <https://github.com/kaiharimoto/kai-master-tool/actions/workflows/android-key-check.yml>. It appears once the file
   is on `main`.
2. Press **Run workflow**, keep `main`, and press the green button.
3. Open the run, press **Review deployments**, tick `android-signing`, and press **Approve and deploy**.
4. The run's page shows a print. It must be the same as yours in step 3, letter for letter.

This run signs nothing and releases nothing. If it fails, its message says which of the two to put in again.

## 8. Afterwards

- Send the print to the session that prepares the release, if you have not. It puts the new key into **both** apps' releases at once, in one commit
  (`tools/android/take-new-key.sh <the print>`), whichever app comes out first. With one of them left as it was, its next release would be
  refused by every phone that has the new key.
- The first release with the new key carries that change and nothing else. Approve it as in step 7.
- When it is out, update Neue on your tablet or phone from inside the app, as always. Your decks are there.
  If Android asks what to open the file with, choose **Package installer**, then **Just once**.
- Once the copies of step 4 are safe, you may delete the folder `neue-android-key` from the computer. Keep the sticks.

## What stays as it was

- **Android 8 and 8.1** cannot learn a new key. There the app goes on updating, and the old key goes on being taken.
- A phone is safe from the old key only once it has taken a release with the new one.
- Builds made on a computer or in a check are still signed with the old key, so they cannot be put over a release that has
  the new one without uninstalling it.

## What the rehearsal showed

Run on 23 December 2026 on emulators (`android-key-rehearsal.yml`, run 51426376825), with a key made in the run and thrown
away. Each device began with the app signed as today, and a deck in it.

| | Android 8.0 | Android 9 to 16, each one |
|---|---|---|
| The update that brings the new key | Taken, the deck is there | Taken, the deck is there |
| The key the device shows after it | The old one | The new one |
| A newer app signed by the old key alone | **Taken**, the deck is there | **Refused**, the app stays as it was |
| The next update by the new key | Taken, the deck is there | Taken, the deck is there |
| A fresh install | Works | Works |

The first try failed, and is why there was one: Android 10, 13 and 15 refused the new key until the old one was allowed one
more thing, the app's own permission (`tools/android/sign-rotated.sh` says which and why).

**Going back.** Once a device on Android 9 or later has the new key, no app signed by the old key alone goes over it. A
release that has to go back to an earlier app is that app built again with a higher number, and signed with both keys as every
release is from then on.

**Pressed inside the app** (`tools/android/rehearse-update.sh`, run 51443034319): the app of 23 December (1.5.7) saw a
made-up release, fetched it and took the new key on Android 10, with the deck kept, once **Package installer** was chosen.
From the next version the app goes to the installer by itself: tried on Android 8.0 and 9 to 16, nothing was asked, and each
took the update with the deck kept.

**The Rust app, signed as its release will be** (`rust-android-sign-rehearsal.yml`, run 51865571004, 25 December 2026): four builds of it over the released
1.5.12, a throwaway key again, on Android 8.0, 8.1 and every one from 9 to 17. Each did what the table says. Android 8.1 is as 8.0. The Rust app opened the old
app's folder each time, after a copy of the library was made, and the deck stayed. An app signed by the new key alone, which nobody plans, is taken over it from Android 9 on
and refused on 8. Before that the signing itself refused all eleven wrong things it was given: a planted script, another sum, another key, no key and the like.
Run again on 28 December over the released 1.5.13 (run 52367451947): all twelve did the same, and the signing refused the same eleven. Run it again whenever another
Kotlin release is the one people have.

**Not tried:** a real tablet or phone; the update to the Rust app pressed inside the old one, with the new key.
