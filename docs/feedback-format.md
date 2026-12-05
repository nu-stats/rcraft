# Feedback notes: the format every Craft uses

Each Craft app lets its users note what is not working, what is missing and what
could be better (Help > Feedback and ideas; in an app with a command window, also
`feedback` typed there). The notes stay on the user's computer: nothing is sent.
Every Craft writes them the same way, so one review (`/teleport-comments`, run from
any session; it hands the review to the standing "Craft comments" thread) can
read them all together.

RCraft's code for it: `crates/engine/src/feedback.rs` (the file) and
`crates/ui-egui/src/feedback_window.rs` (the window).

## Where the file is

- Desktop: `feedback.md` in the app's own data folder. RCraft: `%LOCALAPPDATA%\RCraft`
  on Windows, `~/Library/Application Support/RCraft` on macOS, `~/.local/share/rcraft`
  on Linux.
- Web: a browser cannot write to disk. The page keeps the notes in its own storage
  and has a **Download notes** button that saves `feedback-<craft>.md` in this same
  format. The owner puts downloaded files in `Documents\Craft feedback\`.

## The file

```text
# RCraft feedback

Notes typed in Help > Feedback and ideas. ...

## 3 | 2026-12-05 | Not working | new
Where: Statistics > Linear regression
What the user typed, on as many lines as it has.

## 4 | 2026-12-05 | Improvement | reviewed 2026-12-06
Bigger fonts in Results.
```

- First line: `# <Craft name> feedback`. The review uses it to tell the Crafts apart.
- Each note starts with `## id | date | kind | status`:
  - `id`: a whole number, one more than the highest in the file; never reused while
    a higher one stands.
  - `date`: `YYYY-MM-DD`.
  - `kind`: `Not working`, `Missing` or `Improvement`.
  - `status`: `new` when saved. The review changes it to `reviewed YYYY-MM-DD`,
    and to `done YYYY-MM-DD` once the fix has merged. The app shows it and never
    changes it.
- `Where: ...` (optional, the first line after the header): the window, the
  dialog's menu path or the command the user was on. The app fills it in.
- Then the note's own text. A line of it that starts `## `, or a first line that
  starts `Where: `, is saved with one space before it, and the space is dropped
  when read.
- `|` and line breaks are taken out of the date, status and `Where:` line.
- A note is cut at 10,000 characters. A file over 8 MB is not read.

## The window

- A choice of kind, a `Where` box filled in from what the user is looking at, a box
  for the note, **Save note**, and **Copy all** (every note on the clipboard, to
  paste into a message).
- The saved notes, newest first, with their status, each with **Remove** after a yes.
- A line saying where the file is kept.
- Web: the same, with **Download notes** beside Copy all.
