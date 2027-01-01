# Your guide on the web

Your guide can have an address of its own, which you send to friends like any other link. They need no Neue. The page stays up when your computer is off.

Neue has no place on the web to put it. It uses one of yours at **GitHub**, a website where people keep files and which shows pages for free. You set that up once, in about a quarter of an hour. After that, a guide goes up in two presses.

**Before you begin**

- Anyone who has the address can read the page. Your notes and highlights never go there.
- There is one guide at a time. The next one you put up takes the place of the last.
- You need an email address, and a [guide](writing-a-guide.md) to one of your decks.

If you only want to send it to one friend, a file is quicker: see [Give it to a friend](writing-a-guide.md#give-it-to-a-friend).

In this page somebody called Rowan does it, who takes the name `rowan-example` at GitHub. Wherever you read that, put your own.

## 1. An account at GitHub

Go to [github.com](https://github.com), press **Sign up** and follow the steps. The free account is enough. The name you choose becomes part of your address. Answer the email they send you: without that, the next steps do not work.

## 2. A place for the page

GitHub calls it a *repository*. It is a folder with a name.

1. Press the **+** at the top right, and then **New repository**.
2. Under **Repository name**, type your own name at GitHub with `.github.io` after it, in small letters: `rowan-example.github.io`.
3. Leave it **Public**. A free account shows no pages from a private one.
4. Turn **Add README** on, and press **Create repository**.

## 3. Show it as a page

1. In the repository, press **Settings**, in the row at the top, and then **Pages**, in the list at the left.
2. Under **Build and deployment**, the **Source** is **Deploy from a branch**. Under **Branch**, choose **main** and **/ (root)**, and press **Save**.

If it says so already, there is nothing to do. Your address is `https://rowan-example.github.io`.

## 4. Let Neue write there

Neue needs leave to put the page in that one folder. GitHub gives it as a *token*, a long password for one purpose.

1. In Neue, open **Settings**, then **Sharing & integrations**, then **Published guide**.
2. Beside **Repository**, type your name, a stroke and the folder's name: `rowan-example/rowan-example.github.io`. Leave **main** beside it.
3. Beside **Token**, press **Make one**. GitHub opens in your browser.
4. Give the token a name, such as "Neue", and choose under **Expiration** how long it holds.
5. Under **Repository access**, choose **Only select repositories**, and then the folder you made.
6. Under **Permissions**, add **Contents** and set it to **Read and write**. Add nothing else.
7. Press **Generate token**, and copy what it shows. GitHub shows it only this once.
8. Back in Neue, paste it beside **Token** and press **Save**.

![Published guide in Settings, with the repository and the token saved](pictures/site-settings.png)

The token stays on this device. It is never synced and never in a backup, so on another device you make another one.

## 5. Put the guide up

1. Open the deck, press **Guide**, and then **Share**.
2. Press **A link that anyone can open**. Read what it says: which guide goes up, and in place of what.
3. Press **Publish the guide**.

![What goes up, and what stays with you](pictures/site-publish.png)

After a minute or two it is at your address. The first time can take ten. Neue says `github.com/…` for the place: that is the folder. **The link for your friends is `https://rowan-example.github.io`.**

## Later

All of it is in **Settings**, **Sharing & integrations**, **Published guide**.

- **You changed the guide.** The page does not change by itself. Press **Update**.
- **You want it gone.** Press **Take down**. A page that says a guide will come stands there instead. If you delete the deck, the page comes down too.
- **An address of your own**, such as `example.com`, is set under **Pages** at GitHub, as **Custom domain**. Neue finds it there by itself.

## If it does not work

| What you see | What it is |
| --- | --- |
| "GitHub refused the token" | It has run out, or a letter is missing. Make a new one, as in step 4 |
| "The token may not write to …" | Under **Permissions**, **Contents** is missing or only *Read*. Mend the token at GitHub |
| "GitHub found no …" | The name beside **Repository** is not quite the folder's, or the token was made for another folder |
| The address says 404 | Wait ten minutes. Then look at step 3 again |
| "… was not written by this app" | You chose a folder that has something else in it. Make one for the guide alone |
