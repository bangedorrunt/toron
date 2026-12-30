# What can happen between the app and the terminal

The app keeps nothing itself: it shows what follows from toron's log. A terminal keeps nothing either: a pane is only the
place where one process of an agent runs. What must agree is the log and the processes that really exist, and one rule
brings them together, whatever happened and in whatever order: `World.next` and `World.over` in `core/keep.blood` say what
toron does next and which process has to end, from the world and the processes it hears. Asking again is all it takes.

**Proved** is walked whole in a small world (`core/keep_tests.blood`): one captain with one ask, the same with a stand-in,
a captain with one of a crew and two asks, the same where the crew is sent away and called back, and a captain with a crew of two kinds. Every line below marked so can happen there at any moment of a turn and
together with every other one. The laws: an agent never has two processes, what is owed is told in the end, what runs
is in the end what you chose, no process stays that has to go, whoever was not sent away or stopped is there in the end, and
nobody who left, whom you stopped or sent away comes back by itself.
In the end means: as long as toron comes back up, panes open and agents begin their turns now and then.

**Storm** is the real program, with real processes, panes and kills at random (`trials storm`, in Rex, Herdr-Core, tmux and with
no panes). Afterwards the world that toron has, the one a reader of its log works out as the app does, the programs that
exist and the panes that exist must be one.

**Harness** is Claude Code, OpenCode or Pi itself in a real pane, against a model that follows a script (`trials harness`, and `trials mixed` for a crew of two on OpenCode
and one on Pi). GitHub
runs it with the newest version of each: OpenCode 2 once came out as another program, and nothing here noticed.

**Letters** is three projects on one toron, or on three machines, whose captains write to each other while everything is
killed at random, the ways between the machines too (`trials letters`). The rules behind it are walked in
`core/letters_tests.blood`: whatever is on its way comes late, twice or never.

**Moves** is a project that is sent from one of three machines to the next, by the app and in a terminal, while the ways are
cut for up to nine seconds and the agents, toron, the app and whoever carries it are killed at random (`trials moves`). At any
time it is at work in one place at most; at the end everything asked has ended once and what landed is on main where it lives.
Then its machine is given up while it is only out of reach, and has to yield when it is back. The rules are walked in
`core/homes_tests.blood`.

**Leads** is somebody from outside who leads such a project from the machine where it began, while it moves, the ways are cut
and whoever waits for news is killed (`trials leads`): all that is asked is heard, and each answer counts once.

**Lasts** is a real harness in a real Rex or Herdr-Core that is killed under it (`trials lasts`), not as root.

**Bench** weighs toron as t3code's own benchmark weighs t3code (`trials bench`): the real Claude Code, a model that says the same
words at the same pace (`trials pace`), the same windows, and one client that sees all of it and asks.

**Scenes** are small plays with a real daemon (`scenes_tests.blood`).

## Panes, windows and terminals

| What happens | What toron does | Tried by |
| --- | --- | --- |
| You close an agent's pane, or its tab or window, while it works | The program ends with all it started. What it was at is told to its next process, in a new pane, in the same session of the harness | proved, storm |
| You close it, or leave the program, while the agent has nothing to do | You sent it away: it is offline until you call it back or there is something for it to do | proved, storm, lasts |
| You rename a pane or move it elsewhere | Nothing. It is known by its number, not by its name | storm |
| You close your inbox | It stays closed | storm |
| Rex or Herdr-Core dies or is ended | Its agents are restoring, and no pane starts it again before one has something to do. Up again it brings each back in the pane and the session it was in, and no model is asked for that. Rex wants a line in its settings for it, which `toron doctor` shows; neither does it for root | proved, storm, lasts |
| It is up again and has not brought an agent back within ten seconds, as tmux never does and Herdr-Core does not twice in a row | toron closes what is empty and opens a new pane | storm, lasts |
| It brings an agent back that toron has started elsewhere, that is no longer wanted, or twice | toron refuses it, and that pane closes | proved, storm |
| It is ended and started again at once | That is not taken for a pane that you closed | storm, lasts |
| You end a session of the terminal, while the rest goes on | As if you closed every pane in it | storm |
| No pane opens: the terminal is not running, or not installed | What is owed waits. The thread and `toron status` say what is in the way, and toron tries again every 15 seconds | proved, storm |
| The terminal, or whatever started toron, does not know where an agent's program is, and a new terminal of yours does | toron asks your shell, and gives each pane what it finds itself | scenes |
| Two panes open at once in a terminal where nothing is open yet | One after the other, in one session | harness |
| An agent's program is killed or crashes | Another process goes on with what is owed. Lost again and again over the same thing, toron asks you about it | proved, storm, harness |
| The same while it has nothing to do | It is there again within a second, and later the more often that was in vain | proved, storm |
| You ask it something while it is still starting | It takes that along | proved, harness |
| The session an agent was in is not there any more | It begins another, with what is owed | harness |
| The process that watches a program is killed, and the program lives on | The program is ended before another starts | proved, storm |

## toron itself

| What happens | What toron does | Tried by |
| --- | --- | --- |
| toron is killed, or the machine loses power | The panes go on. Up again, toron waits a moment for whoever is still there to say so, and starts nobody twice | proved, storm |
| An agent's turn ends, or fails at a limit, just while toron is starting again | Its harness says so again until toron hears it | scenes, storm, harness |
| `toron down` | Every agent ends, and nothing is left behind. Up again, they go on where they were | storm, harness |
| Ctrl-C in the terminal where the app runs | The app ends, and what it started goes on | the walk through the app |
| `toron serve` right after its end | It waits for the one before to let go of the log | storm |
| A newer toron takes over a project | It reads what the older one wrote, and whoever follows the project sees it as this one does | the walk through the app, the Mac |
| The app is opened from the Finder, the Dock or a shell in some pane | toron starts the same each time, and finds what your own shell finds, and Rex | scenes, the Mac |
| A process of before still speaks | It is not heard | proved, storm |

## What you change

| What happens | What toron does | Tried by |
| --- | --- | --- |
| You change the harness, the model or how hard it thinks, while the agent rests | Its process ends at once, and the next one runs on what you chose | proved, storm, harness |
| The same while it works | It finishes its turn on the old one and gets nothing more there. The app says so, with a button to have it at once | proved, storm |
| You press that button | The turn ends now, and what it was at goes on in the new process | proved, storm |
| You choose other panes | The same, for the place | proved, storm, harness |
| You change what some of the crew run on, or how many there may be | Whoever is on something still wanted stays on it, those at work before the others. The rest change over, each at the end of its turn, and whoever is one too many leaves after its work | proved, storm, harness |
| One kind of the crew reaches its limit | The others take over what it had not sent, and more of them come if you allow more. Only when all are at their limits does work wait | proved, scenes |
| One kind of the crew cannot be started: not installed, not signed in, no such model | After three tries the same as at a limit, and it is tried again ten minutes later. With nobody else to do it, toron asks | scenes |
| You give the captain other words or another name | It keeps its process, and has the words from its next brief on | storm |
| A limit was met on the old model, and you choose another | Nobody waits for it any longer | proved, storm |
| You name a stand-in while a limit lasts | It goes on there, and back when the limit is over | proved |
| You stop an agent | Its process ends, and nothing but your word starts it again: not a late message of its own, not a limit that is over | proved, storm |
| You send an agent away | Its process and its pane end. Whoever owes something is not sent away, only stopped | proved, storm, lasts |
| A captain sends one of its crew away | The same. It cannot do that to anybody else, nor let go on whom you stopped, and work goes to those who are there first | proved, lasts |
| Who was sent away was at a limit, or on a stand-in | It stays away when the limit is over | proved |
| You call it back, or ask it something | It is there again, in the session it had | proved, storm, lasts |
| You let a captain go | Its crew leaves with it, and all their processes end | proved, storm |

## At the pane

| What happens | What toron does | Tried by |
| --- | --- | --- |
| You type to an agent that rests, or that works | Its harness takes it, and the thread shows it once | harness |
| You interrupt it with Escape | It is left alone, and goes on when you say something there. After 45 minutes without a word another process goes on with it | harness |

## What is only tried, or open

- The storms and the harness trials are random and scripted runs, not proofs. Nor does a model prove the program: it is tied to
  it by being the same source, and by these runs.
- In the models of `keep_tests.blood` a lost session is not counted, so that they stay small. That toron asks you after a few is
  walked in `world_tests.blood`.
- Real harnesses are tried on Linux in tmux, and by hand in Rex 1.1.0-preview.4 and Herdr-Core 0.1.23; last with OpenCode 2.6.7, Claude Code
  2.1 and Pi 1.11. Nobody has tried on a Mac whether Rex and Herdr-Core bring agents back. GitHub's checks try the scenes, storms and landings on a Mac, with
  no panes.
- A terminal on another machine, reached through Rex, has been tried between two Rex servers on one machine.

## Guards

`trials/parity_tests.blood` holds `PARITY.md` and the names of the page files against each other; `trials/routes_tests.blood` holds every path the page asks against the routes of the two servers, and every route against its callers. The latter saw `/limits` asked of the hub at the time it was written (the page is moving `/limits` into the app).

## Running them

    TORON=$PWD/toron blood test trials --release     what toron has to do for people and agents, scene by scene
    blood build trials -o /tmp/trials
    /tmp/trials                                      says what else there is
