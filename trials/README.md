# What can happen between the app and the terminal

The app keeps nothing itself: it shows what follows from toron's log. A terminal keeps nothing either: a pane is only the
place where one process of an agent runs. What must agree is the log and the processes that really exist, and one rule
brings them together, whatever happened and in whatever order: `World.next` and `World.over` in `core/keep.blood` say what
toron does next and which process has to end, from the world and the processes it hears. Asking again is all it takes.

**Proved** is walked whole in a small world (`core/keep_tests.blood`): one captain with one ask, the same with a stand-in,
a captain with one of a crew and two asks, and a captain with a crew of two kinds. Every line below marked so can happen there at any moment of a turn and
together with every other one. The laws: an agent never has two processes, what is owed is told in the end, what runs
is in the end what you chose, no process stays that has to go, and nobody who left or whom you stopped comes back by itself.
In the end means: as long as toron comes back up, panes open and agents begin their turns now and then.

**Storm** is the real program, with real processes, panes and kills at random (`trials storm`, in Rex, Herdr-Core, tmux and with
no panes). Afterwards the world that toron has, the one a reader of its log works out as the app does, the programs that
exist and the panes that exist must be one.

**Harness** is Claude Code, OpenCode or Pi itself in a real pane, against a model that follows a script (`trials harness`, and `trials mixed` for a crew of two on OpenCode
and one on Pi). GitHub
runs it with the newest version of each: OpenCode 2 once came out as another program, and nothing here noticed.

**Scenes** are small plays with a real daemon (`scenes_tests.blood`).

## Panes, windows and terminals

| What happens | What toron does | Tried by |
| --- | --- | --- |
| You close an agent's pane, or its tab or window, while it works | The program ends with all it started. What it was at is told to its next process, in a new pane, in the same session of the harness | proved, storm |
| You close it while the agent rests | Nothing, until there is something for it to do; then a new pane opens | proved, storm |
| You rename a pane or move it elsewhere | Nothing. It is known by its number, not by its name | storm |
| You close your inbox | It stays closed | storm |
| You end a session of the terminal, or all of Rex, Herdr-Core or tmux | As if every pane in it was closed. Each opens again when its agent has something to do | proved, storm |
| Rex dies and brings its windows back with nothing in them | toron closes those it knows as its own | storm |
| No pane opens: the terminal is not running, or not installed | What is owed waits. The thread and `toron status` say what is in the way, and toron tries again every 15 seconds | proved, storm |
| The terminal, or whatever started toron, does not know where an agent's program is, and a new terminal of yours does | toron asks your shell, and gives each pane what it finds itself | scenes |
| Two panes open at once in a terminal where nothing is open yet | One after the other, in one session | harness |
| An agent's program is killed or crashes | Another process goes on with what is owed. Lost again and again over the same thing, toron asks you about it | proved, storm, harness |
| The session an agent was in is not there any more | It begins another, with what is owed | harness |
| The process that watches a program is killed, and the program lives on | The program is ended before another starts | proved, storm |

## toron itself

| What happens | What toron does | Tried by |
| --- | --- | --- |
| toron is killed, or the machine loses power | The panes go on. Up again, toron waits a moment for whoever is still there to say so, and starts nobody twice | proved, storm |
| An agent's turn ends, or fails at a limit, just while toron is starting again | Its harness says so again until toron hears it | scenes, storm, harness |
| `toron down` | Every agent ends, and nothing is left behind. Up again, they go on where they were | storm, harness |
| Ctrl-C in the terminal where the app runs | The app ends, and what it started goes on | the walk through the app |
| `toron up` right after its end | It waits for the one before to let go of the log | storm |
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
- Real harnesses are tried on Linux in tmux, and one change to Rex; last by hand with OpenCode 2.5.1 and 2.6.7. GitHub's checks try the scenes, storms and landings on a Mac, with
  no panes.
- A terminal on another machine, reached through Rex, has been tried between two Rex servers on one machine.

## Running them

    TORON=$PWD/toron blood test trials --release     what toron has to do for people and agents, scene by scene
    blood build trials -o /tmp/trials
    /tmp/trials                                      says what else there is
