# Get Neue onto your computer or phone

Neue is free. It is not in an app shop: you fetch a file from its page and open it.

**There is one place to get it:** <https://github.com/kaiharimoto/kai-master-tool/releases>. Before you open a file, look at the address in your browser. It has to begin with
`https://github.com/kaiharimoto/kai-master-tool/`. Do not open a file that somebody sent you or that came from another page.

**Your system will warn you.** Neue is not signed: nobody has confirmed to Microsoft, Apple or Google who made it. So your system cannot say that the file is
safe, and it asks you to decide. The address above is what you can go by. If you are not sure, do not go on.

## Which file

The page lists the newest at the top. The computer's files and the phone's are in **separate entries**, so scroll until you see yours. If an entry shows no files, press **Assets** in it.
Take the highest number.

| You have | The entry begins with | The file ends in |
| --- | --- | --- |
| Windows 10 or 11 | `neue-v` | `.msi` |
| A Mac with an Apple chip (M1 or newer) | `neue-v` | `-arm64.dmg` |
| A Mac with an Intel processor | `neue-v` | `-x64.dmg` |
| Ubuntu 24.04 or Debian 13, or newer | `neue-v` | `.deb` |
| An Android phone or tablet | `v`, such as `v1.5.12` | `.apk` |

- **Which Mac do you have?** Open the Apple menu at the top left, then **About This Mac**. A line that begins with **Chip** means an Apple chip. **Processor** means Intel. Neue needs macOS 11 or newer.
- The computer's entries say **Pre-release**. That is how they are kept apart from the phone's. They are finished versions.
- There is no Neue for an iPhone or iPad.
- A file for a computer is about 200 MB, the one for Android 35 MB.

## Windows

1. Your browser may hold the file back, because few people have fetched it. Look at the address once more, and choose to keep the file.
2. Open the file. If Windows says **Windows protected your PC**, press **More info**, then **Run anyway**. On a computer from work or school that button may be missing. Then ask whoever looks after it.
3. Neue is installed for you alone, and needs no administrator. It does not open by itself. Open **Neue Master Tool** on the desktop or in the Start menu.

## Mac

1. Open the file, and drag Neue into **Applications**.
2. Open Neue from Applications. The Mac says that it cannot check it, and does not open it. Close that message. Do not move Neue to the Bin.
3. Open **System Settings**, then **Privacy & Security**, and go down to **Security**. Press **Open Anyway**. The button is there for about an hour after you tried to open Neue.
   On macOS 12 or older it is in **System Preferences**, **Security & Privacy**, **General**.
4. Enter the password you log in with. If the message comes once more, press **Open**.

You do this once.

## Linux

Open a terminal in the folder with the file, and write this, with your file's name:

```
sudo apt install ./neue-master-tool-1.3.6.deb
```

It asks for your password. Neue is then among your other apps.

## Android

1. Fetch the file on the phone or tablet itself, and open it.
2. The first time, Android says that your browser may not install apps. Go to the setting it offers, and allow it for this browser. You can turn that off again afterwards.
3. Press **Install**. Google Play Protect may say that it does not know the app, and offer to scan it. You can let it: Google is then sent the app, or something about it.

The names differ a little from one phone to another.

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
| Windows | **Settings**, **Apps**, **Installed apps** (on Windows 10 **Apps & features**). Find Neue Master Tool, and choose **Uninstall** | `%APPDATA%\NeueMasterTool` |
| Mac | Close Neue, and drag it from Applications to the Bin | `Library/Application Support/NeueMasterTool` in your home folder |
| Linux | `sudo apt remove neue-master-tool` | `.local/share/neue-master-tool` in your home folder |

If you want nothing of it left, delete that folder too. **Then your decks are gone**, and so are the backups in it.
