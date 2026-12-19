<div align="center">

# Mimiq

**Your clipboard, but it has a face.**

Mimiq remembers everything you copy, so you never lose a link, a color or a screenshot again.<br>
A small companion lives above your taskbar: click it, and all your copies are right there.

![Windows 11](https://img.shields.io/badge/Windows-11-0078D4?logo=windows11&logoColor=white)
![Local-first](https://img.shields.io/badge/data-stays%20on%20your%20PC-6E56CF)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

</div>

---

## Why Mimiq?

You copy dozens of things a day. Windows forgets most of them, and Win+V shows them as a plain list.

Mimiq keeps them all, shows each one as it really is (a color as a color, an image as an image), and lets you
paste any of them again in one click. Your copies stay on your computer: no account, no cloud.

## Meet your companion 👀

It sits quietly above your taskbar, and it pays attention to what you copy:

- Copy a **color**, and it turns that color.
- Copy **code**, and its eyes become `< >`.
- Copy an **image**, and it snaps it like a camera.
- Copy a **link**, and its eyes join into a 🔗.
- Copy **files**, and its eyes turn into sheets of paper.
- Copy a **password** from your password manager, and it looks away: it never keeps it.

It also keeps count: at 100, 1,000 or 10,000 copies, it throws confetti, and at midnight on New Year's Eve too.
And it dresses up on some days: pumpkin eyes on Halloween, sunglasses to nap in summer,
a party hat on the anniversary of your first copy.

When nothing happens for a while, it falls asleep. When you play a game or watch a video full screen,
it hides in the taskbar and comes back after.

## Getting started

1. **Launch Mimiq.** The companion pops up above your taskbar.
2. **Copy something**, anywhere, as usual (<kbd>Ctrl</kbd> + <kbd>C</kbd>).
3. **Click the companion.** It opens into a panel with everything you copied.
4. **Click a clip** to paste it into the app you were using. That's it.

You can also **drag the companion** anywhere on your screen, and **turn your mouse wheel over it** to flip
through your copies, pictures and colors included, without opening anything.

## What you can do

### 📋 Find anything you copied

- Everything is listed newest first, grouped by day: Today, Yesterday, and so on.
- **Search** by typing a few words, in any order. No need to get the capitals or accents right.
- The **text in your images** is searched too: look for a word you saw in a screenshot.
- **Click the app name** on a clip to see only what you copied from that app.

### 🖼️ See what you copied

- **Links** show the site's icon and the page's title and image.
- **Colors** show as a swatch, and you can copy them in another format (hex, `rgb()`, `hsl()` and more).
- **Images and screenshots** show as pictures, with the text in them ready to copy from their details.
- **Text and code** show as they are, with character, word and line counts.
- **Files and folders** show where they are, and open in one click.

Right-click a clip and choose **Details** to see it larger, with when and where it was copied.

### ⚡ Use it again

- **Click** a clip to paste it where you were.
- **Drag** a clip into any app: a document, an email, a chat, a folder.
- **Right-click** a clip to copy it, see its details, add it to your favorites or remove it.

### ⭐ Keep what matters

- **Favorites**: right-click a clip and choose *Add to Favorites*. They wait in their own tab.
- **Collections**: click **+** next to the tabs to make one (for a project, a client, a recipe…),
  then drag clips onto its tab. Drag clips around inside it to put them in the order you like.
- Right-click a collection's tab to rename or delete it.

### 🧹 Stays tidy

By default, Mimiq keeps everything. If you'd rather it forget old copies, choose a period in the settings
(a day, a week, a month or a year). Your favorites and collections are never cleaned up.

## Settings

Click the ⚙️ in the panel, or right-click Mimiq's icon in the system tray and choose **Settings…**

- **Volume** of the companion's little sounds, or off
- **Falls asleep after**: 10 seconds to 5 minutes, or never
- **Keep clips for**: a day to a year, or forever
- **Clear history**: erases every clip except your favorites and collections
- **Launch at startup**: start Mimiq when you sign in to Windows

## Keyboard shortcuts

Everything works with the mouse. If your hands are on the keyboard, these help once the panel is open:

| Keys | What it does |
| --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move through your clips |
| <kbd>Enter</kbd> | Paste the selected clip |
| <kbd>Ctrl</kbd> + <kbd>C</kbd> | Copy the selected clip, without closing the panel |
| <kbd>Ctrl</kbd> + <kbd>D</kbd> | Add it to your favorites, or take it out |
| <kbd>Delete</kbd> | Remove it from the tab you're on |
| <kbd>Tab</kbd> | Go to the next tab (<kbd>Shift</kbd> + <kbd>Tab</kbd> for the previous one) |
| <kbd>Esc</kbd> | Clear the search, or close the panel |

## Questions

**Where are my copies kept?**
Only on your computer, in `%APPDATA%\Mimiq`. Nothing is sent to an account or a cloud.

**Does Mimiq go online at all?**
Only to show a link's preview: it asks that site for its icon, title and image, like a chat app does when you paste a link.

**Is the text in my images read online?**
No. Windows reads it, on your computer. It needs one of your Windows languages to have text recognition installed.

**Does it keep my passwords?**
No. Password managers mark the passwords they copy as private, and Mimiq skips them.

**If I remove a clip from a collection, is it gone?**
Only from that collection. A clip is deleted once it's in no tab at all.

**How do I quit Mimiq?**
Right-click its icon in the system tray and choose **Quit Mimiq**.

## Install

Mimiq doesn't have an installer yet. Until it does, you can build it yourself:

1. Install [Rust](https://rustup.rs).
2. Download this repository, open a terminal in its folder and run:

   ```bash
   cargo build --release
   ```

3. Mimiq is ready in `target\release\mimiq.exe`.

<details>
<summary><b>For contributors</b></summary>

<br>

Mimiq is written in Rust with [GPUI](https://github.com/meetmimiq/gpui), the UI framework behind [Zed](https://zed.dev).
The code is split into crates under `crates/`; [CLAUDE.md](CLAUDE.md) describes how they fit together and the project's conventions.

Before sending a change:

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

Before this rewrite, the app was Micropaste, built with Tauri + Nuxt: it lives on in the git history, up to `v0.4.1`.

</details>

## License

[MIT](LICENSE). Icons by [Gravity UI](https://gravity-ui.com/icons), fonts [Outfit](https://fonts.google.com/specimen/Outfit) and [Geist Mono](https://vercel.com/font).

---

<div align="center">

Made for people who copy a lot. 📋

</div>
