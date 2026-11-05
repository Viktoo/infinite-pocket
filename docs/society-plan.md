# Society: people who start things

Status: built on `vik/society`, 2026-11-05. Open questions decided as recommended:
1 hour day, Peaceful means a shove with no health loss, barter and debt, old age with
a long lifespan, anyone ungenerous may lie. Where the build differs:

- Day length is a constant (`DAY_SECONDS`), not a setting.
- Plans don't stack: a goal offers its next step when it is ready.
- Trait and relationship keyword lists stay as a fallback for the first reading of a
  persona.
- The chronicle is journal notes and `pocket chronicle`, not an in-world book.
- A shared clean copy still carries all of this state.
- Locking someone up is only `lock` on a door. Nothing in the prompts points at it.
- Lies only twist who caused something, or come as a `claim`. A found-out claim costs
  nothing in the engine.

Goal: a village where people fall in love, hold grudges, get ideas and do things
together, and the place visibly changes. Assume LLM calls become free and
instant in five years. This is the harness for that day.

**The test.** The word "wedding" appears nowhere in `src/`, not even in a prompt
example, and villagers still set out chairs and gather at the gazebo. Same for
mayor, shop, jail, religion, funeral. This is the basketball test from
`emergence-plan.md`, one level up.

## The bet

The engine owns what must be true:

- what exists
- who knows what
- who agreed to what
- what got done
- what a body can physically do

The LLM owns why, and what next. It reads ideas. The engine only counts them.

So a wedding is never a type in the engine. It is an idea in some heads, a plan
someone wrote, tasks people took, chairs that are really there, and people who
really came.

## What stops this today

| Finding | Where | Effect |
|---|---|---|
| `partner` is only set when a world is seeded, from words in the persona | `sim/social.rs:323` | Nobody can fall in love during play, so no new couples form and no children come from them |
| An `aim` always becomes `Want::Words`, and those give the scorer no steps | `sim/goals.rs:461`, `sim/scorer.rs:518` | A long aim does nothing unless the planner happens to act on it |
| Nothing calls for an aim | prompts only offer it | Nobody sits and thinks what they want from life |
| Goals have one owner, joint actions have two people | `goals.rs:71`, `social.rs:139` | Nothing for three or more people |
| `Activity::Other` has no `JointKind` | `social.rs:85,130` | "Let's paint the fence" can be proposed but never happens |
| Seeing harm only adds fear, and people have no attack verb | `sim/fear.rs:36`, `sim/scorer.rs:107` | Nobody avenges anyone, and nobody defends the dog |
| A later decision replaces the current plan | `sim/npc.rs:758` | Long work gets lost to small interruptions |
| A `make` appears whole, in one deed | `sim/interp.rs` | No building over time, and nothing half-built to see |
| Only `Rel.owner` for animals and `Origin.made_by` | | No "mine", so no theft and no shop |
| No schedules, and a day is 20 real minutes | `render/sky.rs:7` | Routines would rush past: a walk across the village takes a game hour or more |
| Remains go after 3 days, `age` never advances | `sim/remains.rs:22`, `sim/life.rs` | No graves that last, no death from old age |
| Traits and relationship kinds come from word lists | `npc.rs:72`, `social.rs:311` | Against our no-keywords rule |

## Seven primitives

### 1. Feeling

One function, `appraise(witness, event)`, replaces the fear-only path in
`hurt_by`. Weight = how much the witness cares for the one harmed, less how much
they care for the one who did it.

That weight splits by `brave` and by the strength gap:

- into `Rel.fear`, as today
- into a new `Rel.anger`, one way each, fading over days

`Rel.awe` comes from seeing what people here can't do (`surprise.rs` already
measures this).

The scorer gets one new row, confront: anger × courage. With no LLM that means
take up something that strikes, then strike. With an LLM the planner hears "you
are furious at X" and picks: shout, fetch others, swing, or plan revenge for
next week.

Nothing names phantoms, dogs or the traveler. The same path covers a phantom
killing a friend and the traveler kicking someone's dog.

### 2. Idea

A sentence that lives in heads: "the dead belong in the ground", "the one who
makes things from nothing hears us", "thieves should be locked up", "a good
morning starts with tea", "how to steam a plank".

Ideas extend beliefs (`Claim::Idea`), so they reuse rows, gossip, sureness and
the cap. The new parts:

- **Conviction runs −1..1.** People can oppose an idea, which makes factions.
- **Spread** by talk: uptake = trust × teller's conviction × openness. Also
  weakly by seeing it practised, so a silent order still passes things on.
- **Change:** a retelling may reword it, and the new text is a child idea. Schisms
  come from this.
- **Selection:** ideas fade unless retold or acted on. What lasts is what is
  practised, which guards against talk that never lands.
- **Skill** is an idea plus practice hours. The interpreter's reply names what
  was practised, and the holder's level goes into `actor_about`. The
  interpreter's cache key must include that level.
- **Technology** is the same thing: what someone like them could do grows with
  what they know how to do. A person can teach an idea.
- **Culture** is only a count of ideas among local people: "most here hold…, some
  hold…". It goes into prompts.

At genesis, each settlement gets a few ideas it takes for granted. Neighbours
differ, and many things are simply missing. One village may never have thought
of marriage.

The engine never reads an idea's text. With no LLM, ideas do nothing, and we
accept that.

### 3. Aim and habit

- `Want::Words` gets steps by asking the planner for the next one, which fixes
  the dead aims.
- Goals gain `every` (an hour window, optionally a place) and `with` (people).
  A goal with `every` reopens itself, which makes it a habit.
- Doing it raises its priority. Skipping it lowers it. Habits strengthen or
  die out.

Watching the sunrise and tea with a friend are both this one field. A taste for
coffee is an idea the person holds about themselves.

### 4. Plan

The central primitive: a goal many people can share. `Joint` stays for bodies
moving in step (carrying, catch).

```
Plan { what, why, by, place, when, open_to, people[(who, role)], tasks, status }
Task { text, role, want, after[], at, need_n, layout, claimed_by[] }
```

- **Writing it.** Someone's planner says `"plan": "…"` and a new `PLAN_TASK` call
  writes the tasks from who and what is really around. Names are checked like
  deeds, and bad ones go back once.
- **Doing it.** Claiming a task makes an ordinary `Goal` (`Source::Plan`), and all
  the goal machinery runs it. There is no second execution system.
- **New wants, all generic:** `Count { what, near, n }`, `Gathered { place, n }`,
  `Did { verb }`.
- **`after` gives order.** The prepare, gather, moment sequence is only tasks in
  order: chairs before guests, vows before cheering.
- **`layout`** (rows, ring, line, scatter, around a focus) hands each claimant the
  next slot. This one thing makes coordination look coordinated: chairs in rows,
  mourners round a grave, soldiers in a line.
- **Hearing of it.** A plan is a belief, so news of it travels by gossip and by a
  new say-to-everyone-nearby.
- **Joining** is a choice, never forced. Open tasks appear on the menu, scored by
  feeling for the planner × conviction in the idea × sociable. People come because
  they like the couple. Someone jealous might not, or might tip the chairs over.
- **Ending.** A plan closes when its tasks are done. One nobody works on lapses.
- **Plans don't get lost.** Interruptions stack instead of replacing (the fix for
  `npc.rs:758`).
- **Small plans.** `propose` with free words creates a two-person plan, which
  fixes `Activity::Other`.

**An institution is a plan that doesn't end:** members, plus tasks with `every`.
A shop is one person's standing plan. A guild, a council, a congregation and an
army are the same shape. There is no separate group type.

### 5. Site

Large `make`s become sites: a real thing with `progress` 0..1, a list of what it
needs, and people working on it. Work rate adds up across workers and skill.
Materials are brought and used up. Sites persist, so an abandoned ship stays half
built, and that is a story too.

Showing it: clip any shape at a height set by progress, both on the GPU and in
CPU collision. This works on every SDF the LLM ever wrote and adds no new types.
That matters because shader build time already holds guests back. Scaffolding and separate parts are ordinary types the
LLM may choose to add. **To prove first:** the clip's render cost.

### 6. Claim

"X is held to be Y": `{ subject, word, of, by }`. Words are free text: mine, mayor,
husband of Ben, prisoner, god. People accept or reject a claim through their
beliefs. Its weight is the share of locals who accept it. A king nobody obeys is
just someone with a hat, and a mutiny is that share falling.

The engine reads only three things:

- **Mine:** taking what is someone else's without their leave becomes an event
  people witness and appraise. Theft emerges from this.
- **Bond:** both people agree, and either can end it. This sets `partner`, at any
  time in play.
- **Lock:** a door's state. A key or its owner opens it, and force breaks it
  (strike-wear already does this). A jail is a locked room plus an idea plus people
  willing to walk someone there.

Orders are `ask` with the weight of the asker's standing shown to the one asked.
Nothing compels them. Exchange is a two-sided `give`. Debt is a claim.

### 7. Layers of mind

| Layer | Runs | Does | Free LLM future |
|---|---|---|---|
| Reflex | every frame | dodge, flinch | same |
| Scorer | seconds | what to do now, no LLM | shrinks to a floor |
| Planner | events, 60 s gap | next steps | every moment |
| **Reflection (new)** | dawn, or after a strong feeling | aims, habits, new ideas, what bothers them here, what they'd change, who they love | hourly or more |
| Plan writer (new) | when someone wants one | tasks | same |
| **Chronicle (new)** | once a game day, per settlement | the town's story; drives no one | every hour, and runs far places |

Reflection is the engine of this design. It is where "we need a wall", "this place
needs a bench" and "I want to marry Rosa" come from. It sees what stands in the
settlement and what happened lately. The prompt never lists things to want.

The budget works today: 12 calls a minute is 240 per game day, and 30 people
reflecting once each takes 30 of those.

For five years out, the only change is dials going up. The rest of the design
stays. Build each context from named queries, so that one day the LLM can call them
as tools and pull what it needs, instead of being handed a block.

## How the wish list lands

| Wish | Made of |
|---|---|
| Romance, marriage | Reflection aim, bond by mutual consent, an idea of marriage if the culture has one |
| Wedding: chairs, gazebo, everyone there | Plan with `Count` + `layout`, `reshape` on the gazebo, `Gathered`, gossip |
| Children | Existing `step_life` once bonds can form; off screen, adults only |
| Burial and words at the grave | Idea + plan: `ground` dig, two-person carry of remains (exists), fill, marker, gather, say |
| Sunrise, coffee with a friend | Habit with `every`, `with` |
| Loony | New `strange` trait; reflection may make false beliefs (`source: imagined`) and odd habits |
| Defending friends, the dog, fighting phantoms | Feeling |
| Walls | Fear → reflection → idea spreads → plan → site |
| Decor, improvements | Reflection → `make`, `place`, `reshape` (all exist); only the motive was missing |
| Home, ship, technology | Site, skill and know-how ideas, plan |
| Clothes shop, weapon shop | Standing plan, mine, exchange; the reason comes from demand (fear makes people want weapons) |
| Woodworking skill | Idea + practice |
| Mayor, king | Claim + acceptance; a plan to settle it, or a threat |
| Jail | Theft + anger + idea + lock |
| Religion, worship of the traveler | Awe → idea → habit → shrine plan; schisms from rewording |
| Drama | Conflicting aims, secrets, lies, jealousy on bonds |
| War | Anger between groups + a standing plan (see Far places) |

## Overfit check

Cases not in the wish list:

- **Moon base:** air-lock drill and ration rota are plans with `every`. Works.
- **Silent monks:** this broke the first draft, because ideas spread only by talk.
  Fixed by spreading through seen practice.
- **Sea people:** the dead go on a burning boat. Same plan, different idea, using
  fire and vehicle physics. Works.
- **Pirates:** captain is a claim, mutiny is acceptance falling, the ship is a site.
  Works.
- **Nomads:** moving camp is a plan, but `def.home` must be able to change. Small
  gap, add it.
- **Mother otter:** feeling works with no words, and the existing hunt verbs defend
  the young. Plans and ideas stay with minds that think. Works.
- **Hermit:** a plan of one, habits. Works.
- **World with no death:** burial never comes up. Correct.

## What we will not build

- `Marriage`, `Religion`, `Job`, `Faction`, `Law` or `Economy` types
- A kinds-of-plan enum
- Wish-list words in prompts: examples teach the LLM to repeat them, and every
  village would marry and elect a mayor
- A director that pushes stories along; the chronicle only reads
- Forced attendance or forced obedience

## Hard rules, in the engine, not left to the LLM

- Bonds and births need two grown bodies (`growth >= 0.99`). No romance, flirting
  or courting with a child, whatever a prompt says. The check sits at the bond,
  the plan writer's output and the reply parser.
- Having children stays off screen. A couple, a home, a night, then a child.
- Caps stay: things, open plans per settlement, sites per settlement.
- Peaceful has no night beings. Whether villagers may hurt the traveler there is an
  open question below.

## Risks

- **All talk, no deeds:** ideas fade unless practised, and metrics count only what
  landed in the world.
- **Every village the same:** different genesis ideas, no examples in prompts.
- **Too many types slow shaders:** reuse types first, clip instead of parts.
- **Mobs:** anger comes only from what was seen, and much less from what was heard.
  Watch for one kick wiping out a town's goodwill forever.
- **Plans that stall:** they lapse, and the half-built thing stays.
- **Walls that don't work:** `go_after` sidesteps at random when stuck. Check that a
  closed ring really stops a walker, or walls mean nothing.

## Far places

Today people beyond 512 m don't run at all. Three steps:

1. A settlement runs whole if any part is in range, so a plan isn't cut in half.
2. Far settlements advance by chronicle: once a day the LLM says what happened, and
   that lands as real changes (site progress, births, deaths, ideas).
3. War last: an army is a plan with a route. Far off it is resolved by numbers and
   told by the chronicle; near, it is bodies on the route map.

## Player

- People invite the traveler, and asking "can I help?" claims a task.
- The traveler can be loved, hated, blamed or worshipped, like anyone.
- The chronicle can be a real book in the world, so we learn what happened while
  away from inside the game, without a new HUD screen.
- Multiplayer: everything runs on the host. Guests only need site progress and what
  people are doing mirrored.
- A clean shared copy keeps a world's genesis ideas and drops what was learned in
  play.

## Build order

Each step is one branch with a scripted-LLM proof in `src/sim/tests.rs`. From step
2 on, also run a real LLM on a copy of Maple Cove.

| # | Build | Proof |
|---|---|---|
| 0 | Day length setting (bodies-plan step 4), plans that stack | Watching a sunrise fits inside the sunrise |
| 1 | Feeling | Friend killed by a phantom: a brave villager strikes it, a timid one flees and warns. Traveler kicks a dog: its owner confronts them. No LLM needed |
| 2 | Reflection, habits, traits as numbers, dead aims fixed | A person goes to the bluff at dawn two days running, and brings a friend the third |
| 3 | Bonds, ageing, children growing a persona from their memories | Two strangers court, bond, have a child; the child can't be courted |
| 4 | Ideas, skill | An idea spreads in one village and not the next, rewords, fades if unused; a silent order learns by watching |
| 5 | Plans, layout | First a burial, using only verbs we have. Then chairs in rows and most of a fond village gathered, with no wish-list word in `src/` |
| 6 | Sites | Two people raise a wall over days; it survives a save half-built; it stops a walker |
| 7 | Claims, lock, exchange | A shop with stock; a theft is seen; someone is locked up; a mayor loses their standing |
| 8 | Chronicle, far places, war | Return after a week away and the other village has changed |

Steps 1 and 2 are cheap and change the feel right away. Step 5 is the big one.

## Measuring

`pocket sim` adds to its `emergence` block:

- plans finished and people per plan
- ideas held by over half a settlement
- ideas that differ between settlements
- things changed by people per day
- bonds, births and deaths
- habits kept for three days
- claims with majority acceptance
- plans started that nobody wrote into the world seed

Then a reader test: run seven game days with a real LLM and give the chronicle to
another LLM, asking what surprising thing happened and whether it follows from what
came before. Read these ourselves. Numbers won't tell us if it is a good story.

## What real runs taught us

Fresh Maple Cove and Marinella, 30 to 64 game hours, about $9 for 40 hours.

- Who a goal names, or who they feel most about, stays in mind when out of sight. Without this nobody went to find anyone.
- After dark the grown stay up as long as they are sociable, up to three hours, unless the dark hunts. Bed at sunset made every sunset plan fail.
- A plan holds someone up at night only within three hours of its hour.
- A body stopped by furniture looks for a way round. With no way to bed, they lie down where they are.
- A stray throw is nobody's blow. Fear moves feet only while someone is dangerous.
- Open: no bond yet in 64 hours, though courtship now happens. Claims are rare. Catch is often proposed with no ball in reach. A sleeper's refused gift is retried.
