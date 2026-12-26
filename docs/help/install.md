# Get Neue onto your computer or phone

Neue is free. It is not in an app shop: you fetch a file from its page and open it.

**There is one place to get it:** <https://github.com/kaiharimoto/kai-master-tool/releases>. Before you open a file, look at the address in your browser. It has to begin with
`github.com/kaiharimoto/kai-master-tool/`. Some browsers show `https://` before it. Do not open a file that somebody sent you or that came from another page.

**Your system will ask whether you trust the file.** Neue is not signed: nobody has confirmed to Microsoft, Apple or Google who made it. So your system cannot say that the file is
safe, and it asks you to decide. (Linux does not ask: it wants only your password.) The address above is what you can go by. If you are not sure, do not go on.

**That is one kind of warning. There is another, and then you stop.** It says that the file *is* harmful, not that it is unknown:

| | Stop if it says something like this |
| --- | --- |
| Windows | **Threats found**, or a virus, or the file is gone by itself |
| Mac | Neue **is damaged and can't be opened**, or **will damage your computer** |
| Android | **App blocked to protect your device** |

Do not bring the file back, do not turn the protection off, and delete the file if it is still there. Then tell us what it said, on
<https://github.com/kaiharimoto/kai-master-tool/issues>. You need a free GitHub account to write there, and everybody can read it.

## Which file

The page lists many entries, the newest first. The computer's and the phone's are **separate entries, with numbers of their own**. Find the first one with the name in your row.
Its files stand at its end, under **Assets**, which is GitHub's word for them. If you see none, press **Assets**. Press the name of your file, and your browser fetches it. You do not need the two called **Source code**.
Wait until your browser says that it is done: most show it at the top right, and list there what they fetched.

| You have | The entry is called | Its file ends in |
| --- | --- | --- |
| Windows 10 or 11 | **Neue Master Tool** and a number, such as 1.3.6 | `.msi` |
| A Mac with an Apple chip (M1 or newer) | the same | `-arm64.dmg` |
| A Mac with an Intel processor | the same | `-x64.dmg` |
| Ubuntu 24.04 or Debian 13, or newer | the same | `.deb` |
| An Android phone or tablet | **kai's master tool** and a number, such as v1.5.12. It is Neue too, by its older name | `.apk` |

- **Which Mac do you have?** Open the Apple menu at the top left, then **About This Mac**. A line that begins with **Chip** means an Apple chip. **Processor** means Intel. Neue needs macOS 11 or newer.
- **Which Ubuntu?** Open **Settings**, then **About**, or **System** and then **About**.
- The computer's entries say **Pre-release**. That is how they are kept apart from the phone's. They are finished versions.
- There is no Neue for an iPhone or iPad.
- A file for a computer is about 200 MB, the one for Android 35 MB.

## Windows

1. Your browser may hold the file back, because few people have fetched it. In Edge, open the menu **…** beside the file, and press **Keep**. It may ask a second time and show only a way to delete the
   file. Press **Show more** there, and then **Keep anyway**. If it says that the file is *harmful*, stop.
2. Open the file. If Windows says **Windows protected your PC**, press **More info**, then **Run anyway**. On a computer from work or school that button may be missing. Then ask whoever looks after it.
3. Neue is installed for you alone, and needs no administrator. It does not open by itself. Open **NeueMasterTool** on the desktop or in the Start menu.

## Mac

1. Open the file, and drag **NeueMasterTool** into **Applications**.
2. Open Neue from Applications. The Mac says that it could not check Neue, and does not open it. Close that message, with **Done** if there is such a button. Do not move Neue to the Bin.
3. Open **System Settings**, then **Privacy & Security**, and go down to **Security**. Press **Open Anyway**. The button is there for about an hour after you tried to open Neue.
   On macOS 12 or older it is in **System Preferences**, **Security & Privacy**, **General**.
4. The Mac asks once more, and wants the password you log in with. Which comes first differs. The button is called **Open Anyway** or **Open**.

You do this once.

## Linux

1. Open **Files**, and go to **Downloads**. Click an empty place there with the right button, and choose **Open in Terminal**. A window opens in which you type.
2. Type this with your file's name, and press Enter:

   ```
   sudo apt install ./neue-master-tool-1.3.6.deb
   ```

   `sudo` means that you do it as the computer's administrator. It asks for your password, and shows nothing while you type it.
3. It lists other packages that Neue needs, often dozens with names you do not know, and how much room they take. That is normal. When it asks whether to go on, press **Y** and Enter.
4. It writes many lines. Look among the last twenty or so for **Setting up neue-master-tool**. That line means that it worked, even if one after it says "Permission denied".
   If it speaks of **unmet dependencies**, your Ubuntu or Debian is too old for Neue.

**NeueMasterTool** is then among your other apps. You can delete the `.deb` in Downloads.

## Android

1. Fetch the file on the phone or tablet itself. The browser may say that this kind of file can be harmful. It says so of every app that is not from its shop. Look at the address once more, and
   download it anyway.
2. Open the file. The first time, Android says that your browser may not install apps. Go to the setting it offers, and allow it for this browser. Then go back.
3. Press **Install**. Google Play Protect may say that it does not know the app, and offer to scan it. You can let it: Google is then sent the app, or something about it. If it finds nothing, go on with **Install**.
4. Press **Open**.

You can now take the browser's leave away again: open **Settings**, search for **unknown apps**, choose the browser, and turn it off. The names differ a little from one phone to another.

Now go on with [the first launch](first-launch.md).

## New versions

Neue looks for a new version when it opens. If there is one, **Update** stands at the top. Press it to read what is new. **Later** leaves everything as it is.

![The window that tells of a new version, on a phone](pictures/install-update.png)

- **Windows:** press **Install**. Neue closes, and opens again as the new version.
- **Mac:** press **Download**. Neue closes and opens again too. If a window with Neue in it opens instead, drag it into Applications and choose to replace the old one.
- **Linux:** press **Download**. The package opens. Install it, then open Neue again.
- **Android:** press **Download**. The first time, Android wants you to allow Neue to install apps. Allow it, go back, and press **Update** and **Download** again. Then Android asks:

  ![Android asks: Do you want to update this app?](pictures/install-android-asks.png)

Your decks stay. The app makes a [backup](backup.md) before a new version changes anything.

## Take Neue off again

**On a phone or tablet your decks go with the app.** First open [Backups](backup.md), press **Export**, and save the file somewhere else. Then remove Neue as you remove any app.

**On a computer your decks stay**, and are there if you install Neue again.

| | Take the app off | Your decks are in |
| --- | --- | --- |
| Windows | Open **Settings**, **Apps**, **Installed apps** (on Windows 10 **Apps & features**). Find **NeueMasterTool**, and choose **Uninstall** | `%APPDATA%\NeueMasterTool`. Type that into the address bar of a folder's window |
| Mac | Close Neue, and drag it from Applications to the Bin | `Library/Application Support/NeueMasterTool` in your home folder |
| Linux | Close Neue. Open a terminal as you did to install it, type `sudo apt remove neue-master-tool`, and press Enter, then **Y** and Enter | `.local/share/neue-master-tool` in your home folder. Files hides it: press the three lines at the top and choose **Show Hidden Files**, or press Ctrl and H |

No file in that folder is called decks. Your decks, your settings and all else are in it together, so keep or copy the whole folder.

If you want nothing of it left, delete that folder too. **Then your decks are gone**, and so are the backups in it.
