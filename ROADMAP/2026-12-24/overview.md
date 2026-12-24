# Plan: Ghouls'n Ghosts port

## Goal

The complete game, playable in the browser with a new engine and the assets of the player's
own ROM set.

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
| 5 | Stage 1 faithful to the original | Next |
| 6 | Weapons and gold armor magic | Pending |
| 7 | Stages 2 to 5, with their bosses | Pending |
| 8 | Title, map screen, continue, second loop and ending | Pending |

### Gaps of stage 1 (milestone 5)

- Enemy behaviour was imitated by observation; health, hitboxes and timings of common enemies
  are approximate. The boss health is the original one.
- The magician that turns Arthur into a duck does not come out of the chests.
- Missing scenery: lightning, rain, leaves, rolling rocks and moving mounds.
- Sounds of picking up items and of the game over screen are stand-ins.
- Axe and dagger exist, but their behaviour is invented.

## Schedule

Milestones 1 to 4 were done on 2026-12-24. The remaining lengths are placeholders that show
order and relative size, not commitments: nothing has been measured to estimate them.

```mermaid
gantt
    title Project plan
    dateFormat YYYY-MM-DD
    section Done
    Viewer, Arthur, stage 1, sound :done, m1, 2026-12-24, 1d
    section Stage 1
    Review by the owner            :r1, after m1, 1d
    Faithful stage 1               :m5, after r1, 3d
    section Whole game
    Weapons and magic              :m6, after m5, 3d
    Stages 2 to 5                  :m7, after m6, 12d
    Screens, second loop, ending   :m8, after m7, 4d
```

## Risks

- **Enemy logic is code, not data.** Each enemy has to be studied one by one; this is most of
  the remaining work.
- **Rights.** The game and its assets belong to their owner. The repository must stay free of
  them, and publishing the port, even without assets, deserves thought first.
- **Special stage mechanics** (moving ground, wind, rising platforms) will need engine work.
