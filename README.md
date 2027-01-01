# toron

Captains that you talk to, each with a crew of coding agents, landing on one main. One program, written in Blood.

    toron app                           open the address it prints

To get it, take the program for your machine (`darwin_arm64`, `linux_amd64` or `linux_arm64`) and the page of the app from the
[releases](https://github.com/bangedorrunt/toron/releases) into one folder:

    mkdir -p ~/.local/share/toron && cd ~/.local/share/toron
    from=https://github.com/bangedorrunt/toron/releases/latest/download
    curl -fL -o toron "$from/toron-darwin_arm64" && chmod +x toron
    curl -fL "$from/toron-web.tar.gz" | tar xz

`SHA256SUMS` there has the sums. A newer one comes from the app itself (Settings, About) or with `toron newer`: it is held
against its sums, tried beside the one you have with a copy of what your projects wrote down, and put in its place. If it does
not come up the one before is back in a moment, and `toron newer back` puts it back whenever you like.
 With Blood 0.0.19 and Clang 19 or newer, `tools/build.sh` builds the same from here.

There you add a project (a new one, a folder, a clone from GitHub, or one on another machine), give it a captain and
say what you want. The captain splits it up, its crew does it, and you are asked only what they cannot settle. The app
looks after all your projects at once, on a phone too. `toron boot on` starts it whenever you sign in.

A phone reaches it over Tailscale, your own private network: Settings, Who gets in opens the app to your devices there
and shows a code to scan, good once and for five minutes. Every phone gets a key of its own, can be put out again, and
has to be let in anew after 30 days away. Nothing is open to the internet. Kept on the home screen it rings when
something needs you, and when what you asked for is done if that phone wants to know: Apple, Google, Mozilla or Microsoft
carries the ring and learns nothing of what it is about (this needs `openssl` and `curl`).

Other machines are under Settings, Machines. Paste the address that Rex shows over there, or a login for ssh, and toron
goes there through Rex, puts itself on it and shows its projects beside yours. The code, the agents and the log of a
project stay on its machine, and work there goes on without you. With more than one way to a machine the first that
answers is used, and toron goes back to a better one when that is there again; what you say meanwhile counts once. A
laptop that sleeps is away, not broken. Over there it takes Rex and the agents you want to use, signed in.

A project can move: Settings, Projects, Move to, or `toron move attic mikasa`, and `toron move attic here` brings it back.
Its captains, its threads and what is under way go along, and nothing of it is at work at both ends at any time, also when
the way there is cut in the middle. Agents begin a new session over there, with the change they were in the middle of. The folder here stays,
with what you had not committed; its keys stay here too. If a machine is lost for good, say so, and the project goes on
here with what it had when it left: `toron move attic here --lost`. Nobody but you decides that.
What you say in the folder it left goes to where it lives: `toron status`, `toron ask`, and `toron as` for whoever leads it from here.

The same from a terminal, for the repository you are in:

    toron doctor                                        whether everything is here
    toron up                                            brings it in, and starts the toron of this machine if that is not up
    toron captain ada claude --crew 2 opencode:MODEL --crew 1 pi:MODEL    who talks to you, and what her crew runs on
    toron ask "What you want done"                      with --plan, you see how before anybody starts
    toron status

Another assistant of yours can lead too, one that reaches this machine through a terminal: Claude on your phone by way of a
Claude Code session here, say. `toron captain duet outside --crew 2 opencode:MODEL` gives it a captain's chair, and
`toron as duet help` tells it all it needs. It waits for news with `toron as duet`, hands out work and answers with the same
tools as any captain, and its pane shows all that it hears and says. toron cannot wake it: what comes waits until it looks in.

`toron` alone lists the rest. Agents are Claude Code, OpenCode (version 2) or Pi, each in a pane of Rex, Herdr-Core or tmux that you
can watch and type into. Work lands on the branch that is open when toron first comes up. Go to another one whenever
you like: agents go on landing there, and never on yours. It stays on this machine until you say
`git config toron.push origin`: from then on what lands is pushed there, and what others push comes here, checked
together.

What needs you shows in the app, on its tab and as a notice, and in the first pane, which rings. To be told elsewhere
too, name a command: `git config toron.notify 'notify-send toron "$TORON_NEED"'`. A thread that you put off comes back
at its time, or as soon as something new in it needs you. An agent that has not said a word in its turn for five minutes
shows as silent, with what it did last.

What you say to a project on another machine waits here while that one sleeps, and gets there once and in order. What it
would not have by then comes back to you with your words.

A captain can be led from elsewhere, by a bot: `toron captain duet outside`, then `toron door duet 9000`. Its key opens
talk and nothing else. When the seat starts anew the door may not answer for a moment: call `turn` again after a second
or two. A check is a command, so the first time it gives one you are asked whether that very line may run.

A file `.toron-check` at the root of the repository is what everything has to pass to land. Every change an agent makes
runs it, so keep it quick, a minute at most; what takes longer belongs into the check of the work that needs it. It
runs in folders of toron's own, where what git ignores stays from one run to the next: have it fetch what your build
needs, as in `[ -d node_modules ] || npm ci; npm test` or `git submodule update --init`. `.toron-fix` beside it, a
formatter say, is run on every change before that.

A captain can have a model that **stands in** while its own is at a limit: only one that you named, and it gives way
when the limit opens. It can have you **look first** before anything goes to main. And a **key** that you keep out of a
conversation, there or with `toron key NAME`, is in the environment of what agents run, and blanked out where a command
prints it as it is. A command can still send it somewhere or print it changed, so give a project only keys that its
code may have.

Wherever a model is chosen, so is **how hard it thinks**: the levels that its harness names for it, and none where it
names none. In a terminal it goes behind the model: `claude:opus#high`.

**Settings** hold for every project, and a project can have its own for each of those that concern its work: what
agents are told, what they may run, what everything has to pass, what is pushed, how many a crew has, and commands of
yours to run by a press. How the app looks, sounds and answers to keys is kept per device.

A harness can have **more than one account**: Settings, Agents and models, Other accounts takes a name and what is
different for it, like `work: CLAUDE_CONFIG_DIR=~/.claude-work`. It stands on the menu of models then, in a terminal as
`claude@work:opus`, and its pane asks you to sign in the first time. A limit holds for the one account that reached it.

Agents may use **MCP servers** of yours, in each project only those its settings name: `notes: npx -y some-server`, or an
https address and its headers, with `$KEY` where a key of the project belongs. toron starts them, passes their tools on
and keeps their keys to itself; agents see no server of another project, and none that their harness is set up with
otherwise. What an agent does through one is beyond what toron can undo.

A page keeps what it had: it opens while toron is away too, and what you say then goes by itself once toron answers.

**Automations** have a captain do something again and again: on days at a time, every so often, once, or by a cron line,
by the clocks of a place you name, also when those change. Each time is an ask like any other, in a new thread or all in
one, so it can show you its plan first, waits for a limit and never moves to a model you did not name. A time that comes
while the one before is still at work is skipped, and of those that passed while the machine slept or toron was down one
is made up for, if you want that. They come only while the machine is awake and toron is up. In a terminal:
`toron every "0 9 * * 1-5" "See what broke overnight"`.

One can also wait for something **on GitHub**: an issue or a pull request that is opened or gets a label, a comment that
begins with a word you choose, or checks that fail on main. toron asks GitHub once a minute with this machine's `gh`, so
nothing has to be open to the internet. Anybody can write there, and an agent may take what it reads for an order. So
only what somebody wrote who may write to the repository starts one by itself. What strangers write is passed over or,
if you want that, comes to you first as a question that shows all of it, also what the page would hide; your yes starts
it with just those words, whatever stands there by then. Agents that can use the internet can still read such pages on
their own. In a terminal: `toron every "on issue" "Find out what is behind it" --strangers`.

**Settled without you** is a page, on trial, of what your agents decided that you would notice and nobody asked you
about. A model that you choose in a project reads each change on main against what you asked for; without one the page
is off. Once a day, at six in the evening, it takes the five that matter most out of all it found and checks each
against main as it is then, so that what has changed since does not show. Nothing there stops the work. A line you leave
alone stands; **Turn it round** gives it to the captain who built it, and from then on every agent keeps it in mind,
until you let it go. The page counts how many lines you saw and how many you turned round, so you can see whether it is
worth having. The model gets words and has no tools, and what it writes reaches an agent only by your press. The page
also names what somebody put on main past toron, by hand or with a program of their own.

**Workflows** are for what goes the same way each time: a recipe in Markdown, whose steps are words for a captain, scripts,
questions to you, and waits. What a step came to stands for its name in the steps after it, a script that fails is tried
again as the recipe says and then waits for your word, and with a schedule in it the recipe starts by itself. Each step
is written down before and after it is done, so toron goes on where it was when it was ended in between, and no script
runs a second time without a new try being counted. `toron workflow help` shows how one is written:

    toron workflow keep release.md
    toron workflow run Release version=1.2

Agents **last**. One is there from when you take it on until you send it away, and shows as online, working, restoring or
offline, or as away with its machine. When its program, its terminal or the machine dies it comes back in the session it had,
without a word to its model. Rex and Herdr-Core bring it back in its old pane; for Rex, `toron doctor` shows the line that its
settings need. Closing the pane of an agent with nothing to do sends it away, like `toron away NAME`; `toron go NAME`, or
something to do, brings it back. A captain can do both with its own crew, and work goes to whoever is there first.
When toron itself dies while the app is closed, an agent brings it back; `.toron/diary` says when it began, what it did and why it ended, and never grows past
two files of half a megabyte. The app writes one as well, in `~/.toron`, also when a page of it breaks on a phone; **Settings, How
they are** shows the end of both.

A crew can have three more, one of each, on any harness and model: they are there from the start and build nothing. The
**adviser** is asked before the captain does what is hard to take back. The **verifier** uses what is done the way you would,
and what it finds wrong goes back to the captain before you hear that it is done: three times at most, and then you hear what
it was not satisfied with. The **reviewer** reads a change before it goes to main, where the captain wants that. They are on
a captain's page, or

    toron captain ada claude --crew 2 opencode:MODEL --adviser pi:MODEL --verifier opencode:MODEL

What you type straight into an agent's pane shows in its thread as yours, like what you say in the app.

## How it works

**One tree of asks.** Whatever anybody owes anybody is an ask: work, a question, a review, a note. An agent raises asks
in pursuit of one it owes. Work ends when it is on main and its own check passes there; nobody can say "done". What
nobody below can settle climbs, and ends with you.

**No folders.** Agents work on one shared tip: main with every green change on it that has not landed yet. `look` reads
and runs many things at once. `change` hands in edits and answers with everything they cause: the build, the tests,
what the program really does, the code that reads what was changed, and what others changed meanwhile. `send` lands it,
and is refused while a reader of the change has no word from its author.

**One app over many logs.** `toron app` keeps no work itself. It follows the log of every project, here and through Rex on
other machines, and the page works out from them what stands where, by the same rules. Now and then it
holds what it worked out against what the project itself has, and where the two differ the project is right.

**Letters.** There is one toron for each machine, with all your projects in it. A captain asks another one, in any project
on any of your machines, by name: `cy@attic`. The question stands in both projects, as an ask of theirs and an ask from
there, so you can read every letter on both sides. Six go back and forth for one thing that you want, answers counted;
then the captains settle it or ask you, and a word of yours gives six more. Whoever is asked can't ask back, so nothing
goes round among agents. toron says a letter again until it is there, and nobody gets it twice.

**One log.** What happened is a file that only grows. Everything else is worked out from it, by the same rules in the
program, in the app and in the model checker.

## On a Mac, as an app

The [releases](https://github.com/bangedorrunt/toron/releases) have `toron.app` as `toron-app_darwin_arm64.zip`, and `tools/mac.sh`
builds it: the same pages in a window of its own, drawn by Blood with no browser in it, with an icon
in the Dock that counts what needs you, a menu bar, notices and the Mac's own glass. It starts toron when you open it and
ends what it started when you quit; the agents go on. It needs no account with Apple. A copy that a browser fetched has to be
let in once, under System Settings, Privacy & Security, Open Anyway; one that `curl` or `gh` fetched just opens.

Not there yet: VoiceOver.

## Layout

| Folder | What is in it |
| --- | --- |
| `flow` | Cron lines, intervals and clocks that change; needs nothing of toron, so anything can use it |
| `core` | The rules, their laws and models |
| `code` | Finds names, readers and places in a repository, in any language |
| `daemon` | The program: log, server, panes, agents' tools, the tip, the tree that lands |
| `app`, `web` | The app, and the page it runs in |
| `desk` | The app of the Mac: reads `web/app.css`, lays out what `app` says, draws it, and takes keys and presses |
| `play` | Agents that follow a script inside the page, to try the app with nothing installed (`trials page`) |
| `trials` | toron tried from outside, and [what can happen between the app and the terminal](trials/README.md) |
| `tools` | Building, and pressing through the app |

## Building and checking

Blood 0.0.19, and Clang 19 or newer for the app.

    BLOOD_CC=clang-20 BLOOD_WASM_LD=wasm-ld-20 sh tools/build.sh toron
    ln -s "$PWD/toron" ~/.local/bin/toron    the app is read from web/ beside the program itself
    blood test flow core code app daemon play --release
    WALKS=20000 blood test app -k 'a walk over the whole page' --release    chance walk over the whole page
    blood test desk && sh tools/mac.sh       on a Mac: toron.app; tools/mac.js then uses it as you would
    JSDOM=/path/to/node_modules/jsdom tools/app.mjs toron    presses through the whole app, over a real one
    TORON=$PWD/toron blood test trials --release    what toron has to do for people and agents, scene by scene
    blood build trials -o /tmp/trials
    /tmp/trials storm ./toron 30 1 rex       everything that can happen to agents, panes, terminals and toron, at random
    /tmp/trials landing ./toron 14 1         random work landing while everything is killed at random
    /tmp/trials letters ./toron              captains of three projects who write to each other, the same way
    /tmp/trials letters ./toron 18 1 far     the same over three machines that reach each other through Rex
    /tmp/trials moves ./toron                a project that moves between those three while the way is cut and all is killed
    /tmp/trials leads ./toron                somebody from outside who leads it from where it began, meanwhile
    /tmp/trials harness claude ./toron       a real agent program against a scripted model; or opencode, pi
    /tmp/trials mutants                      plants bugs in the rules; the tests must notice each

While you work on the page, `BLOOD_CC=clang-20 BLOOD_WASM_LD=wasm-ld-20 sh tools/dev.sh` builds `app.wasm` and serves
`web/` with a development-only hot swap on `http://localhost:7717`, rebuilding when `app/`, `core/` or `flow/` change.
The open page takes the new build in place: the thread, the scroll, the open dialog and the half-written words stay.
A change to `app.css` alone swaps the sheet; a changed `.js` file reloads the page with your words kept.
Nothing of it is in `web/` as served by `toron app`, in `web/had.js` or in the Mac app.

When t3code has newer changes, run `beside T3CODE follow` with your folder of t3code to see which of them may touch
which row of `PARITY.md`; go through the rows it names and either bring the part here or say why not.

What the models prove, they prove for small worlds, walked whole. The program is tied to them by being the same source,
and by the random runs above.
