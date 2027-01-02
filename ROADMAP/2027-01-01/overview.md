# Plan: Ghouls'n Ghosts port

## Goal

The complete game, playable in the browser and as a desktop program, with a new engine and the
assets of the player's own ROM set.

## Scope

In: the original stages, enemies, weapons, armor magic, bosses, music and effects, for one
player. Out for now: two alternating players, service menus, other regional sets.

## Milestones

| # | Milestone | State |
| --- | --- | --- |
| 1 | Viewer: graphics, palettes and maps of all stages | Done |
| 2 | Arthur: moving, jumping, crouching, ladders, throwing | Done |
| 3 | Stage 1 with enemies and boss | Done, with the gaps below |
| 4 | Sound: sequencer and synthesizer | Done |
| 5 | Stage 1 faithful to the original | Done, waiting for the owner's review |
| 6 | Weapons and gold armor magic | Done, waiting for the owner's review |
| 7a | Stage 2, with its boss | Done, waiting for the owner's review |
| 7b | Stage 3, with its boss | Done, waiting for the owner's review |
| 7c | Stage 4, with its boss | Done, waiting for the owner's review |
| 7d | Pause menu, with settings and keys | Done, waiting for the owner's review |
| 7e | Stage 5, with its boss | Done, waiting for the owner's review |
| 7f | Last boss (level 9 of the ROM) | Done, waiting for the owner's review |
| 8 | Story, title, demonstration, opening scene, map, second loop, ending, parade of enemies, ranking and continue | Done, waiting for the owner's review |
| 9 | What the records list as approximate | Done, but for what the last entry of 2026-12-25.last-details lists |
| 10 | Touch controls, and full screen when a phone is held sideways | Done, waiting for a test in real phones |
| 11 | Builds and releases with GitHub Actions, published in GitHub Pages | Done |
| 12 | Wide screen and scenes, soft edges, saved games | Done, waiting for a test in real phones |
| 13 | Engine for launchers, and its card in play.germade | Done |
| 14 | Mod that corrects the faults of the original, off by default | First four done |
| 15 | Program for Linux and macOS, for play.germade's desktop launcher | Written, waiting for a release and the owner's review |

### Gaps of stage 1 (milestone 5)

- Its objects come from the ROM and its reapers follow measured rules since the record
  2026-12-24.stage-1-corrections, which also lists what is still approximate.
- Difficulty and feel need the owner's review.

## Schedule

Milestones 1 to 6 and stages 2 to 5 were done on 2026-12-24, and the last boss on 2026-12-25. The remaining lengths are placeholders that show
order and relative size, not commitments: nothing has been measured to estimate them.

```mermaid
gantt
    title Project plan
    dateFormat YYYY-MM-DD
    section Done
    Viewer, Arthur, stage 1, sound :done, m1, 2026-12-24, 1d
    section Stage 1
    Review by the owner            :r1, after m1, 1d
    Faithful stage 1               :done, m5, 2026-12-24, 1d
    section Whole game
    Gold armor magic               :done, m6, 2026-12-24, 1d
    Stage 2                        :done, m7a, 2026-12-24, 1d
    Stage 3                        :done, m7b, 2026-12-24, 1d
    Pause menu                     :done, m7d, 2026-12-24, 1d
    Stage 4                        :done, m7c, 2026-12-24, 1d
    Stage 5                        :done, m7e, 2026-12-24, 1d
    Last boss                      :done, m7, 2026-12-25, 1d
    Screens, second loop           :done, m8, 2026-12-25, 1d
    section Publishing
    Touch and full screen          :done, m10, 2026-12-25, 1d
    Workflows                      :done, m11, 2026-12-25, 1d
    Wide screen and soft edges     :done, m13, 2026-12-25, 1d
    Wide scenes, saved games       :done, m14, 2026-12-25, 1d
    Releases by the owner          :done, m12, 2026-12-25, 1d
    section Launcher
    Engine for launchers           :done, m15, 2026-12-30, 1d
    Release, card in play.germade  :done, m16, 2026-12-30, 1d
    section Mods
    Faults of the original         :done, m17, 2026-12-31, 1d
    section Desktop
    Program and packages           :done, m18, 2027-01-01, 1d
    Release, place in the launcher :m19, after m18, 1d
```

## Risks

- **Enemy logic is code, not data.** Each enemy has to be studied one by one; this is most of
  the remaining work.
- **Rights.** The game and its assets belong to their owner. The repository must stay free of
  them, and publishing the port, even without assets, deserves thought first.
- **The second loop** is done. Its weapon was only measured against a few enemies.
