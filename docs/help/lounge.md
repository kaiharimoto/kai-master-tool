# Duel a friend in a browser

Your friend needs no Neue: a browser is enough, on a computer, a tablet or a phone. Your own Neue keeps the table, so it stays open while you play. The app calls this **the Lounge**.

This page is for a friend **in the same house**, on the same Wi-Fi. For a friend elsewhere, see the end.

## You, once

1. Open **Settings**: click the page's name at the top left, such as **01 Builder**, and then **Settings**. Click **Sharing & integrations**, then **Lounge hosting**.
2. Beside **Passcode**, type a word for your friends, of eight letters or more. Press **Save**.
3. Scroll down. Beside **Port and name**, click the name that stands there, delete it with Backspace, and type yours. Leave the number.
4. Beside **Local network**, press **On**. Its words say an address, such as `http://192.168.1.20:47380`. **That is the address for your friend.** Yours may have other numbers.

## You, each time

1. On the same page, at the top, press **On** beside **The Lounge**. If your computer asks whether Neue may use the network, allow it.
2. Give your friend the address and the passcode.
3. Go to the page **Duel** and press **Set up a duel…** (or **New…**, if a duel is on the table). Under **Who you play** press
   **A friend**, and then **The Lounge**.
4. The address for your friend stands there too, with **Copy** beside it. Under **Bring a deck**, click the deck's name to choose yours, and press **Bring it**.
5. Under **Rooms**, type a name for your table and press **Make a room**. Press **Sit**. Your deck is listed under **Choose your deck**: press **Use**.

The duel starts by itself when your friend has done the same.

## Your friend

1. Type the address at the top of a browser, with `http://` before it and the number after it.
2. Type the passcode and press Enter, then a name and press Enter.
3. Press **Decks**, at the top right. **Upload .ydk…** takes a [deck file](import.md), or paste a code that begins with `ydke://` and press **Add**.
4. Press **Lobby**. Beside your room, press **Go in**, then **Sit**, then **Use** beside the deck.

   ![Your friend's lobby, with your room in it](pictures/today-lounge-friend.png)

## The duel

It goes as [a duel at one screen](duel.md) does: you move every card yourself, and the app does not know what a card says. Each of you first clicks their own dice. These things are different.

- Each of you sees only your own hand. Nobody presses Tab.
- **Draw for your turn yourself**: point at your Deck and press the D key.
- **After an attack, a small box comes to whoever loses something**, such as "Apply 600 to Mira". That player clicks it. If the monster attacked lies face-down, its player clicks it and presses
  **Flip** first. If no box comes, do it by hand: put the monster in the GY, or click your life points and type the loss, such as `-300`.
- **"Sam waits: respond, or pass"** comes when the other player activates a card. Press **Pass**, or **Respond** if you have an answer. Until then the other one waits, and can press **Go on anyway**.
- **To write to each other**, click **Say something** at the bottom right, type and press Enter. Press Escape before you use a key for a card again.
- **To take a move back**, press Ctrl Z. The other player is asked, and presses **Allow**.
- **To give up**, your friend presses **Concede…** at the top, twice. You press **Table…** and **Concede the duel**.

![The table in your friend's browser](pictures/today-lounge-table.png)

For another duel, go back to the room: your friend presses **Lobby**, and you press **Table…** and then **The Lounge's lobby…**. One of you presses **End the duel**. Then each of you presses **Use** beside your deck again.

If your friend's Wi-Fi drops, or they reload the page, it comes back by itself and the duel goes on. The seat is kept for three minutes.

When you are done, press **Table…**, **The Lounge's lobby…** and **Close the Lounge**, or close Neue.

## If your friend cannot come in

- Are both devices on the same Wi-Fi? A guest network often keeps devices apart.
- Did you turn **Local network** on after the Lounge? Turn the Lounge off and on again.
- An address with `localhost` in it works only on your own computer. Use the one beside **Local network**.

## A friend who is somewhere else

That needs an internet address of your own and a free account with Cloudflare, a company that carries the address to your computer. It takes an evening, once. [The Lounge](../LOUNGE.md) has the steps.
