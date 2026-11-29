# Colour

One colour, one meaning, everywhere: the Mac and Windows app, the iPhone app, the phone's web
remote and the site.

**Ember means "needs you".** A thread waiting on the user (an approval, a question, a plan to
review, a secret asked for, a turn a quit cut off) wears ember wherever it shows: its dot in the
sidebar and the Inbox, the composer's waiting pill, its tab's glyph, the approval and question
cards, the menu bar or tray icon's dot, the phone's Needs you block, badges and Live Activity.
Ember is also the **one main action** on a screen: Send, Allow, "Approve and start", Keep all,
Get started, Download. Nothing else is ember.

**Working is neutral and moves.** A thread at work shows a loader in the ink that turns (a step a
second in the sidebar, as its clock ticks), the menu bar glyph blinks, the phone's dot pulses. Hue
is kept for the user.

**There is no amber.** A warning that doesn't need the user yet (a context window three quarters
full, usage past 80%, a missing worktree folder, conflicts on a pull request, a paused turn at a
usage limit) is the ink, with its words or icon saying what it is. Red is for what broke;
emerald for what's done and unseen.

## Values

The site's (`site/DESIGN.md`), the source of truth:

| Token | Paper (light) | Night (dark) |
| --- | --- | --- |
| ember | `#EE5A24` | `#FF7A3D` |
| ember under the pointer | `#F26A37` | `#FF8A52` |
| text on ember | `#1F1714` | `#1D1A2C` |
| **ember-ink**: ember as words and links | `#C23F0F` | `#FF7A3D` |

**ember-ink.** Paper's ember is 3.1:1 on Paper's surfaces, short of WCAG AA for body text, so
ember as words ("Interrupted", "Keep file") and links take a deeper shade of the same hue,
`#C23F0F`: 4.7:1 on the darkest Paper surface. Night's ember reads as it is (6.6:1 and up).
Dots, marks and icons take plain ember. Text on an ember fill is dark in both modes (5.1:1 on
Paper, 6.6:1 on Night); white on ember is under AA in both and is never used.

## Themes

Every theme, built-in or the user's, keeps these values for "needs you" and the main button. A
theme's `accent` tints links, selection and what's chosen (a picked answer, the active tab's line,
a switched-on mark); without one, Trek's own themes draw those in the ink. A built-in theme
never picks an orange or amber accent, which would read as ember (Journal's is olive, Alpenglow's
alpenglow pink); one that wants warmth takes ember's own values. Chart series and project colours
leave out orange and amber.

## Where it lives

- Desktop: `crates/trek-palette` (`needs_you`, `needs_you_text`, `send`, `working`, `caution`,
  `accent`) and the theme file `crates/trek-assets/assets/themes/trek.json` (`primary.*`); the
  menu bar and tray glyphs from `assets/brand/menubar-*.svg` (`script/windows-icons.py --glyphs`).
  Windows wears ember too.
- iPhone: `ios/Trek/Design/Looks.swift` and `Theme.swift` (`Trek.needsYou`, `Trek.caution`,
  `Trek.working`).
- Web remote: `site/remote/remote.css` (`--ember`, `--ember-ink`, `--needs-you`, `--working`,
  `--caution`).
- Site: `site/DESIGN.md`.

Tests hold it: `trek-palette` checks its values against `site/DESIGN.md` and the theme file, the
contrast of ember text and fills, and that no chart series is ember; `trek-core`'s themes test
refuses a built-in orange accent that isn't ember; `LookTests` checks that no look changes ember.

State is never colour alone: each mark is named for screen readers ("Needs you", "Working",
"Plan to review").
